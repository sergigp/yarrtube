use crate::domain::shared::ValidationError;

/// A card's 0-based place in its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowPosition(u32);

impl RowPosition {
    pub fn new(value: i64) -> Result<Self, ValidationError> {
        if value < 0 {
            return Err(ValidationError(format!(
                "Position must not be negative (got {value})"
            )));
        }
        u32::try_from(value)
            .map(Self)
            .map_err(|_| ValidationError(format!("Position is too large (got {value})")))
    }

    pub fn value(&self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_accept_the_first_position() {
        assert_eq!(RowPosition::new(0), Ok(RowPosition(0)));
    }

    #[test]
    fn it_should_fail_if_negative() {
        assert_eq!(
            RowPosition::new(-1),
            Err(ValidationError(
                "Position must not be negative (got -1)".into()
            ))
        );
    }

    #[test]
    fn it_should_fail_if_too_large() {
        assert_eq!(
            RowPosition::new(4_294_967_296),
            Err(ValidationError(
                "Position is too large (got 4294967296)".into()
            ))
        );
    }
}
