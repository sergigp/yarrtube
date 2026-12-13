use crate::domain::shared::errors::ValidationError;

/// Seconds of a video actually played during one play, seeks excluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayedSeconds(i64);

impl PlayedSeconds {
    pub fn new(seconds: i64) -> Result<Self, ValidationError> {
        if seconds < 0 {
            return Err(ValidationError(format!(
                "Played seconds must not be negative (got {seconds})"
            )));
        }
        Ok(Self(seconds))
    }

    pub fn none() -> Self {
        Self(0)
    }

    pub fn seconds(&self) -> i64 {
        self.0
    }
}
