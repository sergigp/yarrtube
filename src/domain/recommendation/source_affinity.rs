use super::affinity_evidence::AffinityEvidence;
use super::video_outcome::VideoOutcome;
use chrono::{DateTime, Duration, Utc};

const EVALUATED_AGE: Duration = Duration::days(90);
const EVALUATED_MAX: usize = 20;
/// How long an unwatched video has before it counts against its source.
const GRACE: Duration = Duration::hours(48);
const FAST_WATCH: Duration = Duration::hours(24);
const SLOW_WATCH: Duration = Duration::days(7);
const WEIGHT_HALF_LIFE_DAYS: f64 = 30.0;
const SECONDS_PER_DAY: f64 = 86_400.0;
const WATCHED_CREDIT: f64 = 0.8;
const SPEED_CREDIT: f64 = 0.2;
const FAVORITE_CREDIT: f64 = 0.5;
/// Credit of an abandoned or discarded video.
const PENALTY: f64 = -0.25;
/// The 0.2 a source starts from, outweighed as evidence adds up.
const PRIOR_CREDIT: f64 = 0.2;
const PRIOR_WEIGHT: f64 = 1.0;
const FOLLOWED_PER_MILLE: u32 = 350;

/// How much the owner likes a channel or playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceAffinity {
    /// 0..=1000, thousandths, so views stay `Eq`.
    pub score_per_mille: u32,
    /// 0..=100, of evaluated videos really watched.
    pub watched_share_percent: u32,
    pub never_watched: bool,
}

impl SourceAffinity {
    pub fn of(evidence: &[AffinityEvidence], now: DateTime<Utc>) -> Self {
        let videos = Self::evaluated(evidence, now);
        let discards = evidence.iter().filter_map(|evidence| match evidence {
            AffinityEvidence::Discard { discarded_at } => Some(*discarded_at),
            AffinityEvidence::Video { .. } => None,
        });
        let (credited, total) = videos
            .iter()
            .map(|video| (Self::weight(video.published_at, now), Self::credit(video)))
            .chain(
                discards
                    .filter(|discarded_at| now - *discarded_at <= EVALUATED_AGE)
                    .map(|discarded_at| (Self::weight(discarded_at, now), PENALTY)),
            )
            .fold((0.0_f64, 0.0_f64), |(credited, total), (weight, credit)| {
                (credited + weight * credit, total + weight)
            });
        let score = ((credited + PRIOR_CREDIT) / (total + PRIOR_WEIGHT)).clamp(0.0, 1.0);
        let watched = videos
            .iter()
            .filter(|video| matches!(video.outcome, VideoOutcome::ReallyWatched { .. }))
            .count();
        let share = if videos.is_empty() {
            0.0
        } else {
            watched as f64 / videos.len() as f64
        };

        Self {
            score_per_mille: (score * 1000.0).round() as u32,
            watched_share_percent: (share * 100.0).round() as u32,
            never_watched: watched == 0,
        }
    }

    /// The video evidence `of` evaluates.
    pub fn evaluated_evidence(
        evidence: &[AffinityEvidence],
        now: DateTime<Utc>,
    ) -> Vec<AffinityEvidence> {
        Self::evaluated(evidence, now)
            .into_iter()
            .map(|video| AffinityEvidence::Video {
                published_at: video.published_at,
                outcome: video.outcome,
                favorite: video.favorite,
            })
            .collect()
    }

    /// No evidence: 0.2, never watched.
    pub fn unknown() -> Self {
        Self {
            score_per_mille: 200,
            watched_share_percent: 0,
            never_watched: true,
        }
    }

    #[cfg(test)]
    pub fn score(&self) -> f64 {
        f64::from(self.score_per_mille) / 1000.0
    }

    /// Score of at least 0.35.
    pub fn is_followed(&self) -> bool {
        self.score_per_mille >= FOLLOWED_PER_MILLE
    }

    /// Below followed and not never watched.
    pub fn is_wildcard_source(&self) -> bool {
        !self.is_followed() && !self.never_watched
    }

    /// The most recently published videos that say something: recent enough,
    /// and either watched or out long enough to have been.
    pub(super) fn evaluated(
        evidence: &[AffinityEvidence],
        now: DateTime<Utc>,
    ) -> Vec<EvaluatedVideo> {
        let mut videos: Vec<EvaluatedVideo> = evidence
            .iter()
            .filter_map(|evidence| match *evidence {
                AffinityEvidence::Video {
                    published_at,
                    outcome,
                    favorite,
                } => Some(EvaluatedVideo {
                    published_at,
                    outcome,
                    favorite,
                }),
                AffinityEvidence::Discard { .. } => None,
            })
            .filter(|video| now - video.published_at <= EVALUATED_AGE)
            .filter(|video| {
                matches!(video.outcome, VideoOutcome::ReallyWatched { .. })
                    || now - video.published_at >= GRACE
            })
            .collect();
        videos.sort_by_key(|video| std::cmp::Reverse(video.published_at));
        videos.truncate(EVALUATED_MAX);
        videos
    }

    pub(super) fn weight(at: DateTime<Utc>, now: DateTime<Utc>) -> f64 {
        let age_days = (now - at).num_seconds().max(0) as f64 / SECONDS_PER_DAY;
        0.5_f64.powf(age_days / WEIGHT_HALF_LIFE_DAYS)
    }

    fn credit(video: &EvaluatedVideo) -> f64 {
        let outcome = match video.outcome {
            VideoOutcome::ReallyWatched { at } => {
                WATCHED_CREDIT + SPEED_CREDIT * Self::speed(at - video.published_at)
            }
            VideoOutcome::Abandoned => PENALTY,
            VideoOutcome::NotWatched => 0.0,
        };
        let favorite = if video.favorite { FAVORITE_CREDIT } else { 0.0 };
        outcome + favorite
    }

    /// 1 when watched within a day of publication, falling to 0 at 7 days.
    fn speed(after: Duration) -> f64 {
        let slack = (SLOW_WATCH - after).num_seconds() as f64;
        (slack / (SLOW_WATCH - FAST_WATCH).num_seconds() as f64).clamp(0.0, 1.0)
    }
}

pub(super) struct EvaluatedVideo {
    pub(super) published_at: DateTime<Utc>,
    pub(super) outcome: VideoOutcome,
    favorite: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn it_should_score_a_source_with_nothing_to_evaluate_at_0_2() {
        assert_eq!(SourceAffinity::of(&[], now()), SourceAffinity::unknown());
        assert_eq!(SourceAffinity::unknown().score(), 0.2);
    }

    #[test]
    fn it_should_score_a_kept_up_source_above_0_6() {
        let evidence: Vec<_> = (1..=10)
            .map(|day| {
                if day <= 8 {
                    watched(day + 2, 10)
                } else {
                    unwatched(day + 2)
                }
            })
            .collect();

        let affinity = SourceAffinity::of(&evidence, now());

        assert!(affinity.score() > 0.6, "{affinity:?}");
        assert!(affinity.is_followed());
    }

    #[test]
    fn it_should_score_a_rarely_watched_source_below_0_2() {
        let evidence: Vec<_> = (1..=10)
            .map(|day| {
                if day == 5 {
                    watched(day + 2, 10)
                } else {
                    unwatched(day + 2)
                }
            })
            .collect();

        let affinity = SourceAffinity::of(&evidence, now());

        assert!(affinity.score() < 0.2, "{affinity:?}");
        assert!(affinity.is_wildcard_source());
    }

    #[test]
    fn it_should_ignore_fresh_unwatched_videos() {
        let mut evidence: Vec<_> = (3..8).map(|day| watched(day, 10)).collect();
        let before = SourceAffinity::of(&evidence, now());

        evidence.extend([unwatched(0), unwatched(0), unwatched(1)]);

        assert_eq!(SourceAffinity::of(&evidence, now()), before);
    }

    #[test]
    fn it_should_fall_once_new_videos_go_unwatched() {
        let affinity = SourceAffinity::of(&faded(), now());

        assert!(affinity.score() < 0.35, "{affinity:?}");
        assert!(!affinity.is_followed());
    }

    #[test]
    fn it_should_recover_once_watching_resumes() {
        let mut evidence = faded();
        evidence.extend((0..5).map(|_| watched(1, 10)));

        let affinity = SourceAffinity::of(&evidence, now());

        assert!(affinity.score() > 0.35, "{affinity:?}");
    }

    #[test]
    fn it_should_leave_videos_older_than_90_days_out() {
        assert_eq!(
            SourceAffinity::of(&[watched(100, 10)], now()),
            SourceAffinity::unknown()
        );
    }

    #[test]
    fn it_should_evaluate_only_the_20_most_recent_videos() {
        let recent: Vec<_> = (3..23).map(|day| watched(day, 10)).collect();
        let mut evidence = vec![unwatched(30), unwatched(40)];
        evidence.extend(recent.clone());

        assert_eq!(
            SourceAffinity::of(&evidence, now()),
            SourceAffinity::of(&recent, now())
        );
    }

    #[test]
    fn it_should_credit_a_fast_watch_fully() {
        assert_eq!(
            SourceAffinity::of(&[watched(30, 10)], now()).score_per_mille,
            per_mille(0.5, 1.0)
        );
    }

    #[test]
    fn it_should_credit_a_late_watch_0_8() {
        assert_eq!(
            SourceAffinity::of(&[watched(30, 8 * 24)], now()).score_per_mille,
            per_mille(0.5, 0.8)
        );
    }

    #[test]
    fn it_should_credit_a_watch_after_4_days_0_9() {
        assert_eq!(
            SourceAffinity::of(&[watched(30, 4 * 24)], now()).score_per_mille,
            per_mille(0.5, 0.9)
        );
    }

    #[test]
    fn it_should_raise_affinity_for_a_favorite() {
        let favorite = AffinityEvidence::Video {
            published_at: now() - Duration::days(30),
            outcome: VideoOutcome::ReallyWatched {
                at: now() - Duration::days(30) + Duration::hours(10),
            },
            favorite: true,
        };

        assert!(
            SourceAffinity::of(&[favorite], now()).score()
                > SourceAffinity::of(&[watched(30, 10)], now()).score()
        );
    }

    #[test]
    fn it_should_lower_affinity_for_a_discard() {
        let discard = AffinityEvidence::Discard {
            discarded_at: now() - Duration::days(1),
        };

        assert!(
            SourceAffinity::of(&[watched(5, 10), discard], now()).score()
                < SourceAffinity::of(&[watched(5, 10)], now()).score()
        );
    }

    #[test]
    fn it_should_lower_affinity_for_an_abandoned_video() {
        let abandoned = AffinityEvidence::Video {
            published_at: now() - Duration::days(6),
            outcome: VideoOutcome::Abandoned,
            favorite: false,
        };

        assert!(
            SourceAffinity::of(&[watched(5, 10), abandoned], now()).score()
                < SourceAffinity::of(&[watched(5, 10), unwatched(6)], now()).score()
        );
    }

    #[test]
    fn it_should_round_the_watched_share() {
        let affinity = SourceAffinity::of(&[watched(5, 10), watched(6, 10), unwatched(7)], now());

        assert_eq!(affinity.watched_share_percent, 67);
    }

    #[test]
    fn it_should_count_a_source_without_real_watches_as_never_watched() {
        let affinity = SourceAffinity::of(&[unwatched(5), unwatched(6)], now());

        assert!(affinity.never_watched);
        assert!(!affinity.is_wildcard_source());
    }

    fn now() -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap()
    }

    /// Published `days_ago`, watched `after_hours` later.
    fn watched(days_ago: i64, after_hours: i64) -> AffinityEvidence {
        let published_at = now() - Duration::days(days_ago);
        AffinityEvidence::Video {
            published_at,
            outcome: VideoOutcome::ReallyWatched {
                at: published_at + Duration::hours(after_hours),
            },
            favorite: false,
        }
    }

    fn unwatched(days_ago: i64) -> AffinityEvidence {
        AffinityEvidence::Video {
            published_at: now() - Duration::days(days_ago),
            outcome: VideoOutcome::NotWatched,
            favorite: false,
        }
    }

    /// 10 videos watched 6 to 10 weeks ago, then 10 of the past 3 weeks
    /// left unwatched.
    fn faded() -> Vec<AffinityEvidence> {
        let kept_up = (0..10).map(|i| watched(42 + 3 * i, 10));
        let ignored = (0..10).map(|i| unwatched(3 + 2 * i));
        kept_up.chain(ignored).collect()
    }

    /// The score of a single video of `weight` and `credit`.
    fn per_mille(weight: f64, credit: f64) -> u32 {
        ((weight * credit + 0.2) / (weight + 1.0) * 1000.0).round() as u32
    }
}
