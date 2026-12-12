# home-ranking Specification

## Purpose
Ranks home videos by the owner's inferred interest: how much of each source they really watch, which videos they keep ignoring or abandoned, and how fresh a video is, and picks the "New for you" row with one wildcard and a reason per card. Deterministic, no AI.

## Requirements

### Requirement: Real Watches
A video SHALL count as really watched when it became watched through playback (a progress report reaching 90%) or was marked watched on its own, or when its saved position reached 50% of its known duration. A video marked watched by marking its channel, playlist or category watched, or by Plex watch sync, SHALL NOT count as really watched.

#### Scenario: Watched through playback
- **WHEN** a progress report makes a video watched
- **THEN** it counts as really watched

#### Scenario: Marked watched on its own
- **WHEN** a client marks a single video watched
- **THEN** it counts as really watched

#### Scenario: Half watched
- **WHEN** an unwatched 20-minute video has a saved position of 10 minutes
- **THEN** it counts as really watched

#### Scenario: Bulk mark
- **WHEN** a client marks a channel watched
- **THEN** none of the videos it marked counts as really watched

#### Scenario: Plex sync
- **WHEN** Plex watch sync marks a video watched
- **THEN** it does not count as really watched

#### Scenario: Unwatched again
- **WHEN** a video watched through playback becomes unwatched again by a rewatch report
- **THEN** it counts as really watched only if its saved position reaches 50%

### Requirement: Watches Recorded Before Their Kind Was Known
A video watched before the daemon recorded how videos became watched SHALL count as really watched, unless at least 3 YouTube videos, itself included, have a watched time within 5 seconds of its own: those count as a bulk mark.

#### Scenario: A lone old watch
- **WHEN** an old watched video has no other video watched within 5 seconds of it
- **THEN** it counts as really watched

#### Scenario: An old bulk mark
- **WHEN** 12 old watched videos of a channel share a watched time within 2 seconds
- **THEN** none of them counts as really watched

#### Scenario: Two close watches
- **WHEN** exactly 2 old watched videos have watched times 3 seconds apart
- **THEN** both count as really watched

#### Scenario: Copies of one YouTube video
- **WHEN** an old watched video has a channel copy and a playlist copy with the same watched time, and no other video is watched within 5 seconds
- **THEN** it counts as really watched

### Requirement: Source Affinity
Each channel and playlist SHALL have an affinity between 0 and 1, from its evaluated videos: of its downloaded videos published in the past 90 days, leaving out unwatched ones published less than 48 hours ago, the 20 most recently published. Each weighs half as much every 30 days of age. Affinity is `(Σ weight × credit + 0.2) / (Σ weight + 1)`, clamped to 0..1 (see "Affinity Credits").

#### Scenario: A source the owner keeps up with
- **WHEN** a channel's 10 evaluated videos, all published in the past 2 weeks, are 8 really watched within a day of publication and 2 unwatched
- **THEN** its affinity is above 0.6

#### Scenario: A source the owner rarely watches
- **WHEN** a channel's 10 evaluated videos, all published in the past 2 weeks, are 1 really watched and 9 unwatched
- **THEN** its affinity is below 0.2

#### Scenario: A source with nothing to evaluate
- **WHEN** a channel has no evaluated video
- **THEN** its affinity is 0.2

#### Scenario: Fresh unwatched videos are not held against a source
- **WHEN** a channel with 5 really watched evaluated videos publishes 3 videos in the past 24 hours that are unwatched
- **THEN** its affinity is the same as before they were published

#### Scenario: Interest fades
- **WHEN** a channel whose 10 videos published 6 to 10 weeks ago were all really watched publishes 10 more over the past 3 weeks, older than 48 hours and left unwatched
- **THEN** its affinity is below 0.35

#### Scenario: Interest recovers
- **WHEN** the owner then really watches that channel's next 5 videos, each within a day of publication
- **THEN** its affinity rises above 0.35 again

#### Scenario: Old videos are not evaluated
- **WHEN** a channel's only video was published 100 days ago and really watched
- **THEN** it is not evaluated and the channel's affinity is 0.2

### Requirement: Affinity Credits
An evaluated video SHALL credit its source's affinity: 0.8 plus up to 0.2 for speed when really watched (the full 0.2 when watched within 24 hours of publication, falling linearly to 0 at 7 days), plus 0.5 when it is a favorite; −0.25 when abandoned; 0 otherwise. Each video of the source discarded in the past 90 days SHALL also count, weighed by the age of its discard, with credit −0.25.

#### Scenario: Watched fast
- **WHEN** a source's only evaluated video was really watched 10 hours after publication
- **THEN** its affinity is `(w × 1.0 + 0.2) / (w + 1)` for that video's weight `w`

#### Scenario: Watched late
- **WHEN** a source's only evaluated video was really watched 8 days after publication
- **THEN** its credit is 0.8

#### Scenario: Favorite raises affinity
- **WHEN** two sources have the same evaluated videos and one of them has one of its really watched videos favorited
- **THEN** that source has the higher affinity

#### Scenario: Discard lowers affinity
- **WHEN** two sources have the same evaluated videos and one of them had a video discarded yesterday
- **THEN** that source has the lower affinity

#### Scenario: Abandonment lowers affinity
- **WHEN** two sources have the same evaluated videos except that one unwatched video of one of them is abandoned
- **THEN** that source has the lower affinity

### Requirement: Watched Share
Each source's watched share SHALL be the share of its evaluated videos that are really watched, unweighted, rounded to 2 decimals, and 0 with no evaluated video. A source SHALL count as never watched when none of its evaluated videos is really watched.

#### Scenario: Share of evaluated videos
- **WHEN** a channel has 10 evaluated videos and 7 are really watched
- **THEN** its watched share is 0.7

#### Scenario: Never watched
- **WHEN** none of a channel's evaluated videos is really watched
- **THEN** the channel counts as never watched

### Requirement: Video Fatigue
A video's ignored visits SHALL be the number of home visits of the past 30 days that recorded an impression of its YouTube video after it was last played (any impression, when never played). From 8 ignored visits on, the video SHALL be fatigued out. Playing a video SHALL reset its ignored visits.

#### Scenario: Ignored in several visits
- **WHEN** a never played video has impressions in 3 visits
- **THEN** it has 3 ignored visits

#### Scenario: Counted per visit
- **WHEN** a video has one impression in each of 2 visits
- **THEN** it has 2 ignored visits

#### Scenario: Fatigued out
- **WHEN** a never played video has impressions in 8 visits of the past 30 days
- **THEN** it is fatigued out

#### Scenario: Playing resets fatigue
- **WHEN** a video with impressions in 8 visits is played after the last of them
- **THEN** it has 0 ignored visits and is not fatigued out

#### Scenario: Old impressions forgotten
- **WHEN** a never played video's impressions are all from more than 30 days ago
- **THEN** it has 0 ignored visits

### Requirement: Abandoned Videos
A video SHALL be abandoned when it is unwatched, has a known duration, was last played more than 3 days ago and has a saved position of at most 10% of its duration.

#### Scenario: Dropped early
- **WHEN** an unwatched 20-minute video was last played 4 days ago at 2 minutes
- **THEN** it is abandoned

#### Scenario: Recently dropped
- **WHEN** an unwatched 20-minute video was last played 2 days ago at 2 minutes
- **THEN** it is not abandoned

#### Scenario: Played further
- **WHEN** an unwatched 20-minute video was last played 4 days ago at 3 minutes
- **THEN** it is not abandoned

#### Scenario: Never played
- **WHEN** an unwatched video has never been played
- **THEN** it is not abandoned

#### Scenario: Unknown duration
- **WHEN** an unwatched video with no known duration was last played 4 days ago at 10 seconds
- **THEN** it is not abandoned

### Requirement: Home Ranking Score
A home video's score SHALL be its video affinity (see "Video Affinity") × its freshness × its fatigue factor: freshness halves every 72 hours since publication (since sync when the publish date is unknown), and the fatigue factor is `1 − ignored visits / 8`. Its source is the one its card shows. Rows ranked by score SHALL order highest first, ties newest sync first.

#### Scenario: Affinity outweighs a few hours
- **WHEN** a video of a source with affinity 0.7 was published 20 hours ago and one of a source with affinity 0.2 was published 1 hour ago
- **THEN** the first ranks above the second

#### Scenario: Ignored video sinks
- **WHEN** two videos of one source were published at the same time and one has 4 ignored visits
- **THEN** that one ranks below the other

#### Scenario: Equal scores
- **WHEN** two videos have the same score
- **THEN** the more recently synced one ranks first

#### Scenario: A topic of a channel the owner follows
- **WHEN** GothamChess's 20 evaluated videos of the past 30 days are 8 tagged `chess` and `world-championship`, 7 of them really watched, and 12 tagged `chess` and `openings`, 1 of them really watched, and he publishes a `world-championship` video and an `openings` video at the same time
- **THEN** the `world-championship` video's affinity is above 0.6, the `openings` video's below 0.2, and the first ranks above the second

### Requirement: New For You
"New for you" SHALL hold up to 7 picks, best score first: downloaded, unwatched videos with no started position, published in the past 7 days, not fatigued out nor abandoned, from a source with affinity of at least 0.35. Its wildcard, when it has one, SHALL come on top of them.

#### Scenario: Fresh video from a followed source comes first
- **WHEN** a channel with affinity 0.7 published a video 18 hours ago and other followed sources, each with affinity at most 0.5, published videos 2 to 3 days ago
- **THEN** that video is the first card of "New for you"

#### Scenario: Source not followed
- **WHEN** the only fresh videos come from sources with affinity below 0.35
- **THEN** "New for you" holds no pick

#### Scenario: Too old
- **WHEN** a video of a followed source was published 8 days ago
- **THEN** it is not in "New for you"

#### Scenario: Started video
- **WHEN** a fresh video of a followed source has a started position
- **THEN** it is not in "New for you"

#### Scenario: Fatigued out
- **WHEN** a fresh video of a followed source is fatigued out
- **THEN** it is not in "New for you"

#### Scenario: Bounded
- **WHEN** 12 videos qualify as picks
- **THEN** "New for you" holds the 7 with the best scores, plus its wildcard

### Requirement: New For You Wildcard
When "New for you" has at least 2 picks, it SHALL hold one wildcard at position 3, moving the third pick and those after it down: of the videos that qualify as picks except for their source's affinity, those whose source has affinity below 0.35 and is not never watched, best score first, the first 5 taken, the one at index (the latest visit's id mod their count), the first without a visit.

#### Scenario: Wildcard at position 3
- **WHEN** "New for you" has 4 picks and a wildcard candidate exists
- **THEN** the wildcard is its third card, and the picks are first, second, fourth and fifth

#### Scenario: Too few picks
- **WHEN** "New for you" has 1 pick
- **THEN** it holds no wildcard

#### Scenario: Never from a never-watched source
- **WHEN** the only fresh videos outside the picks come from sources the owner never watched
- **THEN** "New for you" holds no wildcard

#### Scenario: Rotates between visits
- **WHEN** there are 3 wildcard candidates and the latest visit is 4, then a new visit 5 starts
- **THEN** the wildcard is the second candidate, then the third

#### Scenario: Ignored wildcard gets fatigued
- **WHEN** a wildcard candidate is fatigued out
- **THEN** it is never the wildcard

### Requirement: New For You Reasons
Each "New for you" card SHALL carry a `reason`: `{ "kind": "wildcard" }` for the wildcard; `{ "kind": "high_affinity", "watched_share": <share> }` when its source's watched share is at least 0.6; `{ "kind": "fresh_from_followed" }` otherwise.

#### Scenario: High affinity
- **WHEN** a pick's source has a watched share of 0.8
- **THEN** its reason is `{ "kind": "high_affinity", "watched_share": 0.8 }`

#### Scenario: Followed source
- **WHEN** a pick's source has affinity 0.4 and a watched share of 0.5
- **THEN** its reason is `{ "kind": "fresh_from_followed" }`

#### Scenario: Wildcard
- **WHEN** a card is the wildcard
- **THEN** its reason is `{ "kind": "wildcard" }`

### Requirement: Topic Watched Share
For a source and a topic, the evaluated videos SHALL be the source's downloaded videos tagged with the topic, published in the past 90 days, leaving out unwatched ones published less than 48 hours ago, the 20 most recently published. Its watched share SHALL be `Σ weight × really watched / Σ weight`, each video weighing half as much every 30 days of age, and SHALL count only with at least 5 evaluated videos. A source's tagged watched share SHALL be the same over its evaluated videos (see "Source Affinity") that have tags.

#### Scenario: Pair with enough videos
- **WHEN** a channel has 6 evaluated videos tagged `world-championship`, all published 2 days ago, and 3 were really watched
- **THEN** the pair's watched share is 0.5 and it counts

#### Scenario: Too few videos
- **WHEN** a channel has 4 evaluated videos tagged `sourdough`
- **THEN** the pair does not count

#### Scenario: Newer videos count more
- **WHEN** a pair's 5 evaluated videos are an unwatched one published 60 days ago and 4 really watched ones published 2 days ago
- **THEN** its watched share is above 0.8

### Requirement: Video Affinity
A video's affinity SHALL be its source's affinity plus its most telling topic's watched share minus its source's tagged watched share, clamped to 0..1. Its most telling topic SHALL be, of its topics whose pair with its source counts, the one whose watched share differs most from the source's tagged watched share, the higher share on a tie. A video with no such topic SHALL have its source's affinity.

#### Scenario: Generic topic tells nothing
- **WHEN** every evaluated video of a channel is tagged `chess` and a new video is tagged only `chess`
- **THEN** its affinity is its channel's affinity

#### Scenario: Topic watched more than the channel
- **WHEN** a channel has affinity 0.35 and a tagged watched share of 0.4, and a video's only counting topic has a watched share of 0.9
- **THEN** the video's affinity is 0.85

#### Scenario: Topic watched less than the channel
- **WHEN** a channel has affinity 0.35 and a tagged watched share of 0.4, and a video's topics `chess` (share 0.4) and `openings` (share 0.1) both count
- **THEN** its most telling topic is `openings` and its affinity is 0.05

#### Scenario: Untagged video
- **WHEN** a video has no tags
- **THEN** its affinity is its source's affinity

#### Scenario: AI off
- **WHEN** AI or tagging is off
- **THEN** every video's affinity is its source's affinity, whatever tags are stored
