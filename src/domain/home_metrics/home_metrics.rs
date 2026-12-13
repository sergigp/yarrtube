use super::clicked_position::ClickedPosition;
use super::row_hits::RowHits;
use super::source_catch_up::SourceCatchUp;
use super::top_row_neglect::TopRowNeglect;
use super::weekly_hits::WeeklyHits;

/// The home hit rate and its supporting measures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeMetrics {
    pub weeks: Vec<WeeklyHits>,
    pub rows: Vec<RowHits>,
    pub positions: Vec<ClickedPosition>,
    pub top_row: TopRowNeglect,
    pub catch_up: Vec<SourceCatchUp>,
}
