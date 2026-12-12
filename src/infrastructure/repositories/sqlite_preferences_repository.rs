use crate::domain::llm_server::{Effort, OllamaUrl};
use crate::domain::preferences::{
    AiProvider, AnthropicSettings, CategorizationModel, CategorizationPrompt,
    CategorizationSettings, ContextLength, PlaylistOrder, PlaylistWatched, PlexPlaylistSettings,
    Preferences, SummaryModel, SummaryPrompt, SummarySettings, TaggingModel, TaggingSettings,
    Temperature, Theme,
};
use crate::infrastructure::shared::sqlite_connection::Database;
use anyhow::Context;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub trait PreferencesRepository: Send + Sync {
    fn find(&self) -> anyhow::Result<Option<Preferences>>;
    /// Inserts or replaces the single row.
    fn save(&self, preferences: &Preferences) -> anyhow::Result<()>;
}

pub struct SqlitePreferencesRepository {
    db: Database,
}

impl SqlitePreferencesRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl PreferencesRepository for SqlitePreferencesRepository {
    fn find(&self) -> anyhow::Result<Option<Preferences>> {
        let conn = self.db.read()?;
        conn.query_row("SELECT data FROM preferences WHERE id = 1", [], |row| {
            row.get::<_, String>(0)
        })
        .optional()
        .inspect_err(|e| tracing::error!(error = %e, "failed to query preferences"))
        .context("failed to query preferences")?
        .map(|data| Self::data_to_preferences(&data))
        .transpose()
    }

    fn save(&self, preferences: &Preferences) -> anyhow::Result<()> {
        let data = serde_json::to_string(&StoredPreferences::from(preferences))
            .context("failed to serialize preferences")?;
        let conn = self.db.write()?;
        conn.execute(
            "INSERT INTO preferences (id, data) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET data = excluded.data",
            params![data],
        )
        .inspect_err(|e| tracing::error!(error = %e, "failed to save preferences"))
        .context("failed to save preferences")?;
        Ok(())
    }
}

impl SqlitePreferencesRepository {
    fn data_to_preferences(data: &str) -> anyhow::Result<Preferences> {
        serde_json::from_str::<StoredPreferences>(data)
            .inspect_err(|e| tracing::error!(error = %e, "failed to parse stored preferences"))
            .context("failed to parse stored preferences")
            .map(Preferences::from)
    }
}

/// The stored JSON document. Keys missing from it, e.g. a preference added
/// after it was saved, read as their default.
#[derive(Serialize, Deserialize)]
struct StoredPreferences {
    categories_enabled: Option<bool>,
    home_show_continue_watching: Option<bool>,
    home_show_categories: Option<bool>,
    home_show_quick_watches: Option<bool>,
    home_show_latest: Option<bool>,
    home_show_new_for_you: Option<bool>,
    theme: Option<String>,
    ai_enabled: Option<bool>,
    ollama_url: Option<String>,
    summaries_enabled: Option<bool>,
    summaries_model: Option<String>,
    summaries_context_length: Option<i64>,
    summaries_temperature: Option<f64>,
    summaries_thinking: Option<bool>,
    /// Only once the user saved one: missing reads as the shipped prompt.
    summaries_prompt: Option<String>,
    categorization_enabled: Option<bool>,
    categorization_model: Option<String>,
    categorization_context_length: Option<i64>,
    categorization_temperature: Option<f64>,
    categorization_thinking: Option<bool>,
    /// Only once the user saved one: missing reads as the shipped prompt.
    categorization_prompt: Option<String>,
    ai_provider: Option<String>,
    anthropic_summaries_model: Option<String>,
    anthropic_summaries_effort: Option<String>,
    anthropic_categorization_model: Option<String>,
    anthropic_categorization_effort: Option<String>,
    home_show_moods: Option<bool>,
    tagging_enabled: Option<bool>,
    tagging_model: Option<String>,
    tagging_context_length: Option<i64>,
    anthropic_tagging_model: Option<String>,
    anthropic_tagging_effort: Option<String>,
    plex_playlist_watched: Option<String>,
    plex_playlist_order: Option<String>,
}

impl From<&Preferences> for StoredPreferences {
    fn from(preferences: &Preferences) -> Self {
        Self {
            categories_enabled: Some(preferences.categories_enabled),
            home_show_continue_watching: Some(preferences.home_show_continue_watching),
            home_show_categories: Some(preferences.home_show_categories),
            home_show_quick_watches: Some(preferences.home_show_quick_watches),
            home_show_latest: Some(preferences.home_show_latest),
            home_show_new_for_you: Some(preferences.home_show_new_for_you),
            theme: Some(preferences.theme.as_str().to_string()),
            ai_enabled: Some(preferences.ai_enabled),
            ollama_url: preferences.ollama_url.as_ref().map(|url| url.to_string()),
            summaries_enabled: Some(preferences.summaries.enabled),
            summaries_model: Some(preferences.summaries.model.as_str().to_string()),
            summaries_context_length: Some(preferences.summaries.context_length.value().into()),
            summaries_temperature: Some(preferences.summaries.temperature.value()),
            summaries_thinking: Some(preferences.summaries.thinking),
            summaries_prompt: preferences
                .summaries
                .prompt
                .as_ref()
                .map(|prompt| prompt.as_str().to_string()),
            categorization_enabled: Some(preferences.categorization.enabled),
            categorization_model: Some(preferences.categorization.model.as_str().to_string()),
            categorization_context_length: preferences
                .categorization
                .context_length
                .map(|length| length.value().into()),
            categorization_temperature: Some(preferences.categorization.temperature.value()),
            categorization_thinking: Some(preferences.categorization.thinking),
            categorization_prompt: preferences
                .categorization
                .prompt
                .as_ref()
                .map(|prompt| prompt.as_str().to_string()),
            ai_provider: Some(preferences.ai_provider.as_str().to_string()),
            anthropic_summaries_model: Some(
                preferences.anthropic.summaries_model.as_str().to_string(),
            ),
            anthropic_summaries_effort: Some(
                preferences.anthropic.summaries_effort.as_str().to_string(),
            ),
            anthropic_categorization_model: Some(
                preferences
                    .anthropic
                    .categorization_model
                    .as_str()
                    .to_string(),
            ),
            anthropic_categorization_effort: Some(
                preferences
                    .anthropic
                    .categorization_effort
                    .as_str()
                    .to_string(),
            ),
            home_show_moods: Some(preferences.home_show_moods),
            tagging_enabled: Some(preferences.tagging.enabled),
            tagging_model: Some(preferences.tagging.model.as_str().to_string()),
            tagging_context_length: Some(preferences.tagging.context_length.value().into()),
            anthropic_tagging_model: Some(preferences.anthropic.tagging_model.as_str().to_string()),
            anthropic_tagging_effort: Some(
                preferences.anthropic.tagging_effort.as_str().to_string(),
            ),
            plex_playlist_watched: Some(preferences.plex_playlists.watched.as_str().to_string()),
            plex_playlist_order: Some(preferences.plex_playlists.order.as_str().to_string()),
        }
    }
}

impl From<StoredPreferences> for Preferences {
    fn from(stored: StoredPreferences) -> Self {
        let defaults = Preferences::default();
        Self {
            categories_enabled: stored
                .categories_enabled
                .unwrap_or(defaults.categories_enabled),
            home_show_continue_watching: stored
                .home_show_continue_watching
                .unwrap_or(defaults.home_show_continue_watching),
            home_show_categories: stored
                .home_show_categories
                .unwrap_or(defaults.home_show_categories),
            home_show_quick_watches: stored
                .home_show_quick_watches
                .unwrap_or(defaults.home_show_quick_watches),
            home_show_latest: stored.home_show_latest.unwrap_or(defaults.home_show_latest),
            home_show_new_for_you: stored
                .home_show_new_for_you
                .unwrap_or(defaults.home_show_new_for_you),
            // An unknown stored theme reads as the default rather than
            // failing every read of the preferences.
            theme: stored
                .theme
                .and_then(|theme| Theme::new(theme).ok())
                .unwrap_or(defaults.theme),
            ai_enabled: stored.ai_enabled.unwrap_or(defaults.ai_enabled),
            ollama_url: stored.ollama_url.and_then(|url| OllamaUrl::new(url).ok()),
            // Like the theme, a stored value no longer valid reads as the
            // default.
            summaries: SummarySettings {
                enabled: stored
                    .summaries_enabled
                    .unwrap_or(defaults.summaries.enabled),
                model: stored
                    .summaries_model
                    .and_then(|model| SummaryModel::new(model).ok())
                    .unwrap_or(defaults.summaries.model),
                context_length: stored
                    .summaries_context_length
                    .and_then(|length| ContextLength::new(length).ok())
                    .unwrap_or(defaults.summaries.context_length),
                temperature: stored
                    .summaries_temperature
                    .and_then(|temperature| Temperature::new(temperature).ok())
                    .unwrap_or(defaults.summaries.temperature),
                thinking: stored
                    .summaries_thinking
                    .unwrap_or(defaults.summaries.thinking),
                // Kept as saved, even when this version's rules reject it:
                // reading it as the default would erase it on the next save.
                prompt: stored.summaries_prompt.map(SummaryPrompt::from_stored),
            },
            categorization: CategorizationSettings {
                enabled: stored
                    .categorization_enabled
                    .unwrap_or(defaults.categorization.enabled),
                model: stored
                    .categorization_model
                    .and_then(|model| CategorizationModel::new(model).ok())
                    .unwrap_or(defaults.categorization.model),
                // A value no longer valid reads as Auto. The old default
                // every save stored before Auto was dropped by a migration.
                context_length: stored
                    .categorization_context_length
                    .and_then(|length| ContextLength::new(length).ok()),
                temperature: stored
                    .categorization_temperature
                    .and_then(|temperature| Temperature::new(temperature).ok())
                    .unwrap_or(defaults.categorization.temperature),
                thinking: stored
                    .categorization_thinking
                    .unwrap_or(defaults.categorization.thinking),
                prompt: stored
                    .categorization_prompt
                    .map(CategorizationPrompt::from_stored),
            },
            ai_provider: stored
                .ai_provider
                .and_then(|provider| AiProvider::new(&provider).ok())
                .unwrap_or(defaults.ai_provider),
            home_show_moods: stored.home_show_moods.unwrap_or(defaults.home_show_moods),
            tagging: TaggingSettings {
                enabled: stored.tagging_enabled.unwrap_or(defaults.tagging.enabled),
                model: stored
                    .tagging_model
                    .and_then(|model| TaggingModel::new(model).ok())
                    .unwrap_or(defaults.tagging.model),
                context_length: stored
                    .tagging_context_length
                    .and_then(|length| ContextLength::new(length).ok())
                    .unwrap_or(defaults.tagging.context_length),
            },
            anthropic: AnthropicSettings {
                summaries_model: stored
                    .anthropic_summaries_model
                    .and_then(|model| SummaryModel::new(model).ok())
                    .unwrap_or(defaults.anthropic.summaries_model),
                summaries_effort: stored
                    .anthropic_summaries_effort
                    .and_then(|effort| Effort::new(&effort).ok())
                    .unwrap_or(defaults.anthropic.summaries_effort),
                categorization_model: stored
                    .anthropic_categorization_model
                    .and_then(|model| CategorizationModel::new(model).ok())
                    .unwrap_or(defaults.anthropic.categorization_model),
                categorization_effort: stored
                    .anthropic_categorization_effort
                    .and_then(|effort| Effort::new(&effort).ok())
                    .unwrap_or(defaults.anthropic.categorization_effort),
                tagging_model: stored
                    .anthropic_tagging_model
                    .and_then(|model| TaggingModel::new(model).ok())
                    .unwrap_or(defaults.anthropic.tagging_model),
                tagging_effort: stored
                    .anthropic_tagging_effort
                    .and_then(|effort| Effort::new(&effort).ok())
                    .unwrap_or(defaults.anthropic.tagging_effort),
            },
            plex_playlists: PlexPlaylistSettings {
                watched: stored
                    .plex_playlist_watched
                    .and_then(|watched| PlaylistWatched::new(&watched).ok())
                    .unwrap_or(defaults.plex_playlists.watched),
                order: stored
                    .plex_playlist_order
                    .and_then(|order| PlaylistOrder::new(&order).ok())
                    .unwrap_or(defaults.plex_playlists.order),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::llm_server::LlmConnection;
    use crate::infrastructure::shared::sqlite_connection::TestDatabase;

    #[test]
    fn it_should_find_nothing_if_never_saved() {
        let db = TestDatabase::new();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(repository.find().unwrap(), None);
    }

    #[test]
    fn it_should_find_saved_preferences() {
        let db = TestDatabase::new();
        let repository = SqlitePreferencesRepository::new(db.database());
        let preferences = Preferences {
            categories_enabled: false,
            home_show_continue_watching: false,
            home_show_categories: true,
            home_show_quick_watches: true,
            home_show_latest: false,
            home_show_new_for_you: false,
            theme: Theme::Dark,
            ..Preferences::default()
        };

        repository.save(&preferences).unwrap();

        assert_eq!(repository.find().unwrap(), Some(preferences));
    }

    #[test]
    fn it_should_round_trip_the_categorization_settings() {
        let db = TestDatabase::new();
        let repository = SqlitePreferencesRepository::new(db.database());
        let preferences = Preferences {
            categorization: CategorizationSettings {
                enabled: true,
                model: CategorizationModel::new("gemma3:4b").unwrap(),
                prompt: Some(CategorizationPrompt::new("Answer yes or no.").unwrap()),
                ..CategorizationSettings::default()
            },
            ..Preferences::default()
        };

        repository.save(&preferences).unwrap();

        assert_eq!(repository.find().unwrap(), Some(preferences));
    }

    #[test]
    fn it_should_round_trip_a_context_length_of_4096() {
        let db = TestDatabase::new();
        let repository = SqlitePreferencesRepository::new(db.database());
        let preferences = Preferences {
            categorization: CategorizationSettings {
                context_length: Some(ContextLength::new(4096).unwrap()),
                ..CategorizationSettings::default()
            },
            ..Preferences::default()
        };

        repository.save(&preferences).unwrap();

        assert_eq!(repository.find().unwrap(), Some(preferences));
    }

    #[test]
    fn it_should_round_trip_an_overridden_context_length() {
        let db = TestDatabase::new();
        let repository = SqlitePreferencesRepository::new(db.database());
        let preferences = Preferences {
            categorization: CategorizationSettings {
                context_length: Some(ContextLength::new(8192).unwrap()),
                ..CategorizationSettings::default()
            },
            ..Preferences::default()
        };

        repository.save(&preferences).unwrap();

        assert_eq!(repository.find().unwrap(), Some(preferences));
    }

    #[test]
    fn it_should_read_an_invalid_categorization_context_length_as_auto() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"categorization_context_length\": 5}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository
                .find()
                .unwrap()
                .map(|found| found.categorization.context_length),
            Some(None)
        );
    }

    #[test]
    fn it_should_read_missing_categorization_keys_as_defaults() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"summaries_enabled\": true}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository.find().unwrap().map(|found| found.categorization),
            Some(CategorizationSettings::default())
        );
    }

    #[test]
    fn it_should_read_the_categorization_defaults_if_stored_preferences_predate_them() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"categorization_model\": \"gemma3:4b\", \"summaries_context_length\": 8192, \"summaries_temperature\": 0.7, \"summaries_thinking\": false}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository.find().unwrap().map(|found| found.categorization),
            Some(CategorizationSettings {
                model: CategorizationModel::new("gemma3:4b").unwrap(),
                temperature: Temperature::new(0.0).unwrap(),
                thinking: true,
                ..CategorizationSettings::default()
            })
        );
    }

    #[test]
    fn it_should_read_invalid_categorization_settings_as_their_defaults() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"categorization_context_length\": 5, \"categorization_temperature\": 9.0}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository.find().unwrap().map(|found| found.categorization),
            Some(CategorizationSettings {
                temperature: Temperature::new(0.0).unwrap(),
                ..CategorizationSettings::default()
            })
        );
    }

    #[test]
    fn it_should_read_missing_keys_as_defaults() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"categories_enabled\": false}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository.find().map_err(|e| e.to_string()),
            Ok(Some(Preferences {
                categories_enabled: false,
                ..Preferences::default()
            }))
        );
    }

    #[test]
    fn it_should_find_saved_ai_preferences() {
        let db = TestDatabase::new();
        let repository = SqlitePreferencesRepository::new(db.database());
        let preferences = Preferences {
            ai_enabled: true,
            ollama_url: Some(OllamaUrl::new("http://mac.local:11434").unwrap()),
            summaries: SummarySettings {
                enabled: true,
                model: SummaryModel::new("gemma3:4b").unwrap(),
                context_length: ContextLength::new(8192).unwrap(),
                temperature: Temperature::new(0.7).unwrap(),
                thinking: false,
                prompt: Some(SummaryPrompt::shipped()),
            },
            ..Preferences::default()
        };

        repository.save(&preferences).unwrap();

        assert_eq!(repository.find().unwrap(), Some(preferences));
    }

    #[test]
    fn it_should_read_missing_ai_keys_as_defaults() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"categories_enabled\": true, \"home_show_continue_watching\": true, \"home_show_categories\": true, \"home_show_quick_watches\": false, \"home_show_latest\": true, \"theme\": \"dark\"}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository.find().map_err(|e| e.to_string()),
            Ok(Some(Preferences {
                home_show_quick_watches: false,
                theme: Theme::Dark,
                ..Preferences::default()
            }))
        );
    }

    #[test]
    fn it_should_round_trip_the_plex_playlist_preferences() {
        let db = TestDatabase::new();
        let repository = SqlitePreferencesRepository::new(db.database());
        let preferences = Preferences {
            plex_playlists: PlexPlaylistSettings {
                watched: PlaylistWatched::Drop,
                order: PlaylistOrder::OldestFirst,
            },
            ..Preferences::default()
        };

        repository.save(&preferences).unwrap();

        assert_eq!(repository.find().unwrap(), Some(preferences));
    }

    #[test]
    fn it_should_read_missing_plex_playlist_keys_as_defaults() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"theme\": \"dark\"}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository.find().map_err(|e| e.to_string()),
            Ok(Some(Preferences {
                theme: Theme::Dark,
                ..Preferences::default()
            }))
        );
    }

    #[test]
    fn it_should_round_trip_the_provider_and_anthropic_settings() {
        let db = TestDatabase::new();
        let repository = SqlitePreferencesRepository::new(db.database());
        let preferences = Preferences {
            ai_enabled: true,
            ai_provider: AiProvider::Anthropic,
            anthropic: AnthropicSettings {
                summaries_model: SummaryModel::new("claude-sonnet-5-5").unwrap(),
                summaries_effort: Effort::High,
                categorization_model: CategorizationModel::new("claude-opus-5-5").unwrap(),
                categorization_effort: Effort::Low,
                ..Default::default()
            },
            ..Preferences::default()
        };

        repository.save(&preferences).unwrap();

        assert_eq!(repository.find().unwrap(), Some(preferences));
    }

    #[test]
    fn it_should_read_preferences_without_provider_keys_as_their_defaults() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"ai_enabled\": true, \"ollama_url\": \"http://mac.local:11434\", \"summaries_model\": \"gemma3:4b\"}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository.find().map_err(|e| e.to_string()),
            Ok(Some(Preferences {
                ai_enabled: true,
                ollama_url: Some(OllamaUrl::new("http://mac.local:11434").unwrap()),
                summaries: SummarySettings {
                    model: SummaryModel::new("gemma3:4b").unwrap(),
                    ..SummarySettings::default()
                },
                ..Preferences::default()
            }))
        );
        assert_eq!(
            repository
                .find()
                .unwrap()
                .map(|preferences| preferences.connection()),
            Some(Some(LlmConnection::Ollama(
                OllamaUrl::new("http://mac.local:11434").unwrap()
            )))
        );
    }

    #[test]
    fn it_should_read_invalid_ai_values_as_defaults() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"ollama_url\": \"nowhere\", \"summaries_model\": \"\", \"summaries_context_length\": 5, \"summaries_temperature\": 9.0}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository.find().map_err(|e| e.to_string()),
            Ok(Some(Preferences::default()))
        );
    }

    #[test]
    fn it_should_find_no_prompt_if_saved_without_one() {
        let db = TestDatabase::new();
        let repository = SqlitePreferencesRepository::new(db.database());
        repository
            .save(&Preferences {
                summaries: SummarySettings {
                    prompt: Some(SummaryPrompt::shipped()),
                    ..SummarySettings::default()
                },
                ..Preferences::default()
            })
            .unwrap();

        repository.save(&Preferences::default()).unwrap();

        assert_eq!(repository.find().unwrap(), Some(Preferences::default()));
    }

    #[test]
    fn it_should_keep_a_stored_prompt_the_rules_reject() {
        let db = TestDatabase::new();
        db.connection()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"summaries_prompt\": \"## system\"}')",
                [],
            )
            .unwrap();
        let repository = SqlitePreferencesRepository::new(db.database());

        assert_eq!(
            repository.find().map_err(|e| e.to_string()),
            Ok(Some(Preferences {
                summaries: SummarySettings {
                    prompt: Some(SummaryPrompt::from_stored("## system")),
                    ..SummarySettings::default()
                },
                ..Preferences::default()
            }))
        );
    }

    #[test]
    fn it_should_read_tagging_defaults_from_preferences_saved_before_tagging() {
        let db = TestDatabase::new();
        db.database()
            .write()
            .unwrap()
            .execute(
                "INSERT INTO preferences (id, data) VALUES (1, '{\"ai_enabled\":false}')",
                [],
            )
            .unwrap();

        assert_eq!(
            SqlitePreferencesRepository::new(db.database())
                .find()
                .unwrap(),
            Some(Preferences::default())
        );
    }
}
