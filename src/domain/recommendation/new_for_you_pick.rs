use super::new_for_you_reason::NewForYouReason;
use crate::domain::video::SourcedVideo;

/// A video picked for "New for you".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewForYouPick {
    pub video: SourcedVideo,
    pub reason: NewForYouReason,
}
