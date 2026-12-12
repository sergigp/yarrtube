use super::home_ranking::ranked;
use super::home_signals::HomeSignals;
use super::mood_pick::MoodPick;
use super::mood_picks::MoodPicks;
use super::mood_reason::MoodReason;
use crate::domain::video::SourcedVideo;
use crate::domain::video_tags::Mood;
use chrono::{DateTime, Utc};
use std::collections::HashSet;

/// How many candidates tagged with a row's mood it takes to show it.
pub const MIN_OWN_MOODS: usize = 3;
const HIGH_AFFINITY_SHARE_PERCENT: u32 = 60;

/// The unwatched `candidates` by mood, once per YouTube video, ranked, up to
/// `limit` each; a row with fewer than 3 own moods is empty.
pub fn mood_rows(
    candidates: &[SourcedVideo],
    signals: &HomeSignals,
    now: DateTime<Utc>,
    limit: usize,
) -> MoodPicks {
    let mut seen = HashSet::new();
    let unwatched: Vec<&SourcedVideo> = candidates
        .iter()
        .filter(|sourced| sourced.video.is_downloaded_and_unwatched())
        .filter(|sourced| seen.insert(&sourced.video.youtube_id))
        .collect();
    let row = |mood: Mood| {
        let of_mood: Vec<SourcedVideo> = unwatched
            .iter()
            .filter(|sourced| signals.mood_of(sourced) == Some(mood))
            .map(|sourced| (*sourced).clone())
            .collect();
        let own = of_mood
            .iter()
            .filter(|sourced| signals.own_mood_of(&sourced.video) == Some(mood))
            .count();
        if own < MIN_OWN_MOODS {
            return Vec::new();
        }
        ranked(of_mood, signals, now)
            .into_iter()
            .take(limit)
            .map(|video| MoodPick {
                reason: reason_of(&video, signals),
                video,
            })
            .collect()
    };
    MoodPicks {
        listen: row(Mood::Listen),
        focus: row(Mood::Focus),
    }
}

fn reason_of(video: &SourcedVideo, signals: &HomeSignals) -> MoodReason {
    let watched_share_percent = signals.affinity_of(&video.source).watched_share_percent;
    if signals.video_affinity_of(video).is_topic_driven() {
        MoodReason::TopicAffinity
    } else if watched_share_percent >= HIGH_AFFINITY_SHARE_PERCENT {
        MoodReason::HighAffinity {
            watched_share_percent,
        }
    } else {
        MoodReason::Mood
    }
}
