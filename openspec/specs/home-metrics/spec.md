# home-metrics Specification

## Purpose
Measures whether the home leads to real watches: the home hit rate per week and the supporting measures (clicked positions, hits per row, ignored "New for you" cards, catch-up delay), computed on request from the recorded home signals.

## Requirements

### Requirement: Home Metrics Endpoint
The daemon SHALL provide `GET /api/home/metrics` taking an optional `weeks` (an integer from 1 to 25, default 8) and respond with HTTP status 200 and `{ "weeks", "rows", "positions", "top_row", "catch_up" }`, computed on request over the window of the last `weeks` × 7 days ending now.

#### Scenario: Default window
- **WHEN** a client sends `GET /api/home/metrics` with nothing recorded
- **THEN** the daemon responds with HTTP status 200, 8 entries in `weeks` each with 0 visits and 0 hits, empty `rows`, `positions` and `catch_up`, and `top_row` `{ "seen": 0, "ignored": 0 }`

#### Scenario: Weeks out of range
- **WHEN** a client sends `GET /api/home/metrics?weeks=26`
- **THEN** the daemon responds with HTTP status 400 and the message `Weeks must be between 1 and 25 (got 26)`

#### Scenario: Weeks not a number
- **WHEN** a client sends `GET /api/home/metrics?weeks=many`
- **THEN** the daemon responds with HTTP status 400

### Requirement: Home Hits
A play started from a home card SHALL count as a hit when it is not a rewatch (as "Record A Play" defines it) and it got engaged, having played at least half of its video's duration or 8 minutes during that play, within 12 hours of starting. A home visit SHALL be a hit when at least one play started from its cards is a hit. A video only marked watched, by hand or in bulk, SHALL NOT make a hit, and neither SHALL a play that only resumes a video past its half or up to watched.

#### Scenario: Played past half
- **WHEN** a play started from a card of visit 1 plays half of its video's duration 10 minutes after starting
- **THEN** visit 1 is a hit

#### Scenario: Eight minutes of a long video
- **WHEN** a play started from a card of visit 1, of a 60-minute video, plays 8 minutes of it
- **THEN** visit 1 is a hit

#### Scenario: Opened and marked watched by hand
- **WHEN** a play started from a card of visit 1 stops at 20% and the video is then marked watched by hand
- **THEN** visit 1 is not a hit

#### Scenario: Resumed past half
- **WHEN** a play started from a "Continue watching" card of visit 1 resumes a 1000-second video at 600 seconds and plays 15 seconds
- **THEN** visit 1 is not a hit

#### Scenario: Resumed up to watched
- **WHEN** a play started from a card of visit 1 resumes a 1000-second video at 880 seconds and plays it to its end, making it watched
- **THEN** visit 1 is not a hit

#### Scenario: Watched past the visit
- **WHEN** a play started from a card of visit 1 gets engaged 5 hours after starting, long after visit 1's last home view
- **THEN** visit 1 is a hit

#### Scenario: Past the limit
- **WHEN** a play started from a card of visit 1 gets engaged 13 hours after starting
- **THEN** visit 1 is not a hit

#### Scenario: Rewatch
- **WHEN** a play started from a card of visit 1, of a video already watched, plays to its end
- **THEN** visit 1 is not a hit

#### Scenario: Rewatch finished in a second sitting
- **WHEN** a rewatch of a video stopped at 30%, and a later play of it started from a card of visit 1 plays half of it
- **THEN** visit 1 is not a hit

#### Scenario: Play from elsewhere
- **WHEN** a play started from a channel page plays half of its video during visit 1
- **THEN** visit 1 is not a hit

### Requirement: Weekly Hit Counts
`weeks` SHALL list one entry per 7-day period of the window, newest first, each ending 7 days after it starts and the first one ending now, as `{ "starts_at", "ends_at", "visits", "hits" }`: the home visits started in the period and how many of them are hits. A period with no visit SHALL have 0 visits and 0 hits.

#### Scenario: Visits across two weeks
- **WHEN** 3 visits started 2 days ago, one of them a hit, and 2 started 9 days ago, both hits
- **THEN** the first entry of `weeks` has 3 visits and 1 hit, the second 2 visits and 2 hits

#### Scenario: Window bounds
- **WHEN** a client asks for 2 weeks and one visit started 15 days ago
- **THEN** `weeks` has 2 entries, the first from 7 days ago to now and the second from 14 to 7 days ago, and neither counts that visit

### Requirement: Hits Per Row
`rows` SHALL list, for each home row with cards seen or plays started in the window, `{ "row", "cards_seen", "plays", "hits" }`: the cards seen in it, the plays started from it and how many of those plays are hits. Rows SHALL be `new_for_you`, `wildcard`, `listen`, `focus`, `continue_watching`, `category` (every category section together), `quick_watches` and `latest`, in that order, a row with nothing left out.

#### Scenario: Rows with activity
- **WHEN** in the window 4 "New for you" cards and 1 wildcard were seen, 2 plays started from "New for you", one a hit, and 1 from the wildcard, a hit
- **THEN** `rows` is `new_for_you` with 4 seen, 2 plays and 1 hit, then `wildcard` with 1 seen, 1 play and 1 hit

#### Scenario: Category sections together
- **WHEN** a play started from "More about Chess" and another from "More about Cooking"
- **THEN** `rows` has one `category` entry with 2 plays

#### Scenario: Mood rows
- **WHEN** a card of the `listen` row was seen and played to its end
- **THEN** `rows` has a `listen` entry with 1 seen, 1 play and 1 hit

#### Scenario: Without mood rows
- **WHEN** no card of a mood row was seen or played in the window
- **THEN** `rows` has no `listen` nor `focus` entry

### Requirement: Clicked Card Positions
`positions` SHALL list, for the plays started from the home in the window, `{ "row", "position", "plays" }` per row and position (0-based in the row) with at least one play, in the row order of "Hits Per Row" and then by position.

#### Scenario: Plays at two positions
- **WHEN** 3 plays started from "New for you" position 0, 1 from position 4 and 1 from "Latest videos" position 2
- **THEN** `positions` is `new_for_you` 0 with 3 plays, `new_for_you` 4 with 1, `latest` 2 with 1

### Requirement: Ignored New For You Cards
`top_row` SHALL be `{ "seen", "ignored" }`: `seen` the YouTube videos seen in "New for you" (the wildcard included) in the window, `ignored` those of them seen there in at least 3 visits and never played since first seen there, from anywhere.

#### Scenario: Ignored card
- **WHEN** video A was seen in "New for you" in 3 visits and never played, and video B in 4 visits and played from its channel page after the first
- **THEN** `top_row` is `{ "seen": 2, "ignored": 1 }`

#### Scenario: Seen in fewer visits
- **WHEN** video A was seen in "New for you" in 2 visits and never played
- **THEN** `top_row` is `{ "seen": 1, "ignored": 0 }`

### Requirement: Catch-Up Delay
`catch_up` SHALL list, for the 5 sources with the highest affinity among those with a video watched in the window, highest first, `{ "source_name", "watched", "median_delay_minutes" }`: how many of the source's videos were watched in the window and the median time from their YouTube publication to being watched. Only watches that count for affinity SHALL count: through playback or marked on their own, not in bulk nor from Plex.

#### Scenario: Watched the day after
- **WHEN** a followed channel's three videos published in the window were watched 18, 20 and 30 hours after publication
- **THEN** its `catch_up` entry has `watched` 3 and `median_delay_minutes` 1200

#### Scenario: Even count
- **WHEN** a source's two watched videos took 10 and 20 hours
- **THEN** its `median_delay_minutes` is 900

#### Scenario: Bulk marks left out
- **WHEN** a source's only watches in the window are a bulk mark of its videos
- **THEN** `catch_up` has no entry for it

#### Scenario: Top five
- **WHEN** 7 sources have videos watched in the window
- **THEN** `catch_up` lists the 5 with the highest affinity, highest first
