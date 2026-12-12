## ADDED Requirements

### Requirement: Tagging Preferences
The preferences SHALL include `tagging_enabled`, a boolean defaulting to `true`; `tagging_model` (Ollama), defaulting to `"qwen3:4b"`; `tagging_context_length` (Ollama), defaulting to `8192`; `anthropic_tagging_model`, defaulting to `"claude-haiku-5-5"`; and `anthropic_tagging_effort`, defaulting to `"low"`. They SHALL be read and saved like every other preference and read as their defaults when never saved, including after an upgrade.

#### Scenario: Fresh install
- **WHEN** no preferences have been saved and a client requests `GET /api/preferences`
- **THEN** `tagging_enabled` is `true`, `tagging_model` `"qwen3:4b"`, `tagging_context_length` `8192`, `anthropic_tagging_model` `"claude-haiku-5-5"` and `anthropic_tagging_effort` `"low"`

#### Scenario: Upgrading from a version without tagging
- **WHEN** preferences were saved by a version that had no tagging preferences
- **THEN** the saved preferences keep their values and every tagging preference reads as its default

#### Scenario: Saving tagging settings
- **WHEN** a client sends `PATCH /api/preferences` with `tagging_enabled` `false`, `tagging_model` `"gemma3:4b"`, `tagging_context_length` `4096`, `anthropic_tagging_model` `"claude-sonnet-5-5"` and `anthropic_tagging_effort` `"medium"`
- **THEN** the daemon responds with HTTP status 200 and those values, and the summary and categorization settings are unchanged

### Requirement: Tagging Settings Validation
`tagging_model` and `anthropic_tagging_model` SHALL be non-blank names of at most 200 characters, else rejected with `Tagging model must be named (got "<value>")`. `tagging_context_length` SHALL be an integer from 1024 to 131072, else rejected with `Context length must be between 1024 and 131072 (got <value>)`. `anthropic_tagging_effort` SHALL be `"low"`, `"medium"` or `"high"`, else rejected with `Effort must be "low", "medium" or "high" (got "<value>")`. Each rejection is HTTP status 400 and saves nothing.

#### Scenario: Blank model
- **WHEN** a client sends `PATCH /api/preferences` with `tagging_model` `" "`
- **THEN** the daemon responds with HTTP status 400 and the message `Tagging model must be named (got " ")`

#### Scenario: Context length out of range
- **WHEN** a client sends `PATCH /api/preferences` with `tagging_context_length` `512`
- **THEN** the daemon responds with HTTP status 400 and the message `Context length must be between 1024 and 131072 (got 512)`

#### Scenario: Unknown effort
- **WHEN** a client sends `PATCH /api/preferences` with `anthropic_tagging_effort` `"max"`
- **THEN** the daemon responds with HTTP status 400 and the message `Effort must be "low", "medium" or "high" (got "max")`

### Requirement: Mood Rows Preference
The preferences SHALL include `home_show_moods`, a boolean defaulting to `true`, read and saved like the other home section preferences, and read as `true` when never saved, including after an upgrade.

#### Scenario: Turning mood rows off
- **WHEN** a client sends `PATCH /api/preferences` with only `home_show_moods` `false`
- **THEN** the daemon responds with HTTP status 200 and `home_show_moods` `false`, and every other preference is unchanged

#### Scenario: Upgrading from a version without mood rows
- **WHEN** preferences were saved by a version that had no `home_show_moods`
- **THEN** `home_show_moods` reads as `true`
