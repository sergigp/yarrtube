# home-signals Specification

## Purpose
Records what the owner does around the home page (visits, the cards actually seen, and every play with where it started) so the home can rank by inferred interest and a later change can measure how often a visit leads to a play.

## Requirements

### Requirement: Start Or Continue A Home Visit
The daemon SHALL provide `POST /api/home/visits`, taking no body. When the latest visit was last seen less than 30 minutes ago it SHALL continue that visit, marking it seen now; otherwise it SHALL start a new visit, identified by the next integer id. It SHALL respond with HTTP status 200 and `{ "id": <integer>, "started_at": <RFC 3339> }` of the visit.

#### Scenario: First visit
- **WHEN** no visit is recorded and a client sends `POST /api/home/visits`
- **THEN** the daemon responds with HTTP status 200, `id` `1` and `started_at` now

#### Scenario: Home opened again shortly after
- **WHEN** visit 1 was last seen 10 minutes ago and a client sends `POST /api/home/visits`
- **THEN** the daemon responds with `id` `1` and visit 1's original `started_at`

#### Scenario: Each view extends the visit
- **WHEN** visit 1 started 50 minutes ago and was last seen 25 minutes ago, and a client sends `POST /api/home/visits`
- **THEN** the daemon responds with `id` `1`

#### Scenario: Home opened after 30 minutes away
- **WHEN** visit 1 was last seen 30 minutes ago and a client sends `POST /api/home/visits`
- **THEN** the daemon responds with `id` `2` and `started_at` now

### Requirement: Record Home Impressions
The daemon SHALL provide `POST /api/home/visits/{id}/impressions` taking `video_id`, `row` (`new_for_you`, `listen`, `focus`, `continue_watching`, `category`, `quick_watches` or `latest`), `position` (0-based, in the row) and, when `row` is `category`, `category_id`. It SHALL record that the visit showed the video's YouTube video there, at most once per YouTube video per visit, keeping the first, and respond with HTTP status 204.

#### Scenario: Card seen
- **WHEN** a client sends an impression for visit 1 of video `v1` in `new_for_you` at position 0
- **THEN** the daemon responds with HTTP status 204 and records that visit 1 showed `v1`'s YouTube video in `new_for_you` at position 0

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
- **THEN** the daemon responds with HTTP status 400 and the message `Row must be one of new_for_you, listen, focus, continue_watching, category, quick_watches or latest (got "sidebar")`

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
The daemon SHALL provide `POST /api/videos/{id}/plays` taking `origin` (`home`, `channel`, `playlist`, `category`, `search`, `favorites` or `queue`) and, for `home`, `visit_id`, `row` and `position` (as in "Record Home Impressions", `category_id` for the `category` row). It SHALL record a play of the video's YouTube video started now, with its origin, a furthest position of 0 and not watched through it, and respond with HTTP status 201 and `{ "id": <integer> }`.

#### Scenario: Play from a channel page
- **WHEN** a client sends `POST /api/videos/v1/plays` with `origin` `channel`
- **THEN** the daemon responds with HTTP status 201 and `id` `1`, and records play 1 of `v1` started now from `channel`

#### Scenario: Play from the home
- **WHEN** a client sends a play of `v1` with `origin` `home`, `visit_id` 3, `row` `new_for_you` and `position` 2
- **THEN** the daemon responds with HTTP status 201 and the play records visit 3, `new_for_you` and position 2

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
`POST /api/videos/{id}/progress` SHALL accept an optional `play_id`. When it names a recorded play and the report is not stale, the play's furthest position SHALL become the larger of its own and the reported one, and the play SHALL count as watched through playback when the report makes the unwatched video watched. A `play_id` that names no play SHALL be ignored. The report itself SHALL be applied and answered as without `play_id`, beacons included.

#### Scenario: Progress through a play
- **WHEN** play 1 has a furthest position of 60 and a client reports position 300 with `play_id` 1
- **THEN** play 1's furthest position becomes 300

#### Scenario: Seeking back
- **WHEN** play 1 has a furthest position of 300 and a client reports position 120 with `play_id` 1
- **THEN** play 1's furthest position stays 300

#### Scenario: Watched through the play
- **WHEN** an unwatched video's report with `play_id` 1 reaches 90% of its duration
- **THEN** the daemon responds with `watched: true` and play 1 counts as watched through playback

#### Scenario: Stale report
- **WHEN** a stale report names `play_id` 1
- **THEN** play 1 is unchanged

#### Scenario: Unknown play
- **WHEN** a client reports progress with a `play_id` that names no play
- **THEN** the daemon responds as it would without `play_id` and records no play

### Requirement: Signal Retention
When a new home visit starts, the daemon SHALL delete the visits started, the impressions recorded and the plays started more than 180 days earlier.

#### Scenario: Old signals pruned
- **WHEN** a visit, an impression and a play are 181 days old and a new visit starts
- **THEN** all three are deleted

#### Scenario: Recent signals kept
- **WHEN** a visit, an impression and a play are 179 days old and a new visit starts
- **THEN** all three are kept

#### Scenario: Continuing a visit prunes nothing
- **WHEN** a visit is 181 days old and a client continues the latest visit
- **THEN** nothing is deleted
