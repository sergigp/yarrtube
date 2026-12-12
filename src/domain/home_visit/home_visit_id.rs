use crate::domain::shared::ValidationError;

/// Identifies a home visit, numbered from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HomeVisitId(i64);

impl HomeVisitId {
    pub fn new(value: i64) -> Result<Self, ValidationError> {
        if value < 1 {
            return Err(ValidationError(format!(
                "Visit id must be positive (got {value})"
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
        assert_eq!(HomeVisitId::new(1), Ok(HomeVisitId(1)));
    }

    #[test]
    fn it_should_fail_if_not_positive() {
        assert_eq!(
            HomeVisitId::new(0),
            Err(ValidationError("Visit id must be positive (got 0)".into()))
        );
    }
}
