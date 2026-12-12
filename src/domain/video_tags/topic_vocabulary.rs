use super::{Topic, VideoTags};
use std::collections::HashMap;

/// How many topics in use a tagging call offers.
pub const OFFERED_TOPICS: usize = 150;

/// The topics already in use, most used first, ties by name: the first
/// `offered` of them are offered to the model, every one of them is reused.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TopicVocabulary {
    topics: Vec<Topic>,
    offered: usize,
}

impl TopicVocabulary {
    pub fn most_used(tags: &[VideoTags], limit: usize) -> Self {
        let uses = tags.iter().flat_map(|tags| &tags.topics).fold(
            HashMap::<&Topic, usize>::new(),
            |mut uses, topic| {
                *uses.entry(topic).or_default() += 1;
                uses
            },
        );
        let mut ranked: Vec<(&Topic, usize)> = uses.into_iter().collect();
        ranked.sort_by(|(first, first_uses), (second, second_uses)| {
            second_uses.cmp(first_uses).then_with(|| first.cmp(second))
        });
        Self {
            topics: ranked.into_iter().map(|(topic, _)| topic.clone()).collect(),
            offered: limit,
        }
    }

    /// The most used topics, at most `limit` of them.
    pub fn topics(&self) -> &[Topic] {
        &self.topics[..self.topics.len().min(self.offered)]
    }

    /// The topic in use with the same reuse key, else `topic`.
    pub fn reuse(&self, topic: Topic) -> Topic {
        let key = topic.reuse_key();
        self.topics
            .iter()
            .find(|used| used.reuse_key() == key)
            .cloned()
            .unwrap_or(topic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::video::VideoId;
    use crate::domain::video_tags::TaggingAnswer;
    use chrono::DateTime;

    #[test]
    fn it_should_list_the_most_used_topics_first() {
        let vocabulary = vocabulary(&[
            &["chess"],
            &["sourdough", "cooking"],
            &["sourdough", "cooking"],
            &["sourdough"],
        ]);

        assert_eq!(
            vocabulary.topics(),
            [topic("sourdough"), topic("cooking"), topic("chess")]
        );
    }

    #[test]
    fn it_should_order_equal_uses_by_name() {
        let vocabulary = vocabulary(&[&["sourdough", "chess"]]);

        assert_eq!(vocabulary.topics(), [topic("chess"), topic("sourdough")]);
    }

    #[test]
    fn it_should_reuse_a_topic_in_use() {
        let vocabulary = vocabulary(&[&["chess-tournament"]]);

        assert_eq!(
            vocabulary.reuse(topic("Chess tournaments")),
            topic("chess-tournament")
        );
    }

    #[test]
    fn it_should_keep_a_new_topic() {
        let vocabulary = vocabulary(&[&["chess"]]);

        assert_eq!(vocabulary.reuse(topic("sourdough")), topic("sourdough"));
    }

    fn topic(raw: &str) -> Topic {
        Topic::new(raw).unwrap()
    }

    fn vocabulary(videos: &[&[&str]]) -> TopicVocabulary {
        let tags: Vec<VideoTags> = videos
            .iter()
            .map(|topics| {
                VideoTags::answered(
                    VideoId::new_generated(),
                    TaggingAnswer {
                        mood: None,
                        topics: topics.iter().map(|raw| topic(raw)).collect(),
                    },
                    "model",
                    DateTime::from_timestamp(0, 0).unwrap(),
                )
            })
            .collect();
        TopicVocabulary::most_used(&tags, OFFERED_TOPICS)
    }
}
