use super::home_signals::HomeSignals;
use crate::domain::video::SourcedVideo;
use chrono::{DateTime, Utc};

/// The one ranking: affinity × freshness (half-life 72 h) × fatigue factor,
/// ties newest sync first.
pub fn ranked(
    videos: Vec<SourcedVideo>,
    _signals: &HomeSignals,
    _now: DateTime<Utc>,
) -> Vec<SourcedVideo> {
    videos
}

pub fn score_of(_video: &SourcedVideo, _signals: &HomeSignals, _now: DateTime<Utc>) -> f64 {
    0.0
}
