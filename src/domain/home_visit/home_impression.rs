use super::home_spot::HomeSpot;
use crate::domain::video::{VideoId, YoutubeVideoId};
use chrono::{DateTime, Utc};

/// A home card actually seen during a visit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeImpression {
    pub spot: HomeSpot,
    pub youtube_id: YoutubeVideoId,
    pub video_id: VideoId,
    pub seen_at: DateTime<Utc>,
}
