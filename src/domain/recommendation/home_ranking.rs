use super::home_signals::HomeSignals;
use crate::domain::video::SourcedVideo;
use chrono::{DateTime, Utc};

const FRESHNESS_HALF_LIFE_HOURS: f64 = 72.0;
const SECONDS_PER_HOUR: f64 = 3_600.0;

/// The one ranking: video affinity × freshness (half-life 72 h) × fatigue factor,
/// ties newest sync first.
pub fn ranked(
    videos: Vec<SourcedVideo>,
    signals: &HomeSignals,
    now: DateTime<Utc>,
) -> Vec<SourcedVideo> {
    let mut scored: Vec<(f64, SourcedVideo)> = videos
        .into_iter()
        .map(|video| (score_of(&video, signals, now), video))
        .collect();
    scored.sort_by(|(first_score, first), (second_score, second)| {
        second_score
            .total_cmp(first_score)
            .then_with(|| second.video.created_at.cmp(&first.video.created_at))
    });
    scored.into_iter().map(|(_, video)| video).collect()
}

pub fn score_of(video: &SourcedVideo, signals: &HomeSignals, now: DateTime<Utc>) -> f64 {
    let published_at = signals
        .published_at
        .get(&video.video.youtube_id)
        .copied()
        .or(video.video.synced_at)
        .unwrap_or(video.video.created_at);
    let age_hours = (now - published_at).num_seconds().max(0) as f64 / SECONDS_PER_HOUR;
    let freshness = 0.5_f64.powf(age_hours / FRESHNESS_HALF_LIFE_HOURS);
    signals.video_affinity_of(video).score()
        * freshness
        * signals.fatigue_of(&video.video.youtube_id).factor()
}
