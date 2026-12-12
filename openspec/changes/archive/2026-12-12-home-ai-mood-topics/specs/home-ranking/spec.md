## MODIFIED Requirements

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

## ADDED Requirements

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
