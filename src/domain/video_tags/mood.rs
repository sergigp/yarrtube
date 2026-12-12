use crate::domain::shared::ValidationError;

/// What a video is good for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Listen,
    Focus,
    Light,
}

impl Mood {
    pub fn parse(value: &str) -> Result<Self, ValidationError> {
        match value {
            "listen" => Ok(Self::Listen),
            "focus" => Ok(Self::Focus),
            "light" => Ok(Self::Light),
            other => Err(ValidationError(format!(
                "Mood must be \"listen\", \"focus\" or \"light\" (got \"{other}\")"
            ))),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Listen => "listen",
            Self::Focus => "focus",
            Self::Light => "light",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_round_trip_every_mood() {
        let moods = [Mood::Listen, Mood::Focus, Mood::Light];

        assert_eq!(moods.map(|mood| Mood::parse(mood.as_str())), moods.map(Ok));
    }

    #[test]
    fn it_should_fail_to_parse_an_unknown_mood() {
        assert_eq!(
            Mood::parse("sleepy"),
            Err(ValidationError(
                "Mood must be \"listen\", \"focus\" or \"light\" (got \"sleepy\")".to_string()
            ))
        );
    }
}
