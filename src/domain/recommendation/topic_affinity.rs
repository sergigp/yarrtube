use super::affinity_evidence::AffinityEvidence;
use super::source_affinity::SourceAffinity;
use super::video_outcome::VideoOutcome;
use chrono::{DateTime, Utc};

const MIN_EVALUATED: usize = 5;

/// Weighted watched share of the evaluated videos of a source with one topic
/// (or with any tag): the videos `SourceAffinity` evaluates, newest counting
/// most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopicAffinity {
    /// 0..=1000.
    pub share_per_mille: u32,
    pub evaluated: usize,
}

impl TopicAffinity {
    pub fn of(evidence: &[AffinityEvidence], now: DateTime<Utc>) -> Self {
        let videos = SourceAffinity::evaluated(evidence, now);
        let (watched, total) = videos
            .iter()
            .fold((0.0_f64, 0.0_f64), |(watched, total), video| {
                let weight = SourceAffinity::weight(video.published_at, now);
                let credit = match video.outcome {
                    VideoOutcome::ReallyWatched { .. } => weight,
                    VideoOutcome::Abandoned | VideoOutcome::NotWatched => 0.0,
                };
                (watched + credit, total + weight)
            });
        let share = if videos.is_empty() {
            0.0
        } else {
            watched / total
        };
        Self {
            share_per_mille: (share * 1000.0).round() as u32,
            evaluated: videos.len(),
        }
    }

    /// Whether there is enough to go by.
    pub fn counts(&self) -> bool {
        self.evaluated >= MIN_EVALUATED
    }

    #[cfg(test)]
    pub fn share(&self) -> f64 {
        f64::from(self.share_per_mille) / 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn it_should_share_the_watched_videos_of_a_pair() {
        let evidence = [vec![video(3, true); 3], vec![video(3, false); 3]].concat();

        let affinity = TopicAffinity::of(&evidence, now());

        assert_eq!(
            affinity,
            TopicAffinity {
                share_per_mille: 500,
                evaluated: 6
            }
        );
        assert!(affinity.counts());
    }

    #[test]
    fn it_should_not_count_a_pair_with_fewer_than_5_videos() {
        assert!(!TopicAffinity::of(&[video(3, true); 4], now()).counts());
    }

    #[test]
    fn it_should_count_newer_videos_more() {
        let mut evidence = vec![video(2, true); 4];
        evidence.push(video(60, false));

        assert!(TopicAffinity::of(&evidence, now()).share() > 0.8);
    }

    #[test]
    fn it_should_leave_fresh_unwatched_videos_out() {
        let evidence = [video(3, true), video(1, false)];

        assert_eq!(
            TopicAffinity::of(&evidence, now()),
            TopicAffinity {
                share_per_mille: 1000,
                evaluated: 1
            }
        );
    }

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap()
    }

    fn video(days_ago: i64, watched: bool) -> AffinityEvidence {
        let published_at = now() - Duration::days(days_ago);
        AffinityEvidence::Video {
            published_at,
            outcome: if watched {
                VideoOutcome::ReallyWatched { at: published_at }
            } else {
                VideoOutcome::NotWatched
            },
            favorite: false,
        }
    }
}
