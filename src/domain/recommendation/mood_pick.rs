use super::mood_reason::MoodReason;
use crate::domain::video::SourcedVideo;

/// A video of a mood row and why it is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoodPick {
    pub video: SourcedVideo,
    pub reason: MoodReason,
}
