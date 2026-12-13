use super::play_origin::PlayOrigin;
use super::played_seconds::PlayedSeconds;
use super::video_play_id::VideoPlayId;
use crate::domain::video::{PlaybackPosition, VideoId, YoutubeVideoId};
use chrono::{DateTime, Utc};

const ENGAGED_AFTER_SECONDS: i64 = 480;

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
    /// The most played time any report of this play gave.
    pub played: PlayedSeconds,
    /// First time `played` reached half the known duration or 480 s.
    pub engaged_at: Option<DateTime<Utc>>,
    pub rewatch: bool,
}

impl VideoPlay {
    /// Furthest position becomes the larger one; once watched through it,
    /// stays so. Only what was played engages it, not where it got to.
    pub fn record_progress(
        self,
        position: PlaybackPosition,
        played: PlayedSeconds,
        duration_seconds: Option<i64>,
        became_watched: bool,
        now: DateTime<Utc>,
    ) -> Self {
        let furthest_position = if position.seconds() > self.furthest_position.seconds() {
            position
        } else {
            self.furthest_position
        };
        let played = self.played.max(played);
        let half = duration_seconds.is_some_and(|duration| played.seconds() * 2 >= duration);
        let engaged = half || played.seconds() >= ENGAGED_AFTER_SECONDS;
        Self {
            furthest_position,
            became_watched: self.became_watched || became_watched,
            played,
            engaged_at: self.engaged_at.or_else(|| engaged.then_some(now)),
            ..self
        }
    }

    /// A rewatch that never made the video watched again: the next play of its
    /// YouTube video continues it.
    pub fn leaves_a_rewatch_unfinished(&self) -> bool {
        self.rewatch && !self.became_watched
    }
}
