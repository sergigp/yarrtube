use super::metrics_row::MetricsRow;
use crate::domain::home_visit::HomeImpression;
use crate::domain::video_play::VideoPlay;

/// What one home row led to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowHits {
    pub row: MetricsRow,
    pub cards_seen: u32,
    pub plays: u32,
    pub hits: u32,
}

impl RowHits {
    /// Rows with impressions or home plays, in home order.
    pub fn of(impressions: &[HomeImpression], plays: &[VideoPlay]) -> Vec<Self> {
        Vec::new()
    }
}
