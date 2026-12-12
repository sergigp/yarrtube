use crate::domain::home_visit::HomeVisit;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, PartialEq)]
pub struct HomeVisitResponse {
    pub id: i64,
    pub started_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct RecordImpressionRequest {
    #[serde(default)]
    pub video_id: Option<String>,
    #[serde(default)]
    pub row: Option<String>,
    #[serde(default)]
    pub position: Option<i64>,
    #[serde(default)]
    pub category_id: Option<String>,
}

impl From<HomeVisit> for HomeVisitResponse {
    fn from(visit: HomeVisit) -> Self {
        Self {
            id: visit.id.value(),
            started_at: visit.started_at,
        }
    }
}
