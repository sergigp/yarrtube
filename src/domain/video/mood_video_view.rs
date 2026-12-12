use super::home_video_view::HomeVideoView;
use crate::domain::recommendation::MoodReason;

/// A mood row card: a home card and why it is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoodVideoView {
    pub video: HomeVideoView,
    pub reason: MoodReason,
}
