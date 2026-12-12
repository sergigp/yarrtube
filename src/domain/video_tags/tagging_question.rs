use super::{SourceMoods, TaggingAnswer, TaggingCall, TopicVocabulary};
use crate::domain::llm_server::{LlmChat, MIN_CHAT_TIMEOUT};
use crate::domain::video::{Video, VideoChapter};
use crate::domain::video_metadata::VideoMetadata;
use crate::domain::video_summary::SummaryText;

pub const DESCRIPTION_CHARS: usize = 1_500;
pub const YOUTUBE_TAGS: usize = 15;
const SYSTEM_PROMPT: &str = include_str!("../../../prompts/tagging/v1.md");

/// What the model is asked about a video — see the `video-tagging`
/// capability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggingQuestion {
    title: String,
    source_name: String,
    minutes: i64,
    chapters: Vec<VideoChapter>,
    description: String,
    genre: String,
    tags: Vec<String>,
    summary: Option<String>,
    source_moods: SourceMoods,
    vocabulary: TopicVocabulary,
}

impl TaggingQuestion {
    pub fn new(
        video: &Video,
        source_name: &str,
        metadata: Option<&VideoMetadata>,
        summary: Option<&SummaryText>,
        source_moods: SourceMoods,
        vocabulary: TopicVocabulary,
    ) -> Self {
        Self {
            title: video.title.clone(),
            source_name: source_name.to_string(),
            minutes: video.download.duration_seconds().unwrap_or(0) / 60,
            chapters: video.chapters.found.clone().unwrap_or_default(),
            description: metadata
                .map(|metadata| metadata.plot.chars().take(DESCRIPTION_CHARS).collect())
                .unwrap_or_default(),
            genre: metadata
                .and_then(|metadata| metadata.genre.clone())
                .unwrap_or_default(),
            tags: metadata
                .map(|metadata| metadata.tags.iter().take(YOUTUBE_TAGS).cloned().collect())
                .unwrap_or_default(),
            summary: summary.map(|summary| summary.as_str().to_string()),
            source_moods,
            vocabulary,
        }
    }

    /// Temperature 0, without thinking, bound to the answer's schema.
    pub fn chat(&self, call: &TaggingCall) -> LlmChat {
        LlmChat {
            model: call.model.clone(),
            system: SYSTEM_PROMPT.to_string(),
            user: self.user_message(),
            context_length: call.context_length.value(),
            temperature: 0.0,
            thinking: false,
            effort: call.effort,
            max_output_tokens: call.max_output_tokens,
            format: Some(Self::answer_schema()),
            timeout: MIN_CHAT_TIMEOUT,
        }
    }

    pub fn answer(&self, content: &str) -> Option<TaggingAnswer> {
        TaggingAnswer::parse(content, &self.vocabulary)
    }

    fn user_message(&self) -> String {
        let chapters = self
            .chapters
            .iter()
            .map(|chapter| chapter.title.as_str())
            .collect::<Vec<_>>();
        let topics = self
            .vocabulary
            .topics()
            .iter()
            .map(|topic| topic.as_str())
            .collect::<Vec<_>>();
        let summary = self
            .summary
            .as_ref()
            .map(|summary| format!("Summary: {summary}\n"))
            .unwrap_or_default();
        format!(
            "Title: {}\nChannel: {}\nDuration: {} minutes\nChapters: {}\nDescription: {}\n\
             Genre: {}\nYouTube tags: {}\n{summary}\n\
             This channel's tagged videos by mood: listen {}, focus {}, light {}\n\
             Topics already in use (reuse one when it fits): {}",
            self.title,
            self.source_name,
            self.minutes,
            Self::listed(&chapters),
            self.description,
            self.genre,
            Self::listed(&self.tags),
            self.source_moods.listen,
            self.source_moods.focus,
            self.source_moods.light,
            Self::listed(&topics),
        )
    }

    /// `items` separated by commas, or `(none)`.
    fn listed(items: &[impl AsRef<str>]) -> String {
        if items.is_empty() {
            return "(none)".to_string();
        }
        items
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn answer_schema() -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "mood": {"type": "string", "enum": ["listen", "focus", "light", "unsure"]},
                "topics": {"type": "array", "items": {"type": "string"}, "maxItems": 3},
            },
            "required": ["mood", "topics"],
        })
    }
}
