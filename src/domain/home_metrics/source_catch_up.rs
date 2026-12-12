use crate::domain::recommendation::{HomeSignals, LegacyBulkMarks, VideoOutcome};
use crate::domain::show::ShowKey;
use crate::domain::video::{SourcedVideo, Video};
use chrono::{DateTime, Utc};
use std::cmp::Reverse;
use std::collections::HashMap;

const TOP_SOURCES: usize = 5;

/// How long a source's videos take to be watched after publication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceCatchUp {
    pub source_name: String,
    pub watched: u32,
    pub median_delay_minutes: i64,
}

impl SourceCatchUp {
    /// Top 5 sources by affinity with a video really watched since `since`;
    /// median publish to watched.
    pub fn of(
        videos: &[SourcedVideo],
        signals: &HomeSignals,
        since: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Vec<Self> {
        let all: Vec<Video> = videos.iter().map(|sourced| sourced.video.clone()).collect();
        let legacy_bulk = LegacyBulkMarks::among(&all);
        let by_source = videos
            .iter()
            .filter_map(|sourced| {
                Self::delay_minutes(&sourced.video, signals, &legacy_bulk, since, now)
                    .map(|delay| (sourced, delay))
            })
            .fold(
                HashMap::<ShowKey, (&SourcedVideo, Vec<i64>)>::new(),
                |mut sources, (sourced, delay)| {
                    sources
                        .entry(sourced.source.show_key())
                        .or_insert((sourced, Vec::new()))
                        .1
                        .push(delay);
                    sources
                },
            );
        let mut ranked: Vec<(u32, Self)> = by_source
            .into_values()
            .map(|(sourced, delays)| {
                (
                    signals.affinity_of(&sourced.source).score_per_mille,
                    Self {
                        source_name: sourced.source.name(),
                        watched: delays.len() as u32,
                        median_delay_minutes: Self::median(delays),
                    },
                )
            })
            .collect();
        ranked.sort_by(|(a_score, a), (b_score, b)| {
            (Reverse(a_score), &a.source_name).cmp(&(Reverse(b_score), &b.source_name))
        });
        ranked
            .into_iter()
            .take(TOP_SOURCES)
            .map(|(_, source)| source)
            .collect()
    }

    /// Publication to watched, of a video marked really watched since `since`.
    fn delay_minutes(
        video: &Video,
        signals: &HomeSignals,
        legacy_bulk: &LegacyBulkMarks,
        since: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Option<i64> {
        let VideoOutcome::ReallyWatched { at } = VideoOutcome::of(video, legacy_bulk, now) else {
            return None;
        };
        signals
            .published_at
            .get(&video.youtube_id)
            .filter(|_| video.watch.watched_at == Some(at) && at >= since)
            .map(|published_at| (at - *published_at).num_minutes())
    }

    /// The middle delay; the mean of the middle two for an even count.
    fn median(mut delays: Vec<i64>) -> i64 {
        delays.sort_unstable();
        let upper = delays.len() / 2;
        let lower = delays.len().saturating_sub(1) / 2;
        delays
            .get(lower)
            .zip(delays.get(upper))
            .map_or(0, |(a, b)| (a + b).div_euclid(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_take_the_mean_of_the_middle_two_for_an_even_count() {
        assert_eq!(SourceCatchUp::median(vec![1200, 600]), 900);
    }
}
