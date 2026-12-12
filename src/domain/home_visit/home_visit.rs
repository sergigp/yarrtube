use super::home_visit_id::HomeVisitId;
use chrono::{DateTime, Duration, Utc};

const VISIT_GAP: Duration = Duration::minutes(30);

/// One sitting on the home page: views less than 30 minutes apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HomeVisit {
    pub id: HomeVisitId,
    pub started_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
}

impl HomeVisit {
    /// Last seen less than 30 minutes before `now`.
    pub fn continues_at(&self, now: DateTime<Utc>) -> bool {
        now - self.last_seen_at < VISIT_GAP
    }

    pub fn with_last_seen_at(self, last_seen_at: DateTime<Utc>) -> Self {
        Self {
            last_seen_at,
            ..self
        }
    }
}
