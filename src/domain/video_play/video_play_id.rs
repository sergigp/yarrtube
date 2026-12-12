use crate::domain::shared::ValidationError;

/// Identifies a play, numbered from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoPlayId(i64);

impl VideoPlayId {
    pub fn new(value: i64) -> Result<Self, ValidationError> {
        if value < 1 {
            return Err(ValidationError(format!(
                "Play id must be positive (got {value})"
            )));
        }
        Ok(Self(value))
    }

    pub fn value(&self) -> i64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_accept_a_positive_id() {
        assert_eq!(VideoPlayId::new(1), Ok(VideoPlayId(1)));
    }

    #[test]
    fn it_should_fail_if_not_positive() {
        assert_eq!(
            VideoPlayId::new(0),
            Err(ValidationError("Play id must be positive (got 0)".into()))
        );
    }
}
