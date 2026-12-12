## MODIFIED Requirements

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
