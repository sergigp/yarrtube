use crate::domain::category::{Category, CategoryId};
use crate::domain::channel::ChannelHandle;
use crate::domain::playlist::PlaylistId;
use crate::domain::preferences::Preferences;
use crate::domain::recommendation::home_ranking::ranked;
use crate::domain::recommendation::{
    HomeSignals, MoodPick, NewForYouReason, mood_rows, new_for_you,
};
use crate::domain::services::{
    CategoryVideoCollector, CategoryVideoCollectorApi, HomeSignalsReader, HomeSignalsReaderApi,
};
use crate::domain::video::{
    CategoryVideoView, HomeCategorySection, HomeLimits, HomeVideoView, HomeVideos, ListVideosError,
    MoodVideoView, NewForYouVideoView, SourcedVideo, Video, VideoSearchText, VideoSource,
    VideoView, YoutubeVideoId,
};
use crate::infrastructure::repositories::sqlite_category_repository::CategoryRepository;
use crate::infrastructure::repositories::sqlite_channel_repository::ChannelRepository;
use crate::infrastructure::repositories::sqlite_channel_video_repository::ChannelVideoRepository;
use crate::infrastructure::repositories::sqlite_playlist_repository::PlaylistRepository;
use crate::infrastructure::repositories::sqlite_playlist_video_repository::PlaylistVideoRepository;
use crate::infrastructure::repositories::sqlite_preferences_repository::PreferencesRepository;
use crate::infrastructure::repositories::sqlite_video_metadata_repository::VideoMetadataRepository;
use crate::infrastructure::repositories::sqlite_video_repository::VideoRepository;
use crate::infrastructure::repositories::sqlite_video_summary_repository::VideoSummaryRepository;
use crate::infrastructure::shared::system_clock::Clock;
use chrono::{DateTime, Utc};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Reads videos, listed by playlist, by channel, by category or for home.
#[derive(Clone)]
pub struct VideoSearcher {
    playlist_repository: Arc<dyn PlaylistRepository>,
    playlist_video_repository: Arc<dyn PlaylistVideoRepository>,
    channel_repository: Arc<dyn ChannelRepository>,
    channel_video_repository: Arc<dyn ChannelVideoRepository>,
    video_repository: Arc<dyn VideoRepository>,
    video_metadata_repository: Arc<dyn VideoMetadataRepository>,
    clock: Arc<dyn Clock>,
    category_repository: Arc<dyn CategoryRepository>,
    category_video_collector: CategoryVideoCollector,
    preferences_repository: Arc<dyn PreferencesRepository>,
    video_summary_repository: Arc<dyn VideoSummaryRepository>,
    home_signals_reader: HomeSignalsReader,
}

impl VideoSearcher {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        playlist_repository: Arc<dyn PlaylistRepository>,
        playlist_video_repository: Arc<dyn PlaylistVideoRepository>,
        channel_repository: Arc<dyn ChannelRepository>,
        channel_video_repository: Arc<dyn ChannelVideoRepository>,
        video_repository: Arc<dyn VideoRepository>,
        video_metadata_repository: Arc<dyn VideoMetadataRepository>,
        clock: Arc<dyn Clock>,
        category_repository: Arc<dyn CategoryRepository>,
        category_video_collector: CategoryVideoCollector,
        preferences_repository: Arc<dyn PreferencesRepository>,
        video_summary_repository: Arc<dyn VideoSummaryRepository>,
        home_signals_reader: HomeSignalsReader,
    ) -> Self {
        Self {
            playlist_repository,
            playlist_video_repository,
            channel_repository,
            channel_video_repository,
            video_repository,
            video_metadata_repository,
            clock,
            category_repository,
            category_video_collector,
            preferences_repository,
            video_summary_repository,
            home_signals_reader,
        }
    }
}

pub trait VideoSearcherApi: Send + Sync {
    /// Every downloaded video of every tracked channel, then of every tracked
    /// playlist not excluded from home, once per source.
    fn list_downloaded_across_sources(&self) -> Result<Vec<SourcedVideo>, ListVideosError>;

    /// Lists every video recorded for a playlist, confirming the playlist
    /// exists first, ordered by playlist position, each with its generated
    /// metadata when it has any.
    fn list_for_playlist(
        &self,
        playlist_id: &PlaylistId,
    ) -> Result<Vec<VideoView>, ListVideosError>;

    /// Lists every video recorded for a channel, confirming the channel
    /// exists first, ordered by recency (most recent first), each with its
    /// generated metadata when it has any.
    fn list_for_channel(
        &self,
        channel_id: &ChannelHandle,
    ) -> Result<Vec<VideoView>, ListVideosError>;

    /// Lists the three home sections from one collection across sources:
    /// continue watching, then quick watches without the videos shown above,
    /// then latest videos (once per source, newest sync first) without the
    /// videos shown in either. Only shown videos are left out further down.
    fn list_home(&self, limits: HomeLimits) -> Result<HomeVideos, ListVideosError>;

    /// Downloaded videos of the category's members, once per YouTube video
    /// (channel copy preferred), newest sync first.
    fn list_for_category(&self, id: &CategoryId)
    -> Result<Vec<CategoryVideoView>, ListVideosError>;

    /// Up to `limit` downloaded videos whose title contains `text`, ignoring
    /// ASCII case, newest sync first, once per YouTube video through a
    /// tracking channel when there is one, otherwise a tracking playlist,
    /// home exclusions ignored.
    fn search_by_title(
        &self,
        text: &VideoSearchText,
        limit: usize,
    ) -> Result<Vec<HomeVideoView>, ListVideosError>;

    /// Favorite videos, Unavailable and Discarded ones left out, once per
    /// YouTube video (channel copy preferred), most recently favorited first.
    fn list_favorites(&self) -> Result<Vec<CategoryVideoView>, ListVideosError>;
}

impl VideoSearcherApi for VideoSearcher {
    fn list_downloaded_across_sources(&self) -> Result<Vec<SourcedVideo>, ListVideosError> {
        self.downloaded_across_sources()
    }

    fn list_for_playlist(
        &self,
        playlist_id: &PlaylistId,
    ) -> Result<Vec<VideoView>, ListVideosError> {
        let playlist = self
            .playlist_repository
            .find(playlist_id)
            .map_err(ListVideosError::Repository)?
            .ok_or_else(|| ListVideosError::PlaylistNotFound(playlist_id.clone()))?;
        let summaries_shown = self.summaries_shown(playlist.summaries_enabled)?;

        let playlist_videos = self
            .playlist_video_repository
            .list_for_playlist(playlist_id)
            .map_err(ListVideosError::Repository)?;
        playlist_videos
            .iter()
            .filter_map(|pv| {
                self.video_repository
                    .find(&pv.video_id)
                    .map(|video| video.map(|video| (video, pv.kept)))
                    .transpose()
            })
            .filter(|found| !Self::is_skipped(found))
            .map(|found| found.and_then(|(video, kept)| self.view(video, summaries_shown, kept)))
            .collect::<anyhow::Result<Vec<VideoView>>>()
            .map_err(ListVideosError::Repository)
    }

    fn list_for_channel(
        &self,
        channel_id: &ChannelHandle,
    ) -> Result<Vec<VideoView>, ListVideosError> {
        let channel = self
            .channel_repository
            .find(channel_id)
            .map_err(ListVideosError::Repository)?
            .ok_or_else(|| ListVideosError::ChannelNotFound(channel_id.clone()))?;
        let summaries_shown = self.summaries_shown(channel.summaries_enabled)?;

        let channel_videos = self
            .channel_video_repository
            .list_for_channel(channel_id)
            .map_err(ListVideosError::Repository)?;
        channel_videos
            .iter()
            .filter_map(|cv| {
                self.video_repository
                    .find(&cv.video_id)
                    .map(|video| video.map(|video| (video, cv.kept)))
                    .transpose()
            })
            .filter(|found| !Self::is_skipped(found))
            .map(|found| found.and_then(|(video, kept)| self.view(video, summaries_shown, kept)))
            .collect::<anyhow::Result<Vec<VideoView>>>()
            .map_err(ListVideosError::Repository)
    }

    fn list_home(&self, limits: HomeLimits) -> Result<HomeVideos, ListVideosError> {
        let limits = limits.following(&self.find_preferences()?);
        let videos = self.downloaded_across_sources()?;
        let signals = self
            .home_signals_reader
            .read(&videos)
            .map_err(ListVideosError::Repository)?;
        let now = self.clock.now();
        let (picked, reasons): (Vec<SourcedVideo>, Vec<NewForYouReason>) =
            new_for_you(&videos, &signals, now, limits.new_for_you)
                .into_iter()
                .map(|pick| (pick.video, pick.reason))
                .unzip();
        let not_new_for_you = Self::not_shown_in(&videos, &picked);
        let continue_watching = Self::continue_watching_in(
            &Self::not_held_back(&not_new_for_you, &signals, now),
            now,
            limits.continue_watching,
        );
        let not_continue_watching = Self::not_shown_in(&not_new_for_you, &continue_watching);
        let categories = self.list_categories()?;
        let by_video = self
            .category_ids_by_video(&categories)
            .map_err(ListVideosError::Repository)?;
        let rankable = Self::not_held_back(&not_continue_watching, &signals, now);
        let moods = mood_rows(&rankable, &signals, now, limits.moods);
        let in_moods: Vec<SourcedVideo> = moods
            .listen
            .iter()
            .chain(&moods.focus)
            .map(|pick| pick.video.clone())
            .collect();
        let not_in_moods = Self::not_shown_in(&not_continue_watching, &in_moods);
        // A mood row replaces the category sections and Quick watches.
        let limits = match moods.is_empty() {
            true => limits,
            false => HomeLimits {
                category_sections: 0,
                quick_watches: 0,
                ..limits
            },
        };
        let category_sections = Self::category_sections_in(
            &Self::not_held_back(&not_in_moods, &signals, now),
            &categories,
            &by_video,
            limits,
            |pending| ranked(pending, &signals, now),
        );
        let not_in_categories = Self::not_in_sections(&not_in_moods, &category_sections);
        let mut quick_watches = ranked(
            Self::quick_watches_in(&Self::not_held_back(&not_in_categories, &signals, now)),
            &signals,
            now,
        );
        quick_watches.truncate(limits.quick_watches);
        let latest = Self::latest_in(
            Self::not_shown_in(&not_in_categories, &quick_watches),
            limits.latest,
        );
        Ok(HomeVideos {
            new_for_you: Self::with_categories(self.views(picked)?, &by_video)
                .into_iter()
                .zip(reasons)
                .map(|(video, reason)| NewForYouVideoView { video, reason })
                .collect(),
            continue_watching: Self::with_categories(self.views(continue_watching)?, &by_video),
            categories: self.category_section_views(category_sections, &by_video)?,
            quick_watches: Self::with_categories(self.views(quick_watches)?, &by_video),
            latest: Self::with_categories(self.views(latest)?, &by_video),
            listen: self.mood_views(moods.listen, &by_video)?,
            focus: self.mood_views(moods.focus, &by_video)?,
        })
    }

    fn list_for_category(
        &self,
        id: &CategoryId,
    ) -> Result<Vec<CategoryVideoView>, ListVideosError> {
        let category = self.find_category(id)?;
        let videos = Self::once_per_youtube_video(
            self.category_video_collector
                .downloaded_videos(&category)
                .map_err(ListVideosError::Repository)?,
        );
        let mut views = self.category_views(videos)?;
        views.sort_by_key(|view| std::cmp::Reverse(Self::published_or_synced(view)));
        Ok(views)
    }

    fn search_by_title(
        &self,
        text: &VideoSearchText,
        limit: usize,
    ) -> Result<Vec<HomeVideoView>, ListVideosError> {
        let found = self
            .video_repository
            .find_downloaded_by_title(text.as_str(), limit)
            .map_err(ListVideosError::Repository)?;
        let mut videos = Self::once_per_youtube_video(Self::channels_first(
            self.with_sources(found)
                .map_err(ListVideosError::Repository)?,
        ));
        videos.sort_by_key(|sourced| std::cmp::Reverse(sourced.video.created_at));
        let by_video = self
            .category_ids_by_video(&self.list_categories()?)
            .map_err(ListVideosError::Repository)?;
        Ok(Self::with_categories(self.views(videos)?, &by_video))
    }

    fn list_favorites(&self) -> Result<Vec<CategoryVideoView>, ListVideosError> {
        let mut videos = Self::once_per_youtube_video(Self::channels_first(
            self.with_sources(
                self.video_repository
                    .list_favorites()
                    .map_err(ListVideosError::Repository)?
                    .into_iter()
                    .filter(|video| !video.is_skipped())
                    .collect(),
            )
            .map_err(ListVideosError::Repository)?,
        ));
        videos.sort_by_key(|sourced| std::cmp::Reverse(sourced.video.favorited_at));
        self.category_views(videos)
    }
}

impl VideoSearcher {
    fn find_preferences(&self) -> Result<Preferences, ListVideosError> {
        self.preferences_repository
            .find()
            .map(Option::unwrap_or_default)
            .map_err(ListVideosError::Repository)
    }

    /// Whether a source with `source_enabled` shows its summaries.
    fn summaries_shown(&self, source_enabled: bool) -> Result<bool, ListVideosError> {
        Ok(self.find_preferences()?.summaries_available() && source_enabled)
    }

    fn find_category(&self, id: &CategoryId) -> Result<Category, ListVideosError> {
        self.category_repository
            .find(id)
            .map_err(ListVideosError::Repository)?
            .ok_or_else(|| ListVideosError::CategoryNotFound(id.clone()))
    }

    /// `video` with its metadata, its summary when `summaries_shown`, and
    /// whether its source keeps it (`kept`).
    fn view(&self, video: Video, summaries_shown: bool, kept: bool) -> anyhow::Result<VideoView> {
        let metadata = self.video_metadata_repository.find(&video.id)?;
        let summary = if summaries_shown {
            self.video_summary_repository.find(&video.id)?
        } else {
            None
        };
        Ok(VideoView {
            video,
            metadata,
            summary,
            kept,
        })
    }

    /// `videos` as category videos, in the same order (see `category_view`).
    fn category_views(
        &self,
        videos: Vec<SourcedVideo>,
    ) -> Result<Vec<CategoryVideoView>, ListVideosError> {
        let by_video = self
            .category_ids_by_video(&self.list_categories()?)
            .map_err(ListVideosError::Repository)?;
        let summaries_available = self.find_preferences()?.summaries_available();
        videos
            .into_iter()
            .map(|sourced| self.category_view(sourced, &by_video, summaries_available))
            .collect::<anyhow::Result<Vec<CategoryVideoView>>>()
            .map_err(ListVideosError::Repository)
    }

    /// `sourced` as a category video: with its metadata, its summary when
    /// `summaries_available` and its source opted in, and the categories
    /// having its YouTube video in `by_video` (see `category_ids_by_video`).
    fn category_view(
        &self,
        sourced: SourcedVideo,
        by_video: &HashMap<YoutubeVideoId, Vec<CategoryId>>,
        summaries_available: bool,
    ) -> anyhow::Result<CategoryVideoView> {
        let summaries_shown =
            summaries_available && self.source_summaries_enabled(&sourced.source)?;
        let VideoView {
            video,
            metadata,
            summary,
            ..
        } = self.view(sourced.video, summaries_shown, false)?;
        let category_ids = by_video.get(&video.youtube_id).cloned().unwrap_or_default();
        Ok(CategoryVideoView {
            video,
            metadata,
            summary,
            source: sourced.source,
            category_ids,
        })
    }

    /// When `view`'s video was published on YouTube, or, without metadata
    /// yet, when it was recorded: what a category's videos are ordered by.
    fn published_or_synced(view: &CategoryVideoView) -> DateTime<Utc> {
        view.metadata
            .as_ref()
            .map_or(view.video.created_at, |metadata| metadata.published_at)
    }

    /// Whether `source` opted in; false when it is no longer stored.
    fn source_summaries_enabled(&self, source: &VideoSource) -> anyhow::Result<bool> {
        match source {
            VideoSource::Playlist { id, .. } => Ok(self
                .playlist_repository
                .find(id)?
                .is_some_and(|playlist| playlist.summaries_enabled)),
            VideoSource::Channel { handle, .. } => Ok(self
                .channel_repository
                .find(handle)?
                .is_some_and(|channel| channel.summaries_enabled)),
        }
    }

    /// `videos` as home cards, each with its publish date when its metadata
    /// has one.
    fn views(&self, videos: Vec<SourcedVideo>) -> Result<Vec<HomeVideoView>, ListVideosError> {
        videos
            .into_iter()
            .map(|sourced| {
                let metadata = self.video_metadata_repository.find(&sourced.video.id)?;
                Ok(HomeVideoView::from(sourced)
                    .with_published_at(metadata.map(|metadata| metadata.published_at)))
            })
            .collect::<anyhow::Result<Vec<HomeVideoView>>>()
            .map_err(ListVideosError::Repository)
    }

    /// `views`, each with the categories having its YouTube video in
    /// `by_video` (see `category_ids_by_video`).
    fn with_categories(
        views: Vec<HomeVideoView>,
        by_video: &HashMap<YoutubeVideoId, Vec<CategoryId>>,
    ) -> Vec<HomeVideoView> {
        views
            .into_iter()
            .map(|view| {
                let ids = by_video.get(&view.youtube_id).cloned().unwrap_or_default();
                view.with_category_ids(ids)
            })
            .collect()
    }

    /// `picks` as mood row cards, in the same order.
    fn mood_views(
        &self,
        picks: Vec<MoodPick>,
        by_video: &HashMap<YoutubeVideoId, Vec<CategoryId>>,
    ) -> Result<Vec<MoodVideoView>, ListVideosError> {
        let (videos, reasons): (Vec<_>, Vec<_>) = picks
            .into_iter()
            .map(|pick| (pick.video, pick.reason))
            .unzip();
        Ok(Self::with_categories(self.views(videos)?, by_video)
            .into_iter()
            .zip(reasons)
            .map(|(video, reason)| MoodVideoView { video, reason })
            .collect())
    }

    fn list_categories(&self) -> Result<Vec<Category>, ListVideosError> {
        self.category_repository
            .list()
            .map_err(ListVideosError::Repository)
    }

    /// Category sections of `videos`, ranked by pending count (most first,
    /// ties by name ignoring case), each without videos shown in earlier
    /// sections, empty ones skipped, up to `limits.category_sections`.
    fn category_sections_in(
        videos: &[SourcedVideo],
        categories: &[Category],
        by_video: &HashMap<YoutubeVideoId, Vec<CategoryId>>,
        limits: HomeLimits,
        order: impl Fn(Vec<SourcedVideo>) -> Vec<SourcedVideo>,
    ) -> Vec<(Category, Vec<SourcedVideo>)> {
        Self::ranked_by_pending(videos, categories, by_video)
            .into_iter()
            .scan(videos.to_vec(), |remaining, category| {
                let pending: Vec<SourcedVideo> =
                    order(Self::pending_in(remaining, &category.id, by_video))
                        .into_iter()
                        .take(limits.category_videos)
                        .collect();
                *remaining = Self::not_shown_in(remaining, &pending);
                Some((category.clone(), pending))
            })
            .filter(|(_, pending)| !pending.is_empty())
            .take(limits.category_sections)
            .collect()
    }

    /// `categories` by their number of pending videos in `videos`, most
    /// first, ties by name ignoring case.
    fn ranked_by_pending<'a>(
        videos: &[SourcedVideo],
        categories: &'a [Category],
        by_video: &HashMap<YoutubeVideoId, Vec<CategoryId>>,
    ) -> Vec<&'a Category> {
        let mut ranked: Vec<&Category> = categories.iter().collect();
        ranked.sort_by_cached_key(|category| {
            (
                std::cmp::Reverse(Self::pending_in(videos, &category.id, by_video).len()),
                category.name.as_str().to_lowercase(),
            )
        });
        ranked
    }

    /// Downloaded, unwatched videos of `videos` in `category` per `by_video`,
    /// once per YouTube video (channel copy first), newest sync first.
    fn pending_in(
        videos: &[SourcedVideo],
        category: &CategoryId,
        by_video: &HashMap<YoutubeVideoId, Vec<CategoryId>>,
    ) -> Vec<SourcedVideo> {
        Self::pick_once(
            videos,
            |video| {
                video.is_downloaded_and_unwatched()
                    && by_video
                        .get(&video.youtube_id)
                        .is_some_and(|ids| ids.contains(category))
            },
            |video| video.created_at,
            usize::MAX,
        )
    }

    /// `sections` as home category sections, their videos with the
    /// categories having them in `by_video`.
    fn category_section_views(
        &self,
        sections: Vec<(Category, Vec<SourcedVideo>)>,
        by_video: &HashMap<YoutubeVideoId, Vec<CategoryId>>,
    ) -> Result<Vec<HomeCategorySection>, ListVideosError> {
        sections
            .into_iter()
            .map(|(category, videos)| {
                Ok(HomeCategorySection {
                    id: category.id,
                    name: category.name,
                    color: category.color,
                    videos: Self::with_categories(self.views(videos)?, by_video),
                })
            })
            .collect()
    }

    /// YouTube video → ids of `categories` having it downloaded, in
    /// category-name order.
    fn category_ids_by_video(
        &self,
        categories: &[Category],
    ) -> anyhow::Result<HashMap<YoutubeVideoId, Vec<CategoryId>>> {
        categories.iter().try_fold(
            HashMap::new(),
            |mut by_video: HashMap<YoutubeVideoId, Vec<CategoryId>>, category| {
                self.category_video_collector
                    .downloaded_videos(category)?
                    .into_iter()
                    .for_each(|sourced| {
                        let ids = by_video.entry(sourced.video.youtube_id).or_default();
                        if !ids.contains(&category.id) {
                            ids.push(category.id.clone());
                        }
                    });
                Ok(by_video)
            },
        )
    }

    /// Every downloaded video of every tracked channel, then of every tracked
    /// playlist not excluded from home, once per source.
    fn downloaded_across_sources(&self) -> Result<Vec<SourcedVideo>, ListVideosError> {
        let mut videos = self.downloaded_from_channels()?;
        videos.extend(self.downloaded_from_playlists()?);
        Ok(videos)
    }

    /// Continuable videos of `videos` (see `Video::is_continuable`), last
    /// played first, once per YouTube video, up to `limit`.
    fn continue_watching_in(
        videos: &[SourcedVideo],
        now: DateTime<Utc>,
        limit: usize,
    ) -> Vec<SourcedVideo> {
        Self::pick_once(
            videos,
            |video| video.is_continuable(now),
            |video| video.watch.last_played_at,
            limit,
        )
    }

    /// `videos` without the ones `signals` holds back.
    fn not_held_back(
        videos: &[SourcedVideo],
        signals: &HomeSignals,
        now: DateTime<Utc>,
    ) -> Vec<SourcedVideo> {
        videos
            .iter()
            .filter(|sourced| !signals.is_held_back(&sourced.video, now))
            .cloned()
            .collect()
    }

    /// Quick watches of `videos` (see `Video::is_quick_watch`), once per
    /// YouTube video.
    fn quick_watches_in(videos: &[SourcedVideo]) -> Vec<SourcedVideo> {
        Self::pick_once(
            videos,
            Video::is_quick_watch,
            |video| video.created_at,
            usize::MAX,
        )
    }

    /// `videos` newest sync first, once per source, up to `limit`.
    fn latest_in(mut videos: Vec<SourcedVideo>, limit: usize) -> Vec<SourcedVideo> {
        videos.sort_by_key(|sourced| std::cmp::Reverse(sourced.video.created_at));
        videos.truncate(limit);
        videos
    }

    /// The videos of `videos` that `keep` accepts, once per YouTube video,
    /// highest `newest` first, truncated to `limit`.
    fn pick_once<K: Ord>(
        videos: &[SourcedVideo],
        keep: impl Fn(&Video) -> bool,
        newest: impl Fn(&Video) -> K,
        limit: usize,
    ) -> Vec<SourcedVideo> {
        let mut picked = Self::once_per_youtube_video(
            videos
                .iter()
                .filter(|sourced| keep(&sourced.video))
                .cloned()
                .collect(),
        );

        picked.sort_by_key(|sourced| std::cmp::Reverse(newest(&sourced.video)));
        picked.truncate(limit);
        picked
    }

    /// `videos` without any copy of the YouTube videos in `shown`.
    fn not_shown_in(videos: &[SourcedVideo], shown: &[SourcedVideo]) -> Vec<SourcedVideo> {
        let shown: HashSet<&YoutubeVideoId> = shown
            .iter()
            .map(|sourced| &sourced.video.youtube_id)
            .collect();
        videos
            .iter()
            .filter(|sourced| !shown.contains(&sourced.video.youtube_id))
            .cloned()
            .collect()
    }

    /// `videos` without any video shown in `sections`.
    fn not_in_sections(
        videos: &[SourcedVideo],
        sections: &[(Category, Vec<SourcedVideo>)],
    ) -> Vec<SourcedVideo> {
        let shown: Vec<SourcedVideo> = sections
            .iter()
            .flat_map(|(_, videos)| videos.clone())
            .collect();
        Self::not_shown_in(videos, &shown)
    }

    /// Keeps the first copy of each YouTube video. Applied before sorting,
    /// while channels still come before playlists, so that is the channel
    /// copy when there is one (its card has an avatar), whatever each copy's
    /// own timestamps. Watch state is shared by every copy, so any copy is
    /// correct.
    fn once_per_youtube_video(videos: Vec<SourcedVideo>) -> Vec<SourcedVideo> {
        videos
            .into_iter()
            .fold(
                (HashSet::new(), Vec::new()),
                |(mut seen, mut kept), sourced| {
                    if seen.insert(sourced.video.youtube_id.clone()) {
                        kept.push(sourced);
                    }
                    (seen, kept)
                },
            )
            .1
    }

    /// `videos`, each with the channel or playlist tracking it, keeping their
    /// order. A video tracked by neither is left out.
    fn with_sources(&self, videos: Vec<Video>) -> anyhow::Result<Vec<SourcedVideo>> {
        videos
            .into_iter()
            .map(|video| {
                Ok(self
                    .source_of(&video)?
                    .map(|source| SourcedVideo { video, source }))
            })
            .filter_map(Result::transpose)
            .collect()
    }

    /// The channel tracking `video` (a stored video is tracked by one
    /// source), otherwise the playlist tracking it.
    fn source_of(&self, video: &Video) -> anyhow::Result<Option<VideoSource>> {
        if let Some(channel_video) = self.channel_video_repository.find_by_video(&video.id)? {
            return Ok(self
                .channel_repository
                .find(&channel_video.channel_id)?
                .map(|channel| VideoSource::Channel {
                    handle: channel.id,
                    name: channel.name,
                    path: channel.path,
                    avatar_filename: channel.avatar_filename,
                }));
        }
        let Some(playlist_video) = self.playlist_video_repository.find_by_video(&video.id)? else {
            return Ok(None);
        };
        Ok(self
            .playlist_repository
            .find(&playlist_video.playlist_id)?
            .map(|playlist| VideoSource::Playlist {
                id: playlist.id,
                name: playlist.name,
                path: playlist.path,
            }))
    }

    /// `videos` with every channel copy ahead of the playlist copies, each
    /// group keeping its order, so `once_per_youtube_video` keeps the
    /// channel's.
    fn channels_first(mut videos: Vec<SourcedVideo>) -> Vec<SourcedVideo> {
        videos.sort_by_key(|sourced| matches!(sourced.source, VideoSource::Playlist { .. }));
        videos
    }

    fn downloaded_from_playlists(&self) -> Result<Vec<SourcedVideo>, ListVideosError> {
        let playlists = self
            .playlist_repository
            .list()
            .map_err(ListVideosError::Repository)?;

        playlists
            .iter()
            .filter(|playlist| !playlist.exclude_from_home)
            .map(|playlist| -> anyhow::Result<Vec<SourcedVideo>> {
                let playlist_videos = self
                    .playlist_video_repository
                    .list_for_playlist(&playlist.id)?;
                self.video_repository
                    .find_many(
                        &playlist_videos
                            .iter()
                            .map(|pv| pv.video_id.clone())
                            .collect::<Vec<_>>(),
                    )
                    .map(|videos| {
                        videos
                            .into_iter()
                            .filter(|video| video.download.is_downloaded())
                            .map(|video| SourcedVideo {
                                video,
                                source: VideoSource::Playlist {
                                    id: playlist.id.clone(),
                                    name: playlist.name.clone(),
                                    path: playlist.path.clone(),
                                },
                            })
                            .collect()
                    })
            })
            .collect::<anyhow::Result<Vec<Vec<SourcedVideo>>>>()
            .map(|nested| nested.into_iter().flatten().collect())
            .map_err(ListVideosError::Repository)
    }

    fn downloaded_from_channels(&self) -> Result<Vec<SourcedVideo>, ListVideosError> {
        let channels = self
            .channel_repository
            .list()
            .map_err(ListVideosError::Repository)?;

        channels
            .iter()
            .map(|channel| -> anyhow::Result<Vec<SourcedVideo>> {
                let channel_videos = self
                    .channel_video_repository
                    .list_for_channel(&channel.id)?;
                self.video_repository
                    .find_many(
                        &channel_videos
                            .iter()
                            .map(|cv| cv.video_id.clone())
                            .collect::<Vec<_>>(),
                    )
                    .map(|videos| {
                        videos
                            .into_iter()
                            .filter(|video| video.download.is_downloaded())
                            .map(|video| SourcedVideo {
                                video,
                                source: VideoSource::Channel {
                                    handle: channel.id.clone(),
                                    name: channel.name.clone(),
                                    path: channel.path.clone(),
                                    avatar_filename: channel.avatar_filename.clone(),
                                },
                            })
                            .collect()
                    })
            })
            .collect::<anyhow::Result<Vec<Vec<SourcedVideo>>>>()
            .map(|nested| nested.into_iter().flatten().collect())
            .map_err(ListVideosError::Repository)
    }

    /// Whether a looked-up video is Unavailable or Discarded, so the video-list
    /// read paths can omit it (see the `video-listing` capability). An `Err` is
    /// never excluded, so a lookup failure still propagates rather than being
    /// silently dropped.
    /// Whether a looked-up video is Unavailable or Discarded, so the video-list
    /// read paths can omit it (see the `video-listing` capability). An `Err` is
    /// never excluded, so a lookup failure still propagates rather than being
    /// silently dropped.
    fn is_skipped(found: &anyhow::Result<(Video, bool)>) -> bool {
        matches!(found, Ok((video, _)) if video.is_skipped())
    }
}
