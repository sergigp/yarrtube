use crate::domain::category::Category;
use crate::domain::category::CategoryId;
use crate::domain::channel::ChannelHandle;
use crate::domain::playlist::PlaylistId;
use crate::domain::services::{
    CategoryVideoCollector, CategoryVideoCollectorApi, VideoPlayRecorder, VideoPlayRecorderApi,
    VideoUpdater, VideoUpdaterApi,
};
use crate::domain::video::{
    PlaybackPosition, UpdateWatchStateError, Video, VideoDuration, VideoId, WatchProgress,
    WatchedVia, YoutubeVideoId,
};
use crate::domain::video_play::PlayProgress;
use crate::infrastructure::repositories::sqlite_category_repository::CategoryRepository;
use crate::infrastructure::repositories::sqlite_channel_repository::ChannelRepository;
use crate::infrastructure::repositories::sqlite_channel_video_repository::ChannelVideoRepository;
use crate::infrastructure::repositories::sqlite_playlist_repository::PlaylistRepository;
use crate::infrastructure::repositories::sqlite_playlist_video_repository::PlaylistVideoRepository;
use crate::infrastructure::repositories::sqlite_video_repository::VideoRepository;
use crate::infrastructure::shared::system_clock::Clock;
use chrono::{DateTime, Utc};
use std::collections::HashSet;
use std::sync::Arc;

/// Updates whether videos have been watched and where their playback
/// stopped. Watch state belongs to the YouTube video, so every change
/// applies to every stored copy of it.
#[derive(Clone)]
pub struct VideoWatchStateUpdater {
    video_repository: Arc<dyn VideoRepository>,
    channel_repository: Arc<dyn ChannelRepository>,
    channel_video_repository: Arc<dyn ChannelVideoRepository>,
    playlist_repository: Arc<dyn PlaylistRepository>,
    playlist_video_repository: Arc<dyn PlaylistVideoRepository>,
    clock: Arc<dyn Clock>,
    category_repository: Arc<dyn CategoryRepository>,
    category_video_collector: CategoryVideoCollector,
    video_updater: VideoUpdater,
    video_play_recorder: VideoPlayRecorder,
}

impl VideoWatchStateUpdater {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        video_repository: Arc<dyn VideoRepository>,
        channel_repository: Arc<dyn ChannelRepository>,
        channel_video_repository: Arc<dyn ChannelVideoRepository>,
        playlist_repository: Arc<dyn PlaylistRepository>,
        playlist_video_repository: Arc<dyn PlaylistVideoRepository>,
        clock: Arc<dyn Clock>,
        category_repository: Arc<dyn CategoryRepository>,
        category_video_collector: CategoryVideoCollector,
        video_play_recorder: VideoPlayRecorder,
    ) -> Self {
        Self {
            video_updater: VideoUpdater::new(video_repository.clone()),
            video_repository,
            channel_repository,
            channel_video_repository,
            playlist_repository,
            playlist_video_repository,
            clock,
            category_repository,
            category_video_collector,
            video_play_recorder,
        }
    }
}

pub trait VideoWatchStateUpdaterApi: Send + Sync {
    /// Applies `Video::update_watch_state` to the stored video `id` and every
    /// other stored copy of its YouTube video. Returns whether the video is
    /// watched once the report is applied.
    fn update(
        &self,
        id: &VideoId,
        position: PlaybackPosition,
        reported_duration: Option<VideoDuration>,
        was_watched: bool,
        play: Option<PlayProgress>,
    ) -> Result<bool, UpdateWatchStateError>;
    /// Marks the stored video `id` and every other unwatched copy of its
    /// YouTube video watched, if any copy is `Downloaded`. An already watched
    /// copy is left unchanged.
    fn mark_video_watched(&self, id: &VideoId) -> Result<(), UpdateWatchStateError>;
    /// Marks every `Downloaded` video of the channel watched, with every
    /// stored copy of each; pending/in-flight videos are left unchanged.
    fn mark_channel_watched(&self, channel_id: &ChannelHandle)
    -> Result<(), UpdateWatchStateError>;
    /// Marks every downloaded video of the category watched, every copy of
    /// each; pending/in-flight videos are left unchanged.
    fn mark_category_watched(&self, id: &CategoryId) -> Result<(), UpdateWatchStateError>;
    /// Marks every `Downloaded` video of the playlist watched, with every
    /// stored copy of each; pending/in-flight videos are left unchanged.
    fn mark_playlist_watched(&self, playlist_id: &PlaylistId) -> Result<(), UpdateWatchStateError>;
    /// Applies `Video::adopt_watch_progress(progress, played_at)` to the
    /// stored video `id` and every other stored copy of its YouTube video.
    fn adopt(
        &self,
        id: &VideoId,
        progress: WatchProgress,
        played_at: DateTime<Utc>,
    ) -> Result<(), UpdateWatchStateError>;
}

impl VideoWatchStateUpdaterApi for VideoWatchStateUpdater {
    fn update(
        &self,
        id: &VideoId,
        position: PlaybackPosition,
        reported_duration: Option<VideoDuration>,
        was_watched: bool,
        play: Option<PlayProgress>,
    ) -> Result<bool, UpdateWatchStateError> {
        let copies = self.find_copies(id)?;
        let watched_before = copies.iter().any(|copy| copy.watch.is_watched());
        let watched = self.apply_report(&copies, position, reported_duration, was_watched)?;
        let stale = !was_watched && watched_before;
        if let Some(play) = play.filter(|_| !stale) {
            let duration_seconds = copies
                .first()
                .and_then(|copy| copy.known_duration_seconds(reported_duration));
            self.record_play_progress(
                play,
                position,
                duration_seconds,
                !watched_before && watched,
            )?;
        }
        Ok(watched)
    }

    fn mark_video_watched(&self, id: &VideoId) -> Result<(), UpdateWatchStateError> {
        let copies = self.find_downloaded_copies(id)?;
        let now = self.clock.now();
        copies
            .iter()
            .try_for_each(|copy| {
                self.video_updater
                    .update(&copy.id, |video| {
                        (!video.watch.is_watched())
                            .then(|| video.mark_watched(now, WatchedVia::Manual))
                    })
                    .map(|_| ())
            })
            .map_err(UpdateWatchStateError::Repository)
    }

    fn mark_channel_watched(
        &self,
        channel_id: &ChannelHandle,
    ) -> Result<(), UpdateWatchStateError> {
        self.ensure_channel_exists(channel_id)?;
        let now = self.clock.now();
        Self::unwatched_downloaded_youtube_ids(self.channel_videos(channel_id)?)
            .iter()
            .try_for_each(|youtube_id| self.mark_copies_watched(youtube_id, now))
    }

    fn mark_category_watched(&self, id: &CategoryId) -> Result<(), UpdateWatchStateError> {
        let category = self.find_category(id)?;
        let now = self.clock.now();
        self.unwatched_category_youtube_ids(&category)?
            .iter()
            .try_for_each(|youtube_id| self.mark_copies_watched(youtube_id, now))
    }

    fn mark_playlist_watched(&self, playlist_id: &PlaylistId) -> Result<(), UpdateWatchStateError> {
        self.ensure_playlist_exists(playlist_id)?;
        let now = self.clock.now();
        Self::unwatched_downloaded_youtube_ids(self.playlist_videos(playlist_id)?)
            .iter()
            .try_for_each(|youtube_id| self.mark_copies_watched(youtube_id, now))
    }

    fn adopt(
        &self,
        id: &VideoId,
        progress: WatchProgress,
        played_at: DateTime<Utc>,
    ) -> Result<(), UpdateWatchStateError> {
        self.find_copies(id)?
            .iter()
            .try_for_each(|copy| {
                self.video_updater
                    .update(&copy.id, |video| {
                        Some(video.adopt_watch_progress(progress, played_at))
                    })
                    .map(drop)
            })
            .map_err(UpdateWatchStateError::Repository)
    }
}

impl VideoWatchStateUpdater {
    /// Applies the report to every copy; whether any is then watched.
    fn apply_report(
        &self,
        copies: &[Video],
        position: PlaybackPosition,
        reported_duration: Option<VideoDuration>,
        was_watched: bool,
    ) -> Result<bool, UpdateWatchStateError> {
        let now = self.clock.now();
        copies
            .iter()
            .try_fold(false, |watched, copy| {
                self.video_updater
                    .update(&copy.id, |video| {
                        Some(video.update_watch_state(
                            position,
                            reported_duration,
                            was_watched,
                            now,
                        ))
                    })
                    .map(|stored| watched || stored.is_some_and(|video| video.watch.is_watched()))
            })
            .map_err(UpdateWatchStateError::Repository)
    }

    fn record_play_progress(
        &self,
        play: PlayProgress,
        position: PlaybackPosition,
        duration_seconds: Option<i64>,
        became_watched: bool,
    ) -> Result<(), UpdateWatchStateError> {
        self.video_play_recorder
            .record_progress(play, position, duration_seconds, became_watched)
            .map_err(|e| UpdateWatchStateError::Repository(e.into()))
    }

    fn ensure_channel_exists(
        &self,
        channel_id: &ChannelHandle,
    ) -> Result<(), UpdateWatchStateError> {
        self.channel_repository
            .find(channel_id)
            .map_err(UpdateWatchStateError::Repository)?
            .map(|_| ())
            .ok_or_else(|| UpdateWatchStateError::ChannelNotFound(channel_id.clone()))
    }

    fn find_category(&self, id: &CategoryId) -> Result<Category, UpdateWatchStateError> {
        self.category_repository
            .find(id)
            .map_err(UpdateWatchStateError::Repository)?
            .ok_or_else(|| UpdateWatchStateError::CategoryNotFound(id.clone()))
    }

    /// The YouTube IDs of the category's downloaded videos not yet watched,
    /// each once.
    fn unwatched_category_youtube_ids(
        &self,
        category: &Category,
    ) -> Result<HashSet<YoutubeVideoId>, UpdateWatchStateError> {
        Ok(self
            .category_video_collector
            .downloaded_videos(category)
            .map_err(UpdateWatchStateError::Repository)?
            .into_iter()
            .filter(|sourced| !sourced.video.watch.is_watched())
            .map(|sourced| sourced.video.youtube_id)
            .collect())
    }

    fn ensure_playlist_exists(
        &self,
        playlist_id: &PlaylistId,
    ) -> Result<(), UpdateWatchStateError> {
        self.playlist_repository
            .find(playlist_id)
            .map_err(UpdateWatchStateError::Repository)?
            .map(|_| ())
            .ok_or_else(|| UpdateWatchStateError::PlaylistNotFound(playlist_id.clone()))
    }

    /// The YouTube IDs of the `Downloaded` videos not yet watched, each once.
    fn unwatched_downloaded_youtube_ids(videos: Vec<Video>) -> HashSet<YoutubeVideoId> {
        videos
            .into_iter()
            .filter(|video| video.is_downloaded_and_unwatched())
            .map(|video| video.youtube_id)
            .collect()
    }

    fn channel_videos(
        &self,
        channel_id: &ChannelHandle,
    ) -> Result<Vec<Video>, UpdateWatchStateError> {
        self.channel_video_repository
            .list_for_channel(channel_id)
            .and_then(|channel_videos| {
                let ids: Vec<VideoId> = channel_videos
                    .into_iter()
                    .map(|channel_video| channel_video.video_id)
                    .collect();
                self.video_repository.find_many(&ids)
            })
            .map_err(UpdateWatchStateError::Repository)
    }

    fn playlist_videos(
        &self,
        playlist_id: &PlaylistId,
    ) -> Result<Vec<Video>, UpdateWatchStateError> {
        self.playlist_video_repository
            .list_for_playlist(playlist_id)
            .and_then(|playlist_videos| {
                let ids: Vec<VideoId> = playlist_videos
                    .into_iter()
                    .map(|playlist_video| playlist_video.video_id)
                    .collect();
                self.video_repository.find_many(&ids)
            })
            .map_err(UpdateWatchStateError::Repository)
    }

    fn mark_copies_watched(
        &self,
        youtube_id: &YoutubeVideoId,
        now: DateTime<Utc>,
    ) -> Result<(), UpdateWatchStateError> {
        self.video_repository
            .find_by_youtube_id(youtube_id)
            .map_err(UpdateWatchStateError::Repository)?
            .iter()
            .try_for_each(|copy| {
                self.video_updater
                    .update(&copy.id, |video| {
                        Some(video.mark_watched(now, WatchedVia::Bulk))
                    })
                    .map(|_| ())
            })
            .map_err(UpdateWatchStateError::Repository)
    }

    /// Every stored copy of video `id`'s YouTube video, as long as at least
    /// one of them is `Downloaded`.
    fn find_downloaded_copies(&self, id: &VideoId) -> Result<Vec<Video>, UpdateWatchStateError> {
        Some(self.find_copies(id)?)
            .filter(|copies| copies.iter().any(|video| video.download.is_downloaded()))
            .ok_or_else(|| UpdateWatchStateError::VideoNotDownloaded(id.clone()))
    }

    /// The stored video `id` with every other stored copy of its YouTube
    /// video: watch state belongs to the YouTube video.
    fn find_copies(&self, id: &VideoId) -> Result<Vec<Video>, UpdateWatchStateError> {
        let video = self
            .video_repository
            .find(id)
            .map_err(UpdateWatchStateError::Repository)?
            .ok_or_else(|| UpdateWatchStateError::VideoNotFound(id.clone()))?;
        self.video_repository
            .find_by_youtube_id(&video.youtube_id)
            .map_err(UpdateWatchStateError::Repository)
    }
}
