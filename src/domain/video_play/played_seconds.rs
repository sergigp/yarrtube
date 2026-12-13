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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_accept_zero_and_positive_seconds() {
        assert_eq!(
            [0, 600].map(PlayedSeconds::new),
            [Ok(PlayedSeconds(0)), Ok(PlayedSeconds(600))]
        );
    }

    #[test]
    fn it_should_fail_if_negative() {
        assert_eq!(
            PlayedSeconds::new(-1),
            Err(ValidationError(
                "Played seconds must not be negative (got -1)".to_string()
            ))
        );
    }
}
