use crate::domain::home_visit::{HomeImpression, HomeRow};
use crate::domain::video::YoutubeVideoId;
use crate::domain::video_play::VideoPlay;
use chrono::{DateTime, Utc};
use std::collections::HashMap;

const IGNORED_FROM_VISITS: usize = 3;

/// How much of "New for you" is seen over and over without being played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopRowNeglect {
    pub seen: u32,
    pub ignored: u32,
}

impl TopRowNeglect {
    /// YouTube videos seen in new_for_you or wildcard; ignored: seen there in
    /// at least 3 visits, no play since first seen there.
    pub fn of(impressions: &[HomeImpression], plays: &[VideoPlay]) -> Self {
        let seen = Self::seen_in_new_for_you(impressions);
        let ignored = seen
            .iter()
            .filter(|(youtube_id, (first_seen_at, visits))| {
                *visits >= IGNORED_FROM_VISITS
                    && !plays.iter().any(|play| {
                        &play.youtube_id == **youtube_id && play.started_at >= *first_seen_at
                    })
            })
            .count();
        Self {
            seen: seen.len() as u32,
            ignored: ignored as u32,
        }
    }

    /// Each video seen there: when first, and in how many visits (one
    /// impression per visit).
    fn seen_in_new_for_you(
        impressions: &[HomeImpression],
    ) -> HashMap<&YoutubeVideoId, (DateTime<Utc>, usize)> {
        impressions
            .iter()
            .filter(|impression| Self::is_top_row(&impression.spot.row))
            .fold(HashMap::new(), |mut seen, impression| {
                let (first_seen_at, visits) = seen
                    .entry(&impression.youtube_id)
                    .or_insert((impression.seen_at, 0));
                *first_seen_at = impression.seen_at.min(*first_seen_at);
                *visits += 1;
                seen
            })
    }

    /// "New for you", the wildcard card included.
    fn is_top_row(row: &HomeRow) -> bool {
        match row {
            HomeRow::NewForYou | HomeRow::Wildcard => true,
            HomeRow::ContinueWatching
            | HomeRow::Category(_)
            | HomeRow::QuickWatches
            | HomeRow::Latest
            | HomeRow::Listen
            | HomeRow::Focus => false,
        }
    }
}
