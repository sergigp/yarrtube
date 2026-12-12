use crate::domain::home_visit::{HomeImpression, HomeVisitId};
use chrono::{DateTime, Duration, Utc};
use std::collections::HashSet;

/// How long an impression counts.
const REMEMBERED: Duration = Duration::days(30);
const FATIGUED_OUT_VISITS: u32 = 8;

/// How many home visits showed a video that was not played since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFatigue {
    ignored_visits: u32,
}

impl VideoFatigue {
    /// `impressions` of one YouTube video.
    pub fn of(
        impressions: &[HomeImpression],
        last_played_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Self {
        let visits: HashSet<HomeVisitId> = impressions
            .iter()
            .filter(|impression| impression.seen_at >= now - REMEMBERED)
            .filter(|impression| {
                last_played_at.is_none_or(|played_at| impression.seen_at > played_at)
            })
            .map(|impression| impression.spot.visit_id)
            .collect();
        Self {
            ignored_visits: visits.len() as u32,
        }
    }

    pub fn none() -> Self {
        Self { ignored_visits: 0 }
    }

    pub fn is_fatigued_out(&self) -> bool {
        self.ignored_visits >= FATIGUED_OUT_VISITS
    }

    /// 1 − ignored / 8, floored at 0.
    pub fn factor(&self) -> f64 {
        (1.0 - f64::from(self.ignored_visits) / f64::from(FATIGUED_OUT_VISITS)).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::home_visit::{HomeRow, HomeSpot, RowPosition};
    use crate::domain::video::{VideoId, YoutubeVideoId};

    #[test]
    fn it_should_count_ignored_visits_after_the_last_play() {
        let impressions = [seen(1, 5), seen(2, 3), seen(3, 1)];

        let fatigue = VideoFatigue::of(&impressions, Some(days_ago(4)), now());

        assert_eq!(fatigue, VideoFatigue { ignored_visits: 2 });
    }

    #[test]
    fn it_should_not_count_a_visit_seen_as_the_video_was_played() {
        let impressions = [seen(1, 2)];

        let fatigue = VideoFatigue::of(&impressions, Some(days_ago(2)), now());

        assert_eq!(fatigue, VideoFatigue::none());
    }

    #[test]
    fn it_should_count_each_visit_once() {
        let impressions = [seen(1, 2), seen(1, 2), seen(2, 1)];

        let fatigue = VideoFatigue::of(&impressions, None, now());

        assert_eq!(fatigue, VideoFatigue { ignored_visits: 2 });
    }

    #[test]
    fn it_should_forget_impressions_older_than_30_days() {
        let impressions = [seen(1, 31), seen(2, 40)];

        let fatigue = VideoFatigue::of(&impressions, None, now());

        assert_eq!(fatigue, VideoFatigue::none());
    }

    #[test]
    fn it_should_fatigue_out_at_8_ignored_visits() {
        let impressions: Vec<_> = (1..=8).map(|visit| seen(visit, 1)).collect();

        assert_eq!(
            [7, 8].map(|count| {
                VideoFatigue::of(&impressions[..count], None, now()).is_fatigued_out()
            }),
            [false, true]
        );
    }

    #[test]
    fn it_should_lower_the_factor_per_ignored_visit() {
        assert_eq!(
            [0, 4, 8, 10].map(|ignored_visits| VideoFatigue { ignored_visits }.factor()),
            [1.0, 0.5, 0.0, 0.0]
        );
    }

    fn now() -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap()
    }

    fn days_ago(days: i64) -> DateTime<Utc> {
        now() - Duration::days(days)
    }

    fn seen(visit: i64, days: i64) -> HomeImpression {
        HomeImpression {
            spot: HomeSpot {
                visit_id: HomeVisitId::new(visit).unwrap(),
                row: HomeRow::Latest,
                position: RowPosition::new(0).unwrap(),
            },
            youtube_id: YoutubeVideoId::new("vid1").unwrap(),
            video_id: VideoId::new("video").unwrap(),
            seen_at: days_ago(days),
        }
    }
}
