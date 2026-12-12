## ADDED Requirements

### Requirement: Tagging Lane
Video taggings (`tag_video`) SHALL run in a tagging lane of their own, with a concurrency of 1, so a tagging backlog delays neither summaries nor any other lane. The tagging backfill (`backfill_tags`) SHALL run in the light lane. A `tag_video` task SHALL be about its video: it SHALL NOT run alongside another task of that video nor be scheduled twice while one is pending or running.

#### Scenario: Backfill does not delay summaries
- **WHEN** 500 taggings are queued, one is running, and a video summary becomes eligible
- **THEN** the summary starts without waiting for any tagging to finish

#### Scenario: One tagging at a time
- **WHEN** two taggings of different videos are eligible
- **THEN** one runs, and the other starts after it finishes

#### Scenario: No duplicate tagging
- **WHEN** a video's tagging is pending and a sync schedules it again
- **THEN** one `tag_video` task for the video stays queued
