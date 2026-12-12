use crate::domain::shared::ValidationError;

/// How a video became watched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchedVia {
    Playback,
    Manual,
    Bulk,
    Plex,
}

impl WatchedVia {
    pub fn new(value: &str) -> Result<Self, ValidationError> {
        match value {
            "playback" => Ok(Self::Playback),
            "manual" => Ok(Self::Manual),
            "bulk" => Ok(Self::Bulk),
            "plex" => Ok(Self::Plex),
            other => Err(ValidationError(format!(
                "Watched via must be one of playback, manual, bulk or plex (got \"{other}\")"
            ))),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Playback => "playback",
            Self::Manual => "manual",
            Self::Bulk => "bulk",
            Self::Plex => "plex",
        }
    }
}
