use crate::domain::shared::ValidationError;

const MAX_LENGTH: usize = 40;

/// What a video is about: lowercase, letters and digits joined by single
/// hyphens, 1 to 40 characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Topic(String);

impl Topic {
    pub fn new(raw: impl Into<String>) -> Result<Self, ValidationError> {
        let raw = raw.into();
        let normalized = raw
            .to_lowercase()
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        match (1..=MAX_LENGTH).contains(&normalized.chars().count()) {
            true => Ok(Self(normalized)),
            false => Err(ValidationError(format!(
                "Topic must have 1 to 40 characters once normalized (got \"{raw}\")"
            ))),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Without hyphens and a final "s": equal keys are the same topic.
    pub fn reuse_key(&self) -> String {
        let joined = self.0.replace('-', "");
        joined.strip_suffix('s').unwrap_or(&joined).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_lowercase_and_hyphenate_a_topic() {
        assert_eq!(normalized("World  Championship"), "world-championship");
    }

    #[test]
    fn it_should_trim_hyphens() {
        assert_eq!(normalized("  --Chess!  "), "chess");
    }

    #[test]
    fn it_should_keep_letters_of_any_script() {
        assert_eq!(normalized("Ajedrez Español"), "ajedrez-español");
    }

    #[test]
    fn it_should_fail_if_a_topic_has_no_letter_or_digit() {
        assert!(matches!(Topic::new(" !? "), Err(ValidationError(_))));
    }

    #[test]
    fn it_should_fail_if_a_topic_is_over_40_characters() {
        assert!(matches!(
            Topic::new("a".repeat(41)),
            Err(ValidationError(_))
        ));
    }

    #[test]
    fn it_should_accept_a_topic_of_40_characters() {
        assert_eq!(normalized(&"a".repeat(40)), "a".repeat(40));
    }

    #[test]
    fn it_should_keep_digits() {
        assert_eq!(normalized("Season 2024"), "season-2024");
    }

    #[test]
    fn it_should_reject_a_topic_with_no_letter_or_digit_with_its_reason() {
        assert_eq!(Topic::new(" !? "), Err(rejected(" !? ")));
    }

    #[test]
    fn it_should_reject_a_topic_over_40_characters_with_its_reason() {
        let raw = "a".repeat(41);

        assert_eq!(Topic::new(raw.clone()), Err(rejected(&raw)));
    }

    #[test]
    fn it_should_share_a_reuse_key_with_its_plural_and_joined_forms() {
        assert_eq!(
            ["chess-tournament", "chess tournaments", "chesstournament"]
                .map(|raw| Topic::new(raw).unwrap().reuse_key()),
            ["chesstournament"; 3].map(str::to_string)
        );
    }

    fn rejected(raw: &str) -> ValidationError {
        ValidationError(format!(
            "Topic must have 1 to 40 characters once normalized (got \"{raw}\")"
        ))
    }

    fn normalized(raw: &str) -> String {
        Topic::new(raw).unwrap().as_str().to_string()
    }
}
