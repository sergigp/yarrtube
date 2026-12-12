use crate::domain::shared::ValidationError;

const MAX_WEEKS: u32 = 25;

/// How many 7-day periods the metrics cover: 1 to 25 (signals are kept 180 days).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetricsWeeks(u32);

impl MetricsWeeks {
    pub fn new(value: &str) -> Result<Self, ValidationError> {
        let parsed: i64 = value.parse().map_err(|_| {
            ValidationError(format!(
                "Weeks must be between 1 and {MAX_WEEKS} (got \"{value}\")"
            ))
        })?;
        u32::try_from(parsed)
            .ok()
            .filter(|weeks| (1..=MAX_WEEKS).contains(weeks))
            .map(Self)
            .ok_or_else(|| {
                ValidationError(format!(
                    "Weeks must be between 1 and {MAX_WEEKS} (got {parsed})"
                ))
            })
    }

    pub fn value(&self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_accept_1_to_25_weeks() {
        assert_eq!(
            ["1", "25"].map(MetricsWeeks::new),
            [Ok(MetricsWeeks(1)), Ok(MetricsWeeks(25))]
        );
    }

    #[test]
    fn it_should_fail_if_weeks_out_of_range() {
        assert_eq!(
            ["0", "26"].map(MetricsWeeks::new),
            [
                Err(ValidationError(
                    "Weeks must be between 1 and 25 (got 0)".into()
                )),
                Err(ValidationError(
                    "Weeks must be between 1 and 25 (got 26)".into()
                )),
            ]
        );
    }

    #[test]
    fn it_should_fail_if_weeks_not_a_number() {
        assert_eq!(
            MetricsWeeks::new("many"),
            Err(ValidationError(
                "Weeks must be between 1 and 25 (got \"many\")".into()
            ))
        );
    }
}
