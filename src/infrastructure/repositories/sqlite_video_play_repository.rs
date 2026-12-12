use crate::domain::video::PlaybackPosition;
use crate::domain::video_play::{NewVideoPlay, VideoPlay, VideoPlayId};
use crate::infrastructure::shared::sqlite_connection::Database;
use chrono::{DateTime, Utc};

pub trait VideoPlayRepository: Send + Sync {
    /// Allocates the next id.
    fn insert(&self, play: &NewVideoPlay) -> anyhow::Result<VideoPlay>;
    fn find(&self, id: &VideoPlayId) -> anyhow::Result<Option<VideoPlay>>;
    /// Writes how far the play got.
    fn save(&self, play: &VideoPlay) -> anyhow::Result<()>;
    fn delete_started_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()>;
}

pub struct SqliteVideoPlayRepository {
    db: Database,
}

impl SqliteVideoPlayRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl VideoPlayRepository for SqliteVideoPlayRepository {
    fn insert(&self, play: &NewVideoPlay) -> anyhow::Result<VideoPlay> {
        Ok(VideoPlay {
            id: VideoPlayId::new(1)?,
            video_id: play.video_id.clone(),
            youtube_id: play.youtube_id.clone(),
            origin: play.origin.clone(),
            started_at: play.started_at,
            furthest_position: PlaybackPosition::start(),
            became_watched: false,
        })
    }

    fn find(&self, _id: &VideoPlayId) -> anyhow::Result<Option<VideoPlay>> {
        Ok(None)
    }

    fn save(&self, _play: &VideoPlay) -> anyhow::Result<()> {
        Ok(())
    }

    fn delete_started_before(&self, _cutoff: DateTime<Utc>) -> anyhow::Result<()> {
        Ok(())
    }
}
