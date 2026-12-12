use crate::domain::shared::ValidationError;

const MAX_LENGTH: usize = 200;

/// The name of the model that tags videos, as the LLM server knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggingModel(String);

impl TaggingModel {
    pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
        let value = value.into();
        match !value.trim().is_empty() && value.chars().count() <= MAX_LENGTH {
            true => Ok(Self(value)),
            false => Err(ValidationError(format!(
                "Tagging model must be named (got \"{value}\")"
            ))),
        }
    }

    pub fn anthropic_default() -> Self {
        Self("claude-haiku-5-5".to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for TaggingModel {
    fn default() -> Self {
        Self("qwen3:4b".to_string())
    }
}
