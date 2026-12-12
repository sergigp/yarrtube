use crate::domain::home_visit::HomeSpot;
use crate::domain::shared::ValidationError;

/// Where a play started from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayOrigin {
    Home(HomeSpot),
    Channel,
    Playlist,
    Category,
    Search,
    Favorites,
    Queue,
}

impl PlayOrigin {
    /// `home` is only read for the `home` origin, which requires it.
    pub fn new(kind: &str, home: Option<HomeSpot>) -> Result<Self, ValidationError> {
        match kind {
            "home" => home.map(Self::Home).ok_or_else(|| {
                ValidationError("visit_id is required for a play from the home".to_string())
            }),
            "channel" => Ok(Self::Channel),
            "playlist" => Ok(Self::Playlist),
            "category" => Ok(Self::Category),
            "search" => Ok(Self::Search),
            "favorites" => Ok(Self::Favorites),
            "queue" => Ok(Self::Queue),
            other => Err(ValidationError(format!(
                "Origin must be one of home, channel, playlist, category, search, favorites or queue (got \"{other}\")"
            ))),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Home(_) => "home",
            Self::Channel => "channel",
            Self::Playlist => "playlist",
            Self::Category => "category",
            Self::Search => "search",
            Self::Favorites => "favorites",
            Self::Queue => "queue",
        }
    }

    pub fn home_spot(&self) -> Option<&HomeSpot> {
        match self {
            Self::Home(spot) => Some(spot),
            Self::Channel
            | Self::Playlist
            | Self::Category
            | Self::Search
            | Self::Favorites
            | Self::Queue => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::home_visit::{HomeRow, HomeVisitId, RowPosition};

    #[test]
    fn it_should_accept_every_page_origin() {
        assert_eq!(
            [
                "channel",
                "playlist",
                "category",
                "search",
                "favorites",
                "queue"
            ]
            .map(|kind| PlayOrigin::new(kind, None)),
            [
                Ok(PlayOrigin::Channel),
                Ok(PlayOrigin::Playlist),
                Ok(PlayOrigin::Category),
                Ok(PlayOrigin::Search),
                Ok(PlayOrigin::Favorites),
                Ok(PlayOrigin::Queue),
            ]
        );
    }

    #[test]
    fn it_should_accept_a_home_origin_with_its_spot() {
        let spot = HomeSpot {
            visit_id: HomeVisitId::new(1).unwrap(),
            row: HomeRow::Latest,
            position: RowPosition::new(0).unwrap(),
        };

        assert_eq!(
            PlayOrigin::new("home", Some(spot.clone())),
            Ok(PlayOrigin::Home(spot))
        );
    }

    #[test]
    fn it_should_fail_if_a_home_origin_has_no_spot() {
        assert_eq!(
            PlayOrigin::new("home", None),
            Err(ValidationError(
                "visit_id is required for a play from the home".into()
            ))
        );
    }

    #[test]
    fn it_should_fail_if_the_origin_is_unknown() {
        assert_eq!(
            PlayOrigin::new("plex", None),
            Err(ValidationError(
                "Origin must be one of home, channel, playlist, category, search, favorites or queue (got \"plex\")".into()
            ))
        );
    }
}
