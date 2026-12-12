use crate::domain::llm_server::Effort;
use crate::domain::preferences::{AnthropicSettings, ContextLength, TaggingSettings};

/// Room for one short JSON answer, reasoning included.
const MAX_OUTPUT_TOKENS: u32 = 2048;

/// How one tagging call is made, resolved from the provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggingCall {
    pub model: String,
    pub context_length: ContextLength,
    /// Anthropic only.
    pub effort: Effort,
    pub max_output_tokens: u32,
}

impl TaggingCall {
    pub fn ollama(settings: &TaggingSettings) -> Self {
        Self {
            model: settings.model.as_str().to_string(),
            context_length: settings.context_length,
            effort: Effort::default(),
            max_output_tokens: MAX_OUTPUT_TOKENS,
        }
    }

    pub fn anthropic(settings: &AnthropicSettings) -> Self {
        Self {
            model: settings.tagging_model.as_str().to_string(),
            context_length: TaggingSettings::default().context_length,
            effort: settings.tagging_effort,
            max_output_tokens: MAX_OUTPUT_TOKENS,
        }
    }
}
