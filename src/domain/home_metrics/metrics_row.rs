use crate::domain::home_visit::HomeRow;

/// A home row as the metrics count it, in home order; every category section
/// is one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MetricsRow {
    NewForYou,
    Wildcard,
    Listen,
    Focus,
    ContinueWatching,
    Categories,
    QuickWatches,
    Latest,
}

impl MetricsRow {
    pub fn of(row: &HomeRow) -> Self {
        match row {
            HomeRow::NewForYou => Self::NewForYou,
            HomeRow::Wildcard => Self::Wildcard,
            HomeRow::Listen => Self::Listen,
            HomeRow::Focus => Self::Focus,
            HomeRow::ContinueWatching => Self::ContinueWatching,
            HomeRow::Category(_) => Self::Categories,
            HomeRow::QuickWatches => Self::QuickWatches,
            HomeRow::Latest => Self::Latest,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NewForYou => "new_for_you",
            Self::Wildcard => "wildcard",
            Self::Listen => "listen",
            Self::Focus => "focus",
            Self::ContinueWatching => "continue_watching",
            Self::Categories => "category",
            Self::QuickWatches => "quick_watches",
            Self::Latest => "latest",
        }
    }
}
