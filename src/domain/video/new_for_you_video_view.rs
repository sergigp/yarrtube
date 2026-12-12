use super::home_video_view::HomeVideoView;
use crate::domain::recommendation::NewForYouReason;

/// A "New for you" card: a home card and why it is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewForYouVideoView {
    pub video: HomeVideoView,
    pub reason: NewForYouReason,
}
