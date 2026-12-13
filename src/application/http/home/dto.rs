use crate::domain::home_metrics::{
    ClickedPosition, HomeMetrics, RowHits, SourceCatchUp, TopRowNeglect, WeeklyHits,
};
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

#[derive(Debug, Deserialize)]
pub struct HomeMetricsQuery {
    #[serde(default)]
    pub weeks: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct HomeMetricsResponse {
    pub weeks: Vec<MetricsWeekResponse>,
    pub rows: Vec<RowHitsResponse>,
    pub positions: Vec<ClickedPositionResponse>,
    pub top_row: TopRowResponse,
    pub catch_up: Vec<SourceCatchUpResponse>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct MetricsWeekResponse {
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub visits: u32,
    pub hits: u32,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct RowHitsResponse {
    pub row: &'static str,
    pub cards_seen: u32,
    pub plays: u32,
    pub hits: u32,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct ClickedPositionResponse {
    pub row: &'static str,
    pub position: u32,
    pub plays: u32,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct TopRowResponse {
    pub seen: u32,
    pub ignored: u32,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct SourceCatchUpResponse {
    pub source_name: String,
    pub watched: u32,
    pub median_delay_minutes: i64,
}

impl From<HomeMetrics> for HomeMetricsResponse {
    fn from(metrics: HomeMetrics) -> Self {
        Self {
            weeks: metrics.weeks.into_iter().map(Into::into).collect(),
            rows: metrics.rows.into_iter().map(Into::into).collect(),
            positions: metrics.positions.into_iter().map(Into::into).collect(),
            top_row: metrics.top_row.into(),
            catch_up: metrics.catch_up.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<WeeklyHits> for MetricsWeekResponse {
    fn from(week: WeeklyHits) -> Self {
        Self {
            starts_at: week.starts_at,
            ends_at: week.ends_at,
            visits: week.visits,
            hits: week.hits,
        }
    }
}

impl From<RowHits> for RowHitsResponse {
    fn from(row: RowHits) -> Self {
        Self {
            row: row.row.as_str(),
            cards_seen: row.cards_seen,
            plays: row.plays,
            hits: row.hits,
        }
    }
}

impl From<ClickedPosition> for ClickedPositionResponse {
    fn from(clicked: ClickedPosition) -> Self {
        Self {
            row: clicked.row.as_str(),
            position: clicked.position,
            plays: clicked.plays,
        }
    }
}

impl From<TopRowNeglect> for TopRowResponse {
    fn from(top_row: TopRowNeglect) -> Self {
        Self {
            seen: top_row.seen,
            ignored: top_row.ignored,
        }
    }
}

impl From<SourceCatchUp> for SourceCatchUpResponse {
    fn from(source: SourceCatchUp) -> Self {
        Self {
            source_name: source.source_name,
            watched: source.watched,
            median_delay_minutes: source.median_delay_minutes,
        }
    }
}
