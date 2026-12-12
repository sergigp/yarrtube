use super::{Mood, TagAuthor, TaggingAnswer, Topic};
use crate::domain::video::VideoId;
use chrono::{DateTime, Utc};

/// A video's mood and topics, as tagged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoTags {
    pub video_id: VideoId,
    pub mood: Option<Mood>,
    pub topics: Vec<Topic>,
    pub decided_by: TagAuthor,
    pub model: String,
    pub tagged_at: DateTime<Utc>,
}

impl VideoTags {
    pub fn answered(
        video_id: VideoId,
        answer: TaggingAnswer,
        model: &str,
        now: DateTime<Utc>,
    ) -> Self {
        Self {
            video_id,
            mood: answer.mood,
            topics: answer.topics,
            decided_by: TagAuthor::Ai,
            model: model.to_string(),
            tagged_at: now,
        }
    }
}
