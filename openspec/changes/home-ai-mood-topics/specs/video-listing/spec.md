## ADDED Requirements

### Requirement: Home Mood Rows In The Response
The home endpoint SHALL return `listen` and `focus`, each a list of home cards with their `reason`, as `home-moods` describes. Their videos SHALL be left out of the category sections, "Quick watches" and "Latest videos", so a YouTube video stays in at most one section.

#### Scenario: Mood rows listed
- **WHEN** tagging is available and 3 candidates are tagged `listen`
- **THEN** the home response holds them under `listen`, each with its `reason`, and none of them under `latest`

#### Scenario: Without tagging
- **WHEN** AI is off
- **THEN** the home response holds `listen` and `focus` as empty lists

## MODIFIED Requirements

### Requirement: Home Sections Follow Preferences
The home endpoint SHALL return an empty list for each section turned off in the preferences: "New for you" when `home_show_new_for_you` is off, "Continue watching" when `home_show_continue_watching` is off, `listen` and `focus` when `home_show_moods` is off, "Quick watches" when `home_show_quick_watches` is off, "Latest videos" when `home_show_latest` is off, and no category sections when `home_show_categories` or `categories_enabled` is off. A section turned off SHALL show no video, so videos it would have held can appear in the sections after it.

#### Scenario: New for you turned off
- **WHEN** `home_show_new_for_you` is off and a fresh, short video of a followed source is downloaded
- **THEN** "New for you" is empty and the video appears under "Quick watches"

#### Scenario: Continue watching turned off
- **WHEN** `home_show_continue_watching` is off and an unwatched short video has been started recently
- **THEN** "Continue watching" is empty and the video appears under "Quick watches"

#### Scenario: Categories turned off
- **WHEN** `categories_enabled` is off and "Chess" has pending videos
- **THEN** the response holds no category sections, and Chess's videos can appear under "Quick watches" or "Latest videos"

#### Scenario: Home category sections turned off
- **WHEN** `categories_enabled` is on, `home_show_categories` is off and "Chess" has pending videos
- **THEN** the response holds no category sections

#### Scenario: Latest videos turned off
- **WHEN** `home_show_latest` is off
- **THEN** "Latest videos" is empty and the other sections are unchanged

#### Scenario: Mood rows turned off
- **WHEN** tagging is available, `home_show_moods` is off and 4 short unwatched videos are tagged `listen`
- **THEN** `listen` is empty and the videos appear under "Quick watches"

#### Scenario: Everything on
- **WHEN** every preference is on
- **THEN** the home response is the same as without preferences
