## MODIFIED Requirements

### Requirement: Settings Page
The application SHALL have a Settings page with the sections "General", "AI", "Plex" and "Home insights", in that order, at `/settings/general`, `/settings/ai`, `/settings/plex` and `/settings/home-insights`. A section nav SHALL list them, marking the open one: a column beside the section on wide viewports, a row of tabs above it on mobile-width ones. Under each name the nav SHALL show the section's status: "Home and categories" for General; "Off", "On · Ollama" or "On · Anthropic" for AI, from the saved `ai_enabled` and `ai_provider`; for Plex "Not set up" when Plex isn't configured, "Not checked yet" before its first sync, "Connected" when the latest sync reached it, or "Can't reach Plex" when it didn't; and "Hit rate and trends" for Home insights. A status SHALL NOT show while its data is loading or failed to load. On mobile-width viewports the statuses SHALL NOT show. `/settings` SHALL open "General".

#### Scenario: Switching sections
- **WHEN** a user on `/settings/general` activates "Plex" in the section nav
- **THEN** the URL becomes `/settings/plex`, the Plex section shows and "Plex" is marked as open

#### Scenario: Opening home insights
- **WHEN** a user on `/settings/general` activates "Home insights" in the section nav
- **THEN** the URL becomes `/settings/home-insights` and the Home insights section shows

#### Scenario: Bare settings route
- **WHEN** a user opens `/settings`
- **THEN** the URL becomes `/settings/general` and the General section shows

#### Scenario: Back button
- **WHEN** a user goes from `/settings/general` to `/settings/ai` and presses back
- **THEN** the General section shows again

#### Scenario: Mobile width
- **WHEN** a user opens `/settings/ai` on a mobile-width viewport
- **THEN** the sections show as tabs above the AI section, with no horizontal page scroll

#### Scenario: Statuses
- **WHEN** AI is on with Anthropic and the latest Plex sync reached the server
- **THEN** the nav shows "On · Anthropic" under "AI" and "Connected" under "Plex"

#### Scenario: Plex not set up
- **WHEN** Plex isn't configured and AI is off
- **THEN** the nav shows "Off" under "AI" and "Not set up" under "Plex"

### Requirement: Play Origin
When playback of a selected video first starts, the web UI SHALL send `POST /api/videos/{id}/plays` with its origin, and SHALL send that play's id with every progress report of it, beacons included, together with `played_seconds`: the seconds of the video the player has actually played since the video was loaded, its played ranges summed and rounded down, so seeking adds nothing. The origin is `home` (with the card's visit, row and position) from a home card, `search` from the search dialog, `queue` when picked while another video was selected on the same page, otherwise the page: `channel`, `playlist`, `category` or `favorites`.

#### Scenario: Play from a home card
- **WHEN** a user opens the first "New for you" card of visit 3 and the video starts playing
- **THEN** the web UI sends a play with origin `home`, visit 3, row `new_for_you` and position 0

#### Scenario: Play from a channel page
- **WHEN** a user opens a channel's view and picks one of its videos, which starts playing
- **THEN** the web UI sends a play with origin `channel`

#### Scenario: Play from the queue
- **WHEN** a video is playing on a playlist's view and the user picks another one from "Up next"
- **THEN** the web UI sends a play of the new video with origin `queue`

#### Scenario: Play from search
- **WHEN** a user picks a video in the search dialog and it starts playing
- **THEN** the web UI sends a play with origin `search`

#### Scenario: Pausing and resuming
- **WHEN** a playing video is paused and resumed
- **THEN** no second play is sent

#### Scenario: Progress carries the play
- **WHEN** a play has id 7 and the player reports progress, also as a beacon when the page is hidden
- **THEN** each report carries `play_id` 7 and `played_seconds`

#### Scenario: Played time after a resume
- **WHEN** a video resumes at 600 seconds and plays to 615.8 seconds before it is paused
- **THEN** the report carries position 615 and `played_seconds` 15

#### Scenario: Played time after seeking forward
- **WHEN** a video plays from 0 to 20 seconds, is sought to 500 and plays to 510 before it is paused
- **THEN** the report carries `played_seconds` 30

#### Scenario: Recording the play fails
- **WHEN** sending the play fails
- **THEN** playback continues and progress is reported without `play_id` nor `played_seconds`

## ADDED Requirements

### Requirement: Home Insights Hit Rate
The "Home insights" section SHALL load `GET /api/home/metrics?weeks=8` and show this week's hit rate (the first week) as a large percentage, rounded to a whole number, next to last week's, each with its counts ("5 of 12 visits"). A week with no visits SHALL read "No data" and a week with 1 to 4 visits "Not enough data" with its counts, never a percentage.

#### Scenario: Rate this week and last
- **WHEN** this week has 12 visits and 5 hits and last week 10 visits and 3 hits
- **THEN** the section shows "42%" with "5 of 12 visits" for this week and "30%" with "3 of 10 visits" for last week

#### Scenario: Week without visits
- **WHEN** last week has no visits and the window has 5 or more
- **THEN** last week reads "No data", not "0%"

#### Scenario: Week under the minimum
- **WHEN** this week has 3 visits and 1 hit and the window has 5 or more
- **THEN** this week reads "Not enough data" with "1 of 3 visits"

### Requirement: Home Insights Trend
The "Home insights" section SHALL show the 8 weeks as a trend of bars, oldest on the left, each bar's height its hit rate and each labelled with the date its week starts. Each week SHALL read as text to assistive technology, e.g. "Week of 3 Nov: 42%, 5 of 12 visits"; a week with no visits or under 5 SHALL have no bar and read "No data" or "Not enough data".

#### Scenario: Trend of eight weeks
- **WHEN** the metrics hold 8 weeks with visits in 6 of them
- **THEN** the trend lists 8 weeks oldest first, 6 with their rate and 2 reading "No data"

### Requirement: Home Insights Supporting Measures
Below the trend, the "Home insights" section SHALL show small tables: hits per row (row, cards seen, plays, hits), with rows named as on the home and the wildcard as "Something different"; clicked cards (row, card number from 1, plays); the ignored share of "New for you" ("2 of 9 cards ignored (22%)", seen in 3 or more visits and never played); and the catch-up delay (source, videos watched, median delay as "45 min", "20 h" or "2 d 4 h"). A measure with nothing to show SHALL say so in one line.

#### Scenario: Hits per row
- **WHEN** the metrics list `wildcard` with 3 seen, 1 play and 1 hit
- **THEN** the hits per row table has a "Something different" row reading 3, 1 and 1

#### Scenario: Clicked cards
- **WHEN** the metrics list `new_for_you` position 0 with 3 plays
- **THEN** the clicked cards table has a "New for you" row with "Card 1" and 3

#### Scenario: Catch-up delay
- **WHEN** a source's median delay is 1200 minutes over 3 videos
- **THEN** the catch-up table shows the source with 3 and "20 h"

#### Scenario: No catch-up yet
- **WHEN** `catch_up` is empty
- **THEN** the catch-up measure says no source had a video watched in these weeks

### Requirement: Home Insights States
While the metrics load, the "Home insights" section SHALL show a loading placeholder; when they fail, "Failed to load home insights: <message>". With fewer than 5 visits in the whole window it SHALL show only a plain explanation instead of the measures: "Not enough data yet: the home had <n> visits in the last 8 weeks. Hit rates show from 5 visits." ("1 visit" when there is one). It SHALL read without horizontal scrolling at phone width, in light and dark themes.

#### Scenario: Not enough data
- **WHEN** the window has 3 visits
- **THEN** the section shows "Not enough data yet: the home had 3 visits in the last 8 weeks. Hit rates show from 5 visits." and no rate, trend or table

#### Scenario: Failure
- **WHEN** loading the metrics fails with "database is locked"
- **THEN** the section shows "Failed to load home insights: database is locked"

#### Scenario: Loading
- **WHEN** the metrics have not answered yet
- **THEN** the section shows a loading placeholder and no measure

### Requirement: Wildcard Card Signals
The "New for you" wildcard card ("Something different") SHALL record its impressions and plays with row `wildcard` and its position in "New for you"; every other "New for you" card keeps row `new_for_you`.

#### Scenario: Wildcard seen
- **WHEN** the wildcard, third in "New for you", stays at least half visible for 1 second
- **THEN** the web UI sends an impression of its video with row `wildcard` and position 2

#### Scenario: Wildcard played
- **WHEN** a user opens the wildcard card of visit 3 and the video starts playing
- **THEN** the web UI sends a play with origin `home`, visit 3, row `wildcard` and position 2
