# home-moods Specification

## Purpose
Offers two home rows by mood, "Just listen" and "Focus", built from the videos' AI tags and ranked like the rest of the home, replacing the category and quick-watch sections once enough videos are tagged.

## Requirements

### Requirement: Mood Rows
While tagging is available (see `video-tagging`) and `home_show_moods` is on, the home SHALL hold `listen` and `focus`, up to 6 videos each, from its candidates: downloaded, unwatched videos not shown in "New for you" or "Continue watching", neither fatigued out nor abandoned, once per YouTube video (the channel copy when there is one). Each row SHALL hold the candidates of its mood, ordered by `home-ranking`'s "Home Ranking Score". `light` and moodless videos SHALL be in neither.

#### Scenario: Listening videos
- **WHEN** 4 candidates are tagged `listen` and 3 `focus`
- **THEN** `listen` holds the 4, `focus` the 3, each in ranking order

#### Scenario: Light videos
- **WHEN** a candidate is tagged `light`
- **THEN** it is in neither row

#### Scenario: Watched video
- **WHEN** a watched video is tagged `listen`
- **THEN** it is in neither row

#### Scenario: Already in continue watching
- **WHEN** a video tagged `focus` is shown in "Continue watching"
- **THEN** it is not in `focus`

#### Scenario: Fatigued out
- **WHEN** a candidate tagged `listen` is fatigued out
- **THEN** it is not in `listen`

#### Scenario: Bounded
- **WHEN** 10 candidates are tagged `listen`
- **THEN** `listen` holds the 6 best ranked

#### Scenario: Topic interest ranks first
- **WHEN** two `listen` candidates of one channel were published at the same time and only the first's topic is one the owner watches most of
- **THEN** the first comes before the second in `listen`

### Requirement: Mood Of An Untagged Video
A candidate without a mood of its own (not tagged yet, tagging Failed, or tagged `unsure`) SHALL take its source's dominant mood: the mood of at least 70% of the source's videos tagged with a mood, when there are at least 5 of them. Otherwise it SHALL have no mood.

#### Scenario: Source mostly listen
- **WHEN** a channel has 9 videos tagged `listen` and 1 `focus`, and its new video is not tagged yet
- **THEN** the new video is a `listen` candidate

#### Scenario: Mixed source
- **WHEN** a channel has 5 videos tagged `listen` and 5 `focus`, and its new video is not tagged yet
- **THEN** the new video has no mood

#### Scenario: Too few tagged
- **WHEN** a channel has 4 videos, all tagged `listen`, and its new video is tagged `unsure`
- **THEN** the new video has no mood

### Requirement: Mood Rows Need Tagged Videos
A mood row SHALL hold videos only when at least 3 of its candidates have that mood of their own; otherwise it SHALL be empty.

#### Scenario: Backfill under way
- **WHEN** 2 candidates are tagged `listen` and 6 untagged videos of a mostly `listen` channel are candidates
- **THEN** `listen` is empty

#### Scenario: Enough tagged
- **WHEN** 3 candidates are tagged `listen` and 2 untagged ones take `listen` from their channel
- **THEN** `listen` holds the 5

### Requirement: Mood Rows Replace Categories And Quick Watches
While `listen` or `focus` holds a video, the home SHALL hold no category sections and no "Quick watches". While both are empty, those sections SHALL be as when tagging is unavailable. "Latest videos" SHALL keep its own rules in both cases.

#### Scenario: One mood row shows
- **WHEN** `focus` holds 4 videos, `listen` is empty and "Chess" has pending videos
- **THEN** the home holds no category sections and no "Quick watches"

#### Scenario: No mood row shows
- **WHEN** both mood rows are empty because too few videos are tagged
- **THEN** the category sections and "Quick watches" are listed as before

#### Scenario: Latest videos
- **WHEN** mood rows show
- **THEN** "Latest videos" holds the newest videos not shown in another section, newest sync first

### Requirement: Mood Rows Off
While AI is off, `tagging_enabled` is off or `home_show_moods` is off, `listen` and `focus` SHALL be empty and every other section SHALL be the same as without this capability.

#### Scenario: AI off
- **WHEN** AI is off and videos have tags from when it was on
- **THEN** `listen` and `focus` are empty, and the other sections are as if no video had tags

#### Scenario: Moods turned off
- **WHEN** `home_show_moods` is off with 6 videos tagged `listen`
- **THEN** `listen` is empty and the category sections and "Quick watches" are listed

### Requirement: Mood Card Reasons
Each mood row card SHALL carry a `reason`: `{ "kind": "topic_affinity" }` when its most telling topic raises its affinity by at least 0.2 (see `home-ranking`'s "Video Affinity"); otherwise `{ "kind": "high_affinity", "watched_share": <share> }` when its source's watched share is at least 0.6; otherwise `{ "kind": "mood" }`.

#### Scenario: Topic the owner follows
- **WHEN** a `listen` card's video affinity is 0.3 above its channel's because of its topic
- **THEN** its reason is `{ "kind": "topic_affinity" }`

#### Scenario: Source watched a lot
- **WHEN** a `focus` card has no telling topic and its channel's watched share is 0.8
- **THEN** its reason is `{ "kind": "high_affinity", "watched_share": 0.8 }`

#### Scenario: Plain mood
- **WHEN** a `listen` card has no telling topic and its channel's watched share is 0.3
- **THEN** its reason is `{ "kind": "mood" }`
