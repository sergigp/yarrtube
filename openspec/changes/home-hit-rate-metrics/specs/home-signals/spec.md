## MODIFIED Requirements

### Requirement: Record Home Impressions
The daemon SHALL provide `POST /api/home/visits/{id}/impressions` taking `video_id`, `row` (`new_for_you`, `wildcard`, `listen`, `focus`, `continue_watching`, `category`, `quick_watches` or `latest`), `position` (0-based, in the row) and, when `row` is `category`, `category_id`. It SHALL record that the visit showed the video's YouTube video there, at most once per YouTube video per visit, keeping the first, and respond with HTTP status 204. `wildcard` is the "New for you" wildcard card, its position its place in "New for you".

#### Scenario: Card seen
- **WHEN** a client sends an impression for visit 1 of video `v1` in `new_for_you` at position 0
- **THEN** the daemon responds with HTTP status 204 and records that visit 1 showed `v1`'s YouTube video in `new_for_you` at position 0

#### Scenario: Wildcard card seen
- **WHEN** a client sends an impression for visit 1 of video `v1` in `wildcard` at position 2
- **THEN** the daemon responds with HTTP status 204 and records that visit 1 showed `v1`'s YouTube video in `wildcard` at position 2

#### Scenario: Mood row card seen
- **WHEN** a client sends an impression for visit 1 of video `v1` in `listen` at position 2
- **THEN** the daemon responds with HTTP status 204 and records that visit 1 showed `v1`'s YouTube video in `listen` at position 2

#### Scenario: Same video seen twice in a visit
- **WHEN** visit 1 already has an impression of `v1` in `latest` at position 4, and a client sends one for `v1` in `new_for_you` at position 0
- **THEN** the daemon responds with HTTP status 204 and visit 1 keeps one impression of `v1`, in `latest` at position 4

#### Scenario: Two copies of one YouTube video
- **WHEN** a client sends an impression for the channel copy of a video in visit 1, then one for its playlist copy
- **THEN** visit 1 keeps one impression of that YouTube video

#### Scenario: Same video in another visit
- **WHEN** visit 1 has an impression of `v1` and a client sends one for `v1` in visit 2
- **THEN** both visits keep their impression of `v1`

#### Scenario: Category row
- **WHEN** a client sends an impression in `category` with `category_id` `chess`
- **THEN** the impression records the category `chess`

#### Scenario: Category row without its category
- **WHEN** a client sends an impression in `category` without `category_id`
- **THEN** the daemon responds with HTTP status 400 and the message `category_id is required for the category row`, and records nothing

#### Scenario: Unknown row
- **WHEN** a client sends an impression with `row` `sidebar`
- **THEN** the daemon responds with HTTP status 400 and the message `Row must be one of new_for_you, wildcard, listen, focus, continue_watching, category, quick_watches or latest (got "sidebar")`

#### Scenario: Negative position
- **WHEN** a client sends an impression with `position` `-1`
- **THEN** the daemon responds with HTTP status 400 and the message `Position must not be negative (got -1)`

#### Scenario: Unknown visit
- **WHEN** a client sends an impression for a visit that is not recorded
- **THEN** the daemon responds with HTTP status 404 and records nothing

#### Scenario: Unknown video
- **WHEN** a client sends an impression for a video `id` that is not stored
- **THEN** the daemon responds with HTTP status 404 and records nothing

### Requirement: Record A Play
The daemon SHALL provide `POST /api/videos/{id}/plays` taking `origin` (`home`, `channel`, `playlist`, `category`, `search`, `favorites` or `queue`) and, for `home`, `visit_id`, `row` and `position` (as in "Record Home Impressions", `category_id` for the `category` row). It SHALL record a play of the video's YouTube video started now, with its origin, a furthest position of 0, nothing played, not watched through it, not yet engaged, and whether it is a rewatch, and respond with HTTP status 201 and `{ "id": <integer> }`. A play SHALL be a rewatch when the video was already watched when it started, or when the latest earlier play of the same YouTube video was a rewatch that did not make the video watched (a rewatch picked up again).

#### Scenario: Play from a channel page
- **WHEN** a client sends `POST /api/videos/v1/plays` with `origin` `channel`
- **THEN** the daemon responds with HTTP status 201 and `id` `1`, and records play 1 of `v1` started now from `channel`, not a rewatch

#### Scenario: Play from the home
- **WHEN** a client sends a play of `v1` with `origin` `home`, `visit_id` 3, `row` `new_for_you` and `position` 2
- **THEN** the daemon responds with HTTP status 201 and the play records visit 3, `new_for_you` and position 2

#### Scenario: Play of a watched video
- **WHEN** `v1` is watched and a client sends a play of it
- **THEN** the play records that it is a rewatch

#### Scenario: Rewatch picked up again
- **WHEN** play 1 of `v1` was a rewatch that stopped at 30%, leaving `v1` unwatched, and a client sends a play of `v1`, or of another copy of its YouTube video
- **THEN** the new play records that it is a rewatch

#### Scenario: After a finished rewatch
- **WHEN** play 1 of `v1` was a rewatch that made `v1` watched again, then `v1` was marked unwatched by hand, and a client sends a play of `v1`
- **THEN** the new play is not a rewatch

#### Scenario: Unfinished first watch picked up again
- **WHEN** play 1 of `v1`, not a rewatch, stopped at 30% and a client sends a play of `v1`
- **THEN** the new play is not a rewatch

#### Scenario: Home play without its visit
- **WHEN** a client sends a play with `origin` `home` and no `visit_id`
- **THEN** the daemon responds with HTTP status 400 and the message `visit_id is required for a play from the home`, and records nothing

#### Scenario: Unknown origin
- **WHEN** a client sends a play with `origin` `plex`
- **THEN** the daemon responds with HTTP status 400 and the message `Origin must be one of home, channel, playlist, category, search, favorites or queue (got "plex")`

#### Scenario: Unknown video
- **WHEN** a client sends a play for a video `id` that is not stored
- **THEN** the daemon responds with HTTP status 404 and records nothing

#### Scenario: Home play from an unknown visit
- **WHEN** a client sends a play with `origin` `home` and a `visit_id` that is not recorded
- **THEN** the daemon responds with HTTP status 404 and records nothing

### Requirement: Progress Reports Update Their Play
`POST /api/videos/{id}/progress` SHALL accept an optional `play_id` and an optional `played_seconds` (a non-negative integer: how many seconds of the video the player actually played during this play, seeks excluded). When `play_id` names a recorded play and the report is not stale, the play's furthest position SHALL become the larger of its own and the reported one, its played time the larger of its own and `played_seconds` (unchanged without it), and the play SHALL count as watched through playback when the report makes the unwatched video watched. The first such report that brings the played time to at least half the video's known duration, or to at least 480 seconds (8 minutes), SHALL record now as when the play got engaged; later reports SHALL keep it. Neither the reported position nor becoming watched SHALL engage a play by itself. A `play_id` that names no play SHALL be ignored. The report itself SHALL be applied and answered as without `play_id`, beacons included.

#### Scenario: Progress through a play
- **WHEN** play 1 has a furthest position of 60 and a client reports position 300 with `play_id` 1
- **THEN** play 1's furthest position becomes 300

#### Scenario: Seeking back
- **WHEN** play 1 has a furthest position of 300 and a client reports position 120 with `play_id` 1
- **THEN** play 1's furthest position stays 300

#### Scenario: Half played
- **WHEN** play 1 is of a 1000-second video and a client reports position 500 and `played_seconds` 500 with `play_id` 1
- **THEN** play 1's played time becomes 500 and it records now as when it got engaged

#### Scenario: Eight minutes of a long video
- **WHEN** play 1 is of a 3600-second video and a client reports position 480 and `played_seconds` 480 with `play_id` 1
- **THEN** play 1 records now as when it got engaged

#### Scenario: Resumed past half
- **WHEN** play 1 is of a 1000-second video resumed at 600 seconds, and a client reports position 615 and `played_seconds` 15 with `play_id` 1
- **THEN** play 1 is not engaged

#### Scenario: Seeking forward
- **WHEN** play 1 is of a 1000-second video and a client reports position 900 and `played_seconds` 20 with `play_id` 1
- **THEN** play 1 is not engaged

#### Scenario: Watched through a resumed play
- **WHEN** play 1 of an unwatched 1000-second video resumed at 880 seconds, and a client reports position 905 and `played_seconds` 25 with `play_id` 1
- **THEN** the daemon responds with `watched: true`, play 1 counts as watched through playback and is not engaged

#### Scenario: Engaged kept
- **WHEN** play 1 got engaged an hour ago and a client reports `played_seconds` 800 with `play_id` 1
- **THEN** play 1 keeps when it got engaged an hour ago

#### Scenario: Played time never goes down
- **WHEN** play 1 has played 300 seconds and a client reports `played_seconds` 100 with `play_id` 1, or no `played_seconds`
- **THEN** play 1's played time stays 300

#### Scenario: Unknown duration
- **WHEN** play 1's video has no known duration and a client reports `played_seconds` 300 with `play_id` 1, then `played_seconds` 480
- **THEN** play 1 is not engaged after the first report and is engaged after the second

#### Scenario: Negative played time
- **WHEN** a client reports `played_seconds` `-1`
- **THEN** the daemon responds with HTTP status 400 and the message `Played seconds must not be negative (got -1)`, and applies nothing

#### Scenario: Watched through the play
- **WHEN** an unwatched video's report with `play_id` 1 reaches 90% of its duration
- **THEN** the daemon responds with `watched: true` and play 1 counts as watched through playback

#### Scenario: Stale report
- **WHEN** a stale report names `play_id` 1
- **THEN** play 1 is unchanged

#### Scenario: Unknown play
- **WHEN** a client reports progress with a `play_id` that names no play
- **THEN** the daemon responds as it would without `play_id` and records no play
