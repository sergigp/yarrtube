use super::home_hit::is_home_hit;
use super::metrics_row::MetricsRow;
use crate::domain::home_visit::HomeImpression;
use crate::domain::video_play::VideoPlay;
use std::collections::BTreeMap;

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
        let seen = impressions.iter().fold(
            BTreeMap::<MetricsRow, Self>::new(),
            |mut rows, impression| {
                let row = MetricsRow::of(&impression.spot.row);
                rows.entry(row)
                    .or_insert_with(|| Self::empty(row))
                    .cards_seen += 1;
                rows
            },
        );
        plays
            .iter()
            .filter_map(|play| play.origin.home_spot().map(|spot| (spot, play)))
            .fold(seen, |mut rows, (spot, play)| {
                let row = MetricsRow::of(&spot.row);
                let counted = rows.entry(row).or_insert_with(|| Self::empty(row));
                counted.plays += 1;
                counted.hits += u32::from(is_home_hit(play));
                rows
            })
            .into_values()
            .collect()
    }

    fn empty(row: MetricsRow) -> Self {
        Self {
            row,
            cards_seen: 0,
            plays: 0,
            hits: 0,
        }
    }
}
