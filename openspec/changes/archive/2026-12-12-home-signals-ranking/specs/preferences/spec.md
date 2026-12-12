## MODIFIED Requirements

### Requirement: Preferences And Their Defaults
The daemon SHALL keep one set of preferences: `categories_enabled`, `home_show_new_for_you`, `home_show_continue_watching`, `home_show_categories`, `home_show_quick_watches` and `home_show_latest`, each a boolean that defaults to `true`; `theme`, either `"light"` or `"dark"`, that defaults to `"light"`; `ai_enabled`, `summaries_enabled` and `categorization_enabled`, booleans that default to `false`; `ai_provider`, either `"ollama"` or `"anthropic"`, that defaults to `"ollama"`; `ollama_url`, an http(s) URL that defaults to unset (`null`); `summaries_model`, defaulting to `"qwen3:4b"`; `summaries_context_length`, defaulting to `12288`; `summaries_temperature`, defaulting to `0.3`; `summaries_thinking`, defaulting to `true`; and `summaries_prompt`, defaulting to the summary prompt shipped with the running version (`prompts/summaries/v3.md`), read alongside `summaries_prompt_is_default`; `categorization_model`, defaulting to `"qwen3:4b"`; `categorization_context_length`, defaulting to Auto (see "Auto Categorization Context Length"), read alongside `categorization_context_length_is_auto`; `categorization_temperature`, defaulting to `0`; `categorization_thinking`, defaulting to `true`; and `categorization_prompt`, defaulting to the categorization prompt shipped with the running version (`prompts/categorization/v2-batch.md`), read alongside `categorization_prompt_is_default`; `anthropic_summaries_model` and `anthropic_categorization_model`, defaulting to `"claude-haiku-5-5"`; and `anthropic_summaries_effort` and `anthropic_categorization_effort`, defaulting to `"low"`. Every preference SHALL be read alongside `anthropic_available` (see "Anthropic Availability"). A preference never saved SHALL read as its default, including after an upgrade that adds a new preference. A stored `theme` that is neither `"light"` nor `"dark"` SHALL read as `"light"`.

#### Scenario: Fresh install
- **WHEN** no preferences have been saved and no category has an AI prompt
- **THEN** every display boolean preference reads as `true`, `theme` reads as `"light"`, `ai_enabled`, `summaries_enabled` and `categorization_enabled` read as `false`, `ai_provider` reads as `"ollama"`, `ollama_url` reads as `null`, the summary settings read as `qwen3:4b`, `12288`, `0.3`, thinking on and the shipped prompt, the categorization settings read as `qwen3:4b`, `4096` with `categorization_context_length_is_auto` `true`, `0`, thinking on and the shipped prompt, and both Anthropic models read as `claude-haiku-5-5` with effort `low`

#### Scenario: Preferences survive a restart
- **WHEN** `categories_enabled` is saved as `false` and the daemon restarts
- **THEN** `categories_enabled` reads as `false`

#### Scenario: Upgrading from a version without a theme
- **WHEN** preferences were saved by a version that had no `theme` preference
- **THEN** the saved preferences keep their values and `theme` reads as `"light"`

#### Scenario: Upgrading from a version without AI preferences
- **WHEN** preferences were saved by a version that had no AI preferences
- **THEN** the saved preferences keep their values and every AI, summary and categorization preference reads as its default

#### Scenario: Upgrading from a version without the categorization generation settings
- **WHEN** preferences were saved by a version that had `categorization_model` but no context length, temperature or thinking for categorization
- **THEN** the saved preferences keep their values, the context length reads as Auto, and temperature and thinking read as `0` and `true`, not the summary defaults

#### Scenario: Upgrading from a version without providers
- **WHEN** preferences were saved by a version with AI on and an Ollama URL but no `ai_provider`
- **THEN** the saved preferences keep their values, `ai_provider` reads as `"ollama"` and AI keeps running on Ollama

#### Scenario: Upgrading from a version without new for you
- **WHEN** preferences were saved by a version that had no `home_show_new_for_you`
- **THEN** the saved preferences keep their values and `home_show_new_for_you` reads as `true`

#### Scenario: Turning new for you off
- **WHEN** a client sends `PATCH /api/preferences` with only `home_show_new_for_you` `false`
- **THEN** the daemon responds with HTTP status 200 and `home_show_new_for_you` `false`, and every other preference is unchanged
