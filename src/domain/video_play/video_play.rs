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
}

impl VideoPlay {
    /// Furthest position becomes the larger one; once watched through it,
    /// stays so.
    pub fn record_progress(self, position: PlaybackPosition, became_watched: bool) -> Self {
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
