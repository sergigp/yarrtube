use super::play_origin::PlayOrigin;
use super::video_play_id::VideoPlayId;
use crate::domain::video::{PlaybackPosition, VideoId, YoutubeVideoId};
use chrono::{DateTime, Utc};

/// One playback of a video: where it started and how far it got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPlay {
    pub id: VideoPlayId,
    pub video_id: VideoId,
    pub youtube_id: YoutubeVideoId,
    pub origin: PlayOrigin,
    pub started_at: DateTime<Utc>,
    pub furthest_position: PlaybackPosition,
    pub became_watched: bool,
    /// First time the furthest position reached half the known duration, or
    /// the play made the video watched.
    pub half_watched_at: Option<DateTime<Utc>>,
    pub rewatch: bool,
}

impl VideoPlay {
    /// Furthest position becomes the larger one; once watched through it,
    /// stays so.
    pub fn record_progress(
        self,
        position: PlaybackPosition,
        duration_seconds: Option<i64>,
        became_watched: bool,
        now: DateTime<Utc>,
    ) -> Self {
        let furthest_position = if position.seconds() > self.furthest_position.seconds() {
            position
        } else {
            self.furthest_position
        };
        Self {
            furthest_position,
            became_watched: self.became_watched || became_watched,
            ..self
        }
    }
}
