use crate::domain::category::CategoryId;
use crate::domain::shared::ValidationError;

/// A row of the home page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeRow {
    NewForYou,
    Wildcard,
    ContinueWatching,
    Category(CategoryId),
    QuickWatches,
    Latest,
    Listen,
    Focus,
}

impl HomeRow {
    /// `category_id` is only read for the `category` row, which requires it.
    pub fn new(row: &str, category_id: Option<CategoryId>) -> Result<Self, ValidationError> {
        match row {
            "new_for_you" => Ok(Self::NewForYou),
            "wildcard" => Ok(Self::Wildcard),
            "continue_watching" => Ok(Self::ContinueWatching),
            "category" => category_id.map(Self::Category).ok_or_else(|| {
                ValidationError("category_id is required for the category row".to_string())
            }),
            "quick_watches" => Ok(Self::QuickWatches),
            "latest" => Ok(Self::Latest),
            "listen" => Ok(Self::Listen),
            "focus" => Ok(Self::Focus),
            other => Err(ValidationError(format!(
                "Row must be one of new_for_you, wildcard, listen, focus, continue_watching, category, quick_watches or latest (got \"{other}\")"
            ))),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NewForYou => "new_for_you",
            Self::Wildcard => "wildcard",
            Self::ContinueWatching => "continue_watching",
            Self::Category(_) => "category",
            Self::QuickWatches => "quick_watches",
            Self::Latest => "latest",
            Self::Listen => "listen",
            Self::Focus => "focus",
        }
    }

    pub fn category_id(&self) -> Option<&CategoryId> {
        match self {
            Self::Category(id) => Some(id),
            Self::NewForYou
            | Self::Wildcard
            | Self::ContinueWatching
            | Self::QuickWatches
            | Self::Latest
            | Self::Listen
            | Self::Focus => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_accept_every_row_without_a_category() {
        assert_eq!(
            [
                "new_for_you",
                "wildcard",
                "continue_watching",
                "quick_watches",
                "latest",
                "listen",
                "focus"
            ]
            .map(|row| HomeRow::new(row, None)),
            [
                Ok(HomeRow::NewForYou),
                Ok(HomeRow::Wildcard),
                Ok(HomeRow::ContinueWatching),
                Ok(HomeRow::QuickWatches),
                Ok(HomeRow::Latest),
                Ok(HomeRow::Listen),
                Ok(HomeRow::Focus),
            ]
        );
    }

    #[test]
    fn it_should_accept_a_category_row_with_its_category() {
        let id = CategoryId::new("chess").unwrap();

        assert_eq!(
            HomeRow::new("category", Some(id.clone())),
            Ok(HomeRow::Category(id))
        );
    }

    #[test]
    fn it_should_fail_if_the_category_row_has_no_category() {
        assert_eq!(
            HomeRow::new("category", None),
            Err(ValidationError(
                "category_id is required for the category row".into()
            ))
        );
    }

    #[test]
    fn it_should_fail_if_the_row_is_unknown() {
        assert_eq!(
            HomeRow::new("sidebar", None),
            Err(ValidationError(
                "Row must be one of new_for_you, wildcard, listen, focus, continue_watching, category, quick_watches or latest (got \"sidebar\")".into()
            ))
        );
    }
}
