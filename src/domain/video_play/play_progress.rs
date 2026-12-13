use super::played_seconds::PlayedSeconds;
use super::video_play_id::VideoPlayId;

/// What a progress report says about its play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayProgress {
    pub play_id: VideoPlayId,
    pub played: PlayedSeconds,
}
