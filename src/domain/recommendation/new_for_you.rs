use super::home_ranking::ranked;
use super::home_signals::HomeSignals;
use super::new_for_you_pick::NewForYouPick;
use super::new_for_you_reason::NewForYouReason;
use super::source_affinity::SourceAffinity;
use crate::domain::video::SourcedVideo;
use chrono::{DateTime, Duration, Utc};
use std::collections::HashSet;

const NEW_FOR: Duration = Duration::days(7);
const HIGH_AFFINITY_SHARE_PERCENT: u32 = 60;
const MIN_PICKS_FOR_WILDCARD: usize = 2;
const WILDCARD_INDEX: usize = 2;
const WILDCARD_CANDIDATES: usize = 5;

/// Up to `limit − 1` picks plus the wildcard at index 2 when there are at
/// least 2 picks.
pub fn new_for_you(
    videos: &[SourcedVideo],
    signals: &HomeSignals,
    now: DateTime<Utc>,
    limit: usize,
) -> Vec<NewForYouPick> {
    if limit == 0 {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let candidates = videos
        .iter()
        .filter(|sourced| qualifies(sourced, signals, now))
        .filter(|sourced| seen.insert(&sourced.video.youtube_id))
        .cloned()
        .collect();
    let ranked = ranked(candidates, signals, now);
    let mut picks: Vec<NewForYouPick> = ranked
        .iter()
        .filter(|sourced| signals.affinity_of(&sourced.source).is_followed())
        .take(limit - 1)
        .map(|sourced| NewForYouPick {
            video: sourced.clone(),
            reason: reason_of(signals.affinity_of(&sourced.source)),
        })
        .collect();
    if picks.len() >= MIN_PICKS_FOR_WILDCARD
        && let Some(wildcard) = wildcard(&ranked, signals)
    {
        picks.insert(
            WILDCARD_INDEX,
            NewForYouPick {
                video: wildcard,
                reason: NewForYouReason::Wildcard,
            },
        );
    }
    picks
}

/// Unwatched, not started, published within the past 7 days and not held
/// back.
fn qualifies(sourced: &SourcedVideo, signals: &HomeSignals, now: DateTime<Utc>) -> bool {
    let video = &sourced.video;
    !video.watch.is_watched()
        && !video
            .watch
            .position
            .is_started(video.download.duration_seconds())
        && signals
            .published_at
            .get(&video.youtube_id)
            .is_some_and(|published_at| now - *published_at <= NEW_FOR)
        && !signals.is_held_back(video, now)
}

fn reason_of(affinity: SourceAffinity) -> NewForYouReason {
    if affinity.watched_share_percent >= HIGH_AFFINITY_SHARE_PERCENT {
        NewForYouReason::HighAffinity {
            watched_share_percent: affinity.watched_share_percent,
        }
    } else {
        NewForYouReason::FreshFromFollowed
    }
}

/// One of the best few videos of the sources watched now and then, the next
/// one at each visit.
fn wildcard(ranked: &[SourcedVideo], signals: &HomeSignals) -> Option<SourcedVideo> {
    let candidates: Vec<&SourcedVideo> = ranked
        .iter()
        .filter(|sourced| signals.affinity_of(&sourced.source).is_wildcard_source())
        .take(WILDCARD_CANDIDATES)
        .collect();
    let visit = signals.latest_visit.map_or(0, |id| id.value());
    let index = visit.unsigned_abs() as usize % candidates.len().max(1);
    candidates.get(index).map(|sourced| (*sourced).clone())
}
