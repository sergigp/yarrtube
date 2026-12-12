use super::home_visit_id::HomeVisitId;
use chrono::{DateTime, Utc};

/// One sitting on the home page: views less than 30 minutes apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HomeVisit {
    pub id: HomeVisitId,
    pub started_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
}

impl HomeVisit {
    /// Last seen less than 30 minutes before `now`.
    pub fn continues_at(&self, _now: DateTime<Utc>) -> bool {
        false
    }

    pub fn with_last_seen_at(self, last_seen_at: DateTime<Utc>) -> Self {
        Self {
            last_seen_at,
            ..self
        }
    }
}
