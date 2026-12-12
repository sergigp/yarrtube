use super::{
    AiProvider, CategorizationModel, CategorizationPrompt, ContextLength, PlaylistOrder,
    PlaylistWatched, SummaryModel, SummaryPrompt, TaggingModel, Temperature, Theme,
};
use crate::domain::llm_server::{Effort, OllamaUrl};

/// Preferences to change; `None` keeps the stored value.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PreferencesChange {
    pub categories_enabled: Option<bool>,
    pub home_show_continue_watching: Option<bool>,
    pub home_show_categories: Option<bool>,
    pub home_show_quick_watches: Option<bool>,
    pub home_show_latest: Option<bool>,
    pub home_show_new_for_you: Option<bool>,
    pub theme: Option<Theme>,
    pub ai_enabled: Option<bool>,
    pub ai_provider: Option<AiProvider>,
    /// `Some(None)` unsets the URL.
    pub ollama_url: Option<Option<OllamaUrl>>,
    pub summaries_enabled: Option<bool>,
    pub summaries_model: Option<SummaryModel>,
    pub summaries_context_length: Option<ContextLength>,
    pub summaries_temperature: Option<Temperature>,
    pub summaries_thinking: Option<bool>,
    /// `Some(None)` goes back to the shipped prompt.
    pub summaries_prompt: Option<Option<SummaryPrompt>>,
    pub categorization_enabled: Option<bool>,
    pub categorization_model: Option<CategorizationModel>,
    /// `Some(None)` goes back to Auto.
    pub categorization_context_length: Option<Option<ContextLength>>,
    pub categorization_temperature: Option<Temperature>,
    pub categorization_thinking: Option<bool>,
    /// `Some(None)` goes back to the shipped prompt.
    pub categorization_prompt: Option<Option<CategorizationPrompt>>,
    pub anthropic_summaries_model: Option<SummaryModel>,
    pub anthropic_summaries_effort: Option<Effort>,
    pub anthropic_categorization_model: Option<CategorizationModel>,
    pub anthropic_categorization_effort: Option<Effort>,
    pub home_show_moods: Option<bool>,
    pub tagging_enabled: Option<bool>,
    pub tagging_model: Option<TaggingModel>,
    pub tagging_context_length: Option<ContextLength>,
    pub anthropic_tagging_model: Option<TaggingModel>,
    pub anthropic_tagging_effort: Option<Effort>,
    pub plex_playlist_watched: Option<PlaylistWatched>,
    pub plex_playlist_order: Option<PlaylistOrder>,
}
