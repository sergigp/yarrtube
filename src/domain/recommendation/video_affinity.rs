use super::source_affinity::SourceAffinity;
use super::topic_affinity::TopicAffinity;

/// A lift from which a video is there because of its topic.
const TOPIC_DRIVEN_PER_MILLE: i32 = 200;

/// How much the owner likes one video: its source's affinity, moved by its
/// most telling topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoAffinity {
    /// 0..=1000.
    pub score_per_mille: u32,
    /// How far the topic moved the source's affinity.
    pub topic_lift_per_mille: i32,
}

impl VideoAffinity {
    /// Of `topics`, the counting one whose share differs most from
    /// `tagged_share`, the higher share on a tie.
    pub fn of(
        source: SourceAffinity,
        tagged_share: TopicAffinity,
        topics: &[TopicAffinity],
    ) -> Self {
        let base = i64::from(tagged_share.share_per_mille);
        let lift = topics
            .iter()
            .filter(|topic| topic.counts())
            .map(|topic| i64::from(topic.share_per_mille) - base)
            .max_by_key(|lift| (lift.abs(), *lift))
            .unwrap_or(0);
        let score = (i64::from(source.score_per_mille) + lift).clamp(0, 1000);
        Self {
            score_per_mille: score as u32,
            topic_lift_per_mille: lift as i32,
        }
    }

    pub fn of_source(source: SourceAffinity) -> Self {
        Self {
            score_per_mille: source.score_per_mille,
            topic_lift_per_mille: 0,
        }
    }

    pub fn score(&self) -> f64 {
        f64::from(self.score_per_mille) / 1000.0
    }

    pub fn is_topic_driven(&self) -> bool {
        self.topic_lift_per_mille >= TOPIC_DRIVEN_PER_MILLE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_keep_the_source_affinity_for_a_generic_topic() {
        assert_eq!(affinity(350, 400, &[400]), 350);
    }

    #[test]
    fn it_should_raise_affinity_by_a_topic_watched_more() {
        assert_eq!(affinity(350, 400, &[900]), 850);
    }

    #[test]
    fn it_should_lower_affinity_by_the_most_telling_topic() {
        assert_eq!(affinity(350, 400, &[400, 100]), 50);
    }

    #[test]
    fn it_should_keep_the_source_affinity_without_a_counting_topic() {
        assert_eq!(
            VideoAffinity::of(source(350), share(400, 20), &[share(900, 4)]),
            VideoAffinity::of_source(source(350))
        );
    }

    #[test]
    fn it_should_clamp_affinity_to_0_and_1() {
        assert_eq!(
            [affinity(900, 100, &[900]), affinity(100, 900, &[0])],
            [1000, 0]
        );
    }

    #[test]
    fn it_should_score_affinity_as_a_fraction_of_1() {
        assert_eq!(
            [
                VideoAffinity::of_source(source(350)).score(),
                VideoAffinity::of_source(source(1000)).score()
            ],
            [0.35, 1.0]
        );
    }

    fn affinity(source_score: u32, tagged: u32, topics: &[u32]) -> u32 {
        let topics: Vec<TopicAffinity> = topics.iter().map(|topic| share(*topic, 8)).collect();
        VideoAffinity::of(source(source_score), share(tagged, 20), &topics).score_per_mille
    }

    fn source(score_per_mille: u32) -> SourceAffinity {
        SourceAffinity {
            score_per_mille,
            ..SourceAffinity::unknown()
        }
    }

    fn share(share_per_mille: u32, evaluated: usize) -> TopicAffinity {
        TopicAffinity {
            share_per_mille,
            evaluated,
        }
    }
}
