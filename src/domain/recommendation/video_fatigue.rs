use crate::domain::home_visit::{HomeImpression, HomeVisitId};
use chrono::{DateTime, Duration, Utc};
use std::collections::HashSet;

/// How long an impression counts.
const REMEMBERED: Duration = Duration::days(30);
const FATIGUED_OUT_VISITS: u32 = 8;

/// How many home visits showed a video that was not played since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFatigue {
    ignored_visits: u32,
}

impl VideoFatigue {
    /// `impressions` of one YouTube video.
    pub fn of(
        impressions: &[HomeImpression],
        last_played_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Self {
        let visits: HashSet<HomeVisitId> = impressions
            .iter()
            .filter(|impression| impression.seen_at >= now - REMEMBERED)
            .filter(|impression| {
                last_played_at.is_none_or(|played_at| impression.seen_at > played_at)
            })
            .map(|impression| impression.spot.visit_id)
            .collect();
        Self {
            ignored_visits: visits.len() as u32,
        }
    }

    pub fn none() -> Self {
        Self { ignored_visits: 0 }
    }

    pub fn is_fatigued_out(&self) -> bool {
        self.ignored_visits >= FATIGUED_OUT_VISITS
    }

    /// 1 − ignored / 8, floored at 0.
    pub fn factor(&self) -> f64 {
        (1.0 - f64::from(self.ignored_visits) / f64::from(FATIGUED_OUT_VISITS)).max(0.0)
    }
}
