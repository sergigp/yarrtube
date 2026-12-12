use super::metrics_row::MetricsRow;
use crate::domain::video_play::VideoPlay;

/// How many home plays started from one card position of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickedPosition {
    pub row: MetricsRow,
    pub position: u32,
    pub plays: u32,
}

impl ClickedPosition {
    /// Home plays per row and position, by row order then position.
    pub fn of(plays: &[VideoPlay]) -> Vec<Self> {
        Vec::new()
    }
}
