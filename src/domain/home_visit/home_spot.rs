use super::home_row::HomeRow;
use super::home_visit_id::HomeVisitId;
use super::row_position::RowPosition;

/// Where a card sat in a home visit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeSpot {
    pub visit_id: HomeVisitId,
    pub row: HomeRow,
    pub position: RowPosition,
}
