use super::{Mood, Topic, TopicVocabulary};
use serde::Deserialize;

const MAX_TOPICS: usize = 3;

/// A usable answer of the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggingAnswer {
    pub mood: Option<Mood>,
    pub topics: Vec<Topic>,
}

#[derive(Deserialize)]
struct RawAnswer {
    mood: String,
    topics: Vec<String>,
}

impl TaggingAnswer {
    /// The JSON object after the last `</think>`: a known mood or "unsure",
    /// topics normalized, reused, deduplicated, first 3; `None` when
    /// unusable.
    pub fn parse(content: &str, vocabulary: &TopicVocabulary) -> Option<Self> {
        let answer = content.rsplit("</think>").next()?;
        let json = answer.get(answer.find('{')?..=answer.rfind('}')?)?;
        let raw: RawAnswer = serde_json::from_str(json).ok()?;
        let mood = match raw.mood.as_str() {
            "unsure" => None,
            mood => Some(Mood::parse(mood).ok()?),
        };
        let topics = raw
            .topics
            .into_iter()
            .filter_map(|topic| Topic::new(topic).ok())
            .map(|topic| vocabulary.reuse(topic))
            .fold(Vec::new(), |mut topics, topic| {
                if !topics.contains(&topic) && topics.len() < MAX_TOPICS {
                    topics.push(topic);
                }
                topics
            });
        Some(Self { mood, topics })
    }
}
