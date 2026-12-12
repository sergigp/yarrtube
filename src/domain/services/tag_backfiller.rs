use crate::domain::category::CategoryMember;
use crate::domain::task::Task;
use crate::domain::video::{StepStatus, Video, VideoId};
use crate::domain::video_tags::TagBackfill;
use crate::infrastructure::repositories::sqlite_channel_repository::ChannelRepository;
use crate::infrastructure::repositories::sqlite_channel_video_repository::ChannelVideoRepository;
use crate::infrastructure::repositories::sqlite_playlist_repository::PlaylistRepository;
use crate::infrastructure::repositories::sqlite_playlist_video_repository::PlaylistVideoRepository;
use crate::infrastructure::repositories::sqlite_preferences_repository::PreferencesRepository;
use crate::infrastructure::repositories::sqlite_task_repository::TaskRepository;
use crate::infrastructure::repositories::sqlite_video_metadata_repository::VideoMetadataRepository;
use crate::infrastructure::repositories::sqlite_video_repository::VideoRepository;
use crate::infrastructure::shared::system_clock::Clock;
use chrono::{DateTime, Utc};
use std::sync::Arc;
use tracing::info;

/// Queues the tagging of the videos still to tag — see the `video-tagging`
/// capability.
#[derive(Clone)]
pub struct TagBackfiller {
    preferences_repository: Arc<dyn PreferencesRepository>,
    channel_repository: Arc<dyn ChannelRepository>,
    channel_video_repository: Arc<dyn ChannelVideoRepository>,
    playlist_repository: Arc<dyn PlaylistRepository>,
    playlist_video_repository: Arc<dyn PlaylistVideoRepository>,
    video_repository: Arc<dyn VideoRepository>,
    video_metadata_repository: Arc<dyn VideoMetadataRepository>,
    task_repository: Arc<dyn TaskRepository>,
    clock: Arc<dyn Clock>,
}

impl TagBackfiller {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        preferences_repository: Arc<dyn PreferencesRepository>,
        channel_repository: Arc<dyn ChannelRepository>,
        channel_video_repository: Arc<dyn ChannelVideoRepository>,
        playlist_repository: Arc<dyn PlaylistRepository>,
        playlist_video_repository: Arc<dyn PlaylistVideoRepository>,
        video_repository: Arc<dyn VideoRepository>,
        video_metadata_repository: Arc<dyn VideoMetadataRepository>,
        task_repository: Arc<dyn TaskRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            preferences_repository,
            channel_repository,
            channel_video_repository,
            playlist_repository,
            playlist_video_repository,
            video_repository,
            video_metadata_repository,
            task_repository,
            clock,
        }
    }
}

pub trait TagBackfillerApi: Send + Sync {
    /// Schedules `backfill_tags` at `run_at` while tagging is available.
    fn request_backfill(&self, run_at: DateTime<Utc>) -> anyhow::Result<()>;
    /// Queues `tag_video` for every eligible Pending video of the home
    /// sources; logs the counts.
    fn backfill(&self) -> anyhow::Result<TagBackfill>;
}

impl TagBackfillerApi for TagBackfiller {
    fn request_backfill(&self, run_at: DateTime<Utc>) -> anyhow::Result<()> {
        if !self.tagging_available()? {
            return Ok(());
        }
        self.task_repository.schedule(&Task::BackfillTags, run_at)
    }

    fn backfill(&self) -> anyhow::Result<TagBackfill> {
        if !self.tagging_available()? {
            info!("skipped tag backfill, AI tagging is off");
            return Ok(TagBackfill::default());
        }
        let counts = self
            .home_videos()?
            .iter()
            .try_fold(TagBackfill::default(), |counts, video| {
                self.queue(counts, video)
            })?;
        info!(
            eligible = counts.eligible,
            queued = counts.queued,
            already_tagged = counts.already_tagged,
            skipped = counts.skipped,
            "tag backfill"
        );
        Ok(counts)
    }
}

impl TagBackfiller {
    fn tagging_available(&self) -> anyhow::Result<bool> {
        Ok(self
            .preferences_repository
            .find()?
            .unwrap_or_default()
            .tagging_available())
    }

    /// The downloaded videos of every channel and every playlist not
    /// excluded from home.
    fn home_videos(&self) -> anyhow::Result<Vec<Video>> {
        let channels = self
            .channel_repository
            .list()?
            .into_iter()
            .map(|channel| CategoryMember::Channel(channel.id));
        let playlists = self
            .playlist_repository
            .list()?
            .into_iter()
            .filter(|playlist| !playlist.exclude_from_home)
            .map(|playlist| CategoryMember::Playlist(playlist.id));
        let ids = channels.chain(playlists).try_fold(
            Vec::new(),
            |mut ids: Vec<VideoId>, source| -> anyhow::Result<Vec<VideoId>> {
                ids.extend(self.video_ids(&source)?);
                Ok(ids)
            },
        )?;
        Ok(self
            .video_repository
            .find_many(&ids)?
            .into_iter()
            .filter(|video| video.download.is_downloaded())
            .collect())
    }

    fn video_ids(&self, source: &CategoryMember) -> anyhow::Result<Vec<VideoId>> {
        Ok(match source {
            CategoryMember::Channel(id) => self
                .channel_video_repository
                .list_for_channel(id)?
                .into_iter()
                .map(|video| video.video_id)
                .collect(),
            CategoryMember::Playlist(id) => self
                .playlist_video_repository
                .list_for_playlist(id)?
                .into_iter()
                .map(|video| video.video_id)
                .collect(),
        })
    }

    /// `counts` with `video` counted, and its tagging queued if it is to be.
    fn queue(&self, counts: TagBackfill, video: &Video) -> anyhow::Result<TagBackfill> {
        let published_at = self
            .video_metadata_repository
            .find(&video.id)?
            .map(|metadata| metadata.published_at);
        let now = self.clock.now();
        if !video.needs_tagging(published_at, now) {
            return Ok(TagBackfill {
                skipped: counts.skipped + 1,
                ..counts
            });
        }
        let counts = TagBackfill {
            eligible: counts.eligible + 1,
            ..counts
        };
        Ok(match video.tagging.status {
            StepStatus::Done => TagBackfill {
                already_tagged: counts.already_tagged + 1,
                ..counts
            },
            StepStatus::Pending => {
                let task = Task::TagVideo {
                    video_id: video.id.as_str().to_string(),
                };
                self.task_repository.schedule(&task, now)?;
                TagBackfill {
                    queued: counts.queued + 1,
                    ..counts
                }
            }
            StepStatus::Retrying | StepStatus::Failed | StepStatus::Unavailable => counts,
        })
    }
}
