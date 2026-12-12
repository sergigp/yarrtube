use super::{ContextLength, TaggingModel};

const DEFAULT_CONTEXT_LENGTH: i64 = 8192;

/// How videos are tagged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggingSettings {
    pub enabled: bool,
    pub model: TaggingModel,
    pub context_length: ContextLength,
}

impl Default for TaggingSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            model: TaggingModel::default(),
            context_length: ContextLength::new(DEFAULT_CONTEXT_LENGTH)
                .expect("8192 is a valid context length"),
        }
    }
}
