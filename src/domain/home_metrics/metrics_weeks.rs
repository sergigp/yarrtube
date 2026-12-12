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
