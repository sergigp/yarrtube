use super::play_origin::PlayOrigin;
use crate::domain::video::{VideoId, YoutubeVideoId};
use chrono::{DateTime, Utc};

/// A play not yet stored, so not yet numbered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewVideoPlay {
    pub video_id: VideoId,
    pub youtube_id: YoutubeVideoId,
    pub origin: PlayOrigin,
    pub started_at: DateTime<Utc>,
    /// The video was watched when the play started, or it picks up an
    /// unfinished rewatch.
    pub rewatch: bool,
}
