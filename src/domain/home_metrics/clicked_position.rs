use super::metrics_row::MetricsRow;
use crate::domain::video_play::VideoPlay;
use std::collections::BTreeMap;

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
        plays
            .iter()
            .filter_map(|play| play.origin.home_spot())
            .fold(
                BTreeMap::<(MetricsRow, u32), u32>::new(),
                |mut counts, spot| {
                    *counts
                        .entry((MetricsRow::of(&spot.row), spot.position.value()))
                        .or_default() += 1;
                    counts
                },
            )
            .into_iter()
            .map(|((row, position), plays)| Self {
                row,
                position,
                plays,
            })
            .collect()
    }
}
