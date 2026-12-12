## MODIFIED Requirements

### Requirement: AI Page
The web UI SHALL show, as the Settings page's "AI" section at `/settings/ai`, a page titled "AI". Beside the title SHALL be an "AI features" switch. Under the title SHALL be "Summaries, automatic categorization and mood tagging, run on a local Ollama server or on Anthropic." and an "AI guide" link to `doc/AI.md` on GitHub. Below them SHALL come these cards, in order:
- "Provider": the provider choice described in "Provider Choice", plus, while Ollama is selected, an "Ollama URL" field and a "Test connection" button.
- "Summaries".
- "Categorization", as "Categorization Section" describes.
- "Tagging", as "Tagging Section" describes.

The "Summaries" card SHALL have a "Summaries" switch beside its heading, with the description "Summarize videos from channels and playlists that have summaries on. The summary shows on the video's page." It SHALL also have "Model", disabled while summaries are off, and, only while summaries are on, the summary settings of the selected provider, all filled with that provider's saved preferences. The whole Summaries card SHALL be disabled while "AI features" is off.

#### Scenario: Fresh install
- **WHEN** a user opens `/settings/ai` and nothing has been saved
- **THEN** "AI features" is off, the URL is empty, the "Summaries" switch is off and disabled, "Model" shows `qwen3:4b` disabled, and neither "Advanced" nor "Prompt" is shown

#### Scenario: Summaries turned on
- **WHEN** a user turns "AI features" on and then "Summaries" on, with Ollama selected
- **THEN** "Model" shows `qwen3:4b`, and "Advanced" and "Prompt" are closed; opening "Advanced" shows `12288`, `0.3` and thinking on, and opening "Prompt" shows the shipped prompt, all editable

#### Scenario: AI turned off with summaries on
- **WHEN** summaries are on and "AI features" is off
- **THEN** the summary settings show but are disabled

#### Scenario: Reached from the old route
- **WHEN** a user opens `/ai`
- **THEN** the URL becomes `/settings/ai` and this section shows

#### Scenario: Tagging card last
- **WHEN** a user opens `/settings/ai` with categories on
- **THEN** the cards are "Provider", "Summaries", "Categorization" and "Tagging", in that order

## ADDED Requirements

### Requirement: Tagging Section
The "Tagging" card SHALL have a "Tagging" switch beside its heading, filled with `tagging_enabled`, with the description "Tag new videos by mood and topic for the home's Just listen and Focus rows. One small call per video." It SHALL have "Model", disabled while tagging is off, listed as in "Model Picker" or "Anthropic Model Picker" for the selected provider. Only while tagging is on, it SHALL show, with Ollama, "Context length" directly in the card, and with Anthropic, "Effort" (accessible name "Tagging effort") as in "Effort Field". The whole card SHALL be disabled while "AI features" is off. Changes SHALL be saved from the save bar, sending only the changed fields, named "Tagging", "Tagging model", "Tagging context length" or "Tagging effort" in the bar.

#### Scenario: Fresh install with AI on
- **WHEN** a user turns "AI features" on with Ollama selected and nothing else saved
- **THEN** the "Tagging" switch is on, "Model" shows `qwen3:4b` and "Context length" shows `8192`

#### Scenario: Anthropic tagging settings
- **WHEN** Anthropic is selected and tagging is on
- **THEN** the card shows "Model" with `claude-haiku-5-5` selected and "Tagging effort" set to "Low", and no context length

#### Scenario: Saving the Anthropic tagging model
- **WHEN** Anthropic is selected, a user picks `claude-sonnet-5-5` in the Tagging "Model" and activates "Save changes"
- **THEN** a `PATCH /api/preferences` with only `anthropic_tagging_model` `"claude-sonnet-5-5"` is sent and "Saved" shows

#### Scenario: Saving the Ollama context length
- **WHEN** Ollama is selected, a user changes the Tagging "Context length" to `4096` and activates "Save changes"
- **THEN** a `PATCH /api/preferences` with only `tagging_context_length` `4096` is sent

#### Scenario: Turning tagging off
- **WHEN** a user turns "Tagging" off
- **THEN** the bar says "1 unsaved change" and names "Tagging", "Model" is disabled, and "Save changes" sends only `tagging_enabled` `false`

#### Scenario: AI off
- **WHEN** "AI features" is off
- **THEN** the whole "Tagging" card is disabled

#### Scenario: Categories off
- **WHEN** `categories_enabled` is off
- **THEN** the "Tagging" card is still shown
