use super::home_hit::is_home_hit;
use super::metrics_weeks::MetricsWeeks;
use crate::domain::home_visit::{HomeVisit, HomeVisitId};
use crate::domain::video_play::VideoPlay;
use chrono::{DateTime, Duration, Utc};
use std::collections::HashSet;

const WEEK: Duration = Duration::days(7);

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
        let hit_visits: HashSet<HomeVisitId> = plays
            .iter()
            .filter(|play| is_home_hit(play))
            .filter_map(|play| play.origin.home_spot().map(|spot| spot.visit_id))
            .collect();
        (0..weeks.value() as i32)
            .map(|ago| {
                let ends_at = now - WEEK * ago;
                Self::between(visits, &hit_visits, ends_at - WEEK, ends_at)
            })
            .collect()
    }

    fn between(
        visits: &[HomeVisit],
        hit_visits: &HashSet<HomeVisitId>,
        starts_at: DateTime<Utc>,
        ends_at: DateTime<Utc>,
    ) -> Self {
        let in_period: Vec<&HomeVisit> = visits
            .iter()
            .filter(|visit| visit.started_at > starts_at && visit.started_at <= ends_at)
            .collect();
        Self {
            starts_at,
            ends_at,
            visits: in_period.len() as u32,
            hits: in_period
                .iter()
                .filter(|visit| hit_visits.contains(&visit.id))
                .count() as u32,
        }
    }
}
