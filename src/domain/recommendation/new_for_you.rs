use super::home_signals::HomeSignals;
use super::new_for_you_pick::NewForYouPick;
use crate::domain::video::SourcedVideo;
use chrono::{DateTime, Utc};

/// Up to `limit − 1` picks plus the wildcard at index 2 when there are at
/// least 2 picks.
pub fn new_for_you(
    _videos: &[SourcedVideo],
    _signals: &HomeSignals,
    _now: DateTime<Utc>,
    _limit: usize,
) -> Vec<NewForYouPick> {
    Vec::new()
}
