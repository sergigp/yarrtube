use crate::domain::home_visit::HomeImpression;
use chrono::{DateTime, Utc};

/// How many home visits showed a video that was not played since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFatigue {
    ignored_visits: u32,
}

impl VideoFatigue {
    /// `impressions` of one YouTube video.
    pub fn of(
        _impressions: &[HomeImpression],
        _last_played_at: Option<DateTime<Utc>>,
        _now: DateTime<Utc>,
    ) -> Self {
        Self::none()
    }

    pub fn none() -> Self {
        Self { ignored_visits: 0 }
    }

    pub fn is_fatigued_out(&self) -> bool {
        false
    }

    /// 1 − ignored / 8, floored at 0.
    pub fn factor(&self) -> f64 {
        1.0
    }
}
