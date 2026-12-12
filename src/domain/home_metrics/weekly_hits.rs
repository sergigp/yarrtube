use super::metrics_weeks::MetricsWeeks;
use crate::domain::home_visit::HomeVisit;
use crate::domain::video_play::VideoPlay;
use chrono::{DateTime, Utc};

/// The home visits of one 7-day period and how many of them are hits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeeklyHits {
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub visits: u32,
    pub hits: u32,
}

impl WeeklyHits {
    /// One per 7-day period ending now, newest first; a visit is a hit when
    /// one of its plays is.
    pub fn of(
        visits: &[HomeVisit],
        plays: &[VideoPlay],
        weeks: &MetricsWeeks,
        now: DateTime<Utc>,
    ) -> Vec<Self> {
        Vec::new()
    }
}
