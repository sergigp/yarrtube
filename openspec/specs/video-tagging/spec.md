# video-tagging Specification

## Purpose
Tags each video with a mood (what it is good for: listening, focusing, light entertainment) and a few topics, with one small AI call per video, so the home can offer mood rows and learn which topics of a source the owner watches.

## Requirements

### Requirement: Tagging Availability
Tagging SHALL be available while `ai_enabled` and `tagging_enabled` are both on, with a connection to the saved provider (an Ollama URL saved for Ollama). It SHALL NOT depend on any source's summaries or categorization switches. While unavailable, no video SHALL be tagged and a queued tagging SHALL end without changing the video.

#### Scenario: AI and tagging on
- **WHEN** `ai_enabled` and `tagging_enabled` are on, Ollama is the provider with a URL saved, and a channel has summaries and categorization off
- **THEN** the channel's videos are tagged

#### Scenario: Tagging off
- **WHEN** `ai_enabled` is on and `tagging_enabled` is off
- **THEN** no video is tagged

#### Scenario: AI off
- **WHEN** `ai_enabled` is off and `tagging_enabled` is on
- **THEN** no video is tagged

#### Scenario: Turned off while queued
- **WHEN** a video's tagging is queued and `tagging_enabled` is turned off before it runs
- **THEN** the run makes no call and the video's tagging stays Pending

### Requirement: Videos That Get Tagged
A video SHALL be tagged when tagging is available, it is downloaded, it is not Discarded or Unavailable, its tagging is Pending (or Retrying and due), its source is a channel or a playlist not excluded from home, and it is unwatched or was published in the past 90 days (its sync time standing in for an unknown publish date). Every other video SHALL keep its tagging Pending and SHALL NOT be scheduled.

#### Scenario: New download
- **WHEN** a video of a tracked channel finishes downloading with tagging available
- **THEN** its next video sync schedules its tagging

#### Scenario: Not downloaded
- **WHEN** a video's download is Pending
- **THEN** its tagging is not scheduled

#### Scenario: Playlist excluded from home
- **WHEN** a video's only source is a playlist excluded from home
- **THEN** its tagging is not scheduled

#### Scenario: Old watched video
- **WHEN** a watched video was published 120 days ago
- **THEN** its tagging is not scheduled

#### Scenario: Recent watched video
- **WHEN** a watched video was published 30 days ago and its tagging is Pending
- **THEN** its tagging is scheduled

#### Scenario: Old unwatched video
- **WHEN** an unwatched downloaded video was published 2 years ago and its tagging is Pending
- **THEN** its tagging is scheduled

#### Scenario: Already tagged
- **WHEN** a video's tagging is Done
- **THEN** no sync schedules it again

### Requirement: Tagging Never Runs From The Home
Loading the home SHALL NOT make any AI call nor schedule any tagging. Tagging SHALL only be scheduled by the video sync and the tagging backfill.

#### Scenario: Home loaded with untagged videos
- **WHEN** a client requests the home while 20 eligible videos are untagged
- **THEN** no AI call is made and no tagging task is scheduled

### Requirement: Tagging Call
Each tagging SHALL be one call to the saved provider's tagging model. The call SHALL send the video's title, its source's name, its duration in minutes, its chapters, the first 1,500 characters of its YouTube description, its genre, its first 15 YouTube tags, its summary when one is stored, how many of its source's tagged videos have each mood, and up to 150 topics already in use, most used first. A video without a summary, description, chapters or tags SHALL still be tagged from what it has. The answer SHALL be a JSON object with `mood` and `topics`.

#### Scenario: Video with a summary
- **WHEN** a video with a stored summary, chapters and YouTube tags is tagged
- **THEN** the call holds its title, channel name, duration, chapters, description, genre, tags and summary

#### Scenario: Video without a summary
- **WHEN** a video of a channel with summaries off is tagged
- **THEN** the call holds its title, channel name, duration and description, holds no summary, and the video is tagged from its answer

#### Scenario: Source's earlier moods
- **WHEN** a channel has 8 videos tagged `listen` and 2 tagged `focus` and its next video is tagged
- **THEN** the call says the channel's tagged videos are 8 `listen` and 2 `focus`

#### Scenario: Topics in use offered
- **WHEN** `chess` is used by 12 videos and `cooking` by 3, and a video is tagged
- **THEN** the call lists `chess` before `cooking` and asks the model to reuse a listed topic when one fits

#### Scenario: Long vocabulary
- **WHEN** 400 topics are in use
- **THEN** the call lists only the 150 most used

#### Scenario: Ollama call
- **WHEN** Ollama is the provider and `tagging_model` is `qwen3:4b` with `tagging_context_length` `8192`
- **THEN** the call uses `qwen3:4b` with a context length of 8192, temperature 0, without thinking, bound to the answer's JSON schema

#### Scenario: Anthropic call
- **WHEN** Anthropic is the provider with `anthropic_tagging_model` `claude-haiku-5-5` and effort `low`
- **THEN** the call uses `claude-haiku-5-5` with effort `low`

### Requirement: Tagging Answer
A usable answer SHALL have `mood` among `listen` (fine with audio only), `focus` (dense, needs attention), `light` (casual entertainment) and `unsure`, and `topics` as a list of strings. Each topic SHALL be normalized (see "Topic Normalization"); empty and repeated topics SHALL be dropped and only the first 3 kept. An answer that is not such JSON, a refusal, or a call stopped at the output limit SHALL be a failed attempt under `video-retries`.

#### Scenario: Usable answer
- **WHEN** the model answers `{"mood": "listen", "topics": ["Chess", "world championship"]}`
- **THEN** the video is tagged `listen` with topics `chess` and `world-championship`

#### Scenario: Unsure mood
- **WHEN** the model answers `{"mood": "unsure", "topics": ["chess"]}`
- **THEN** the video is tagged with no mood and the topic `chess`, and its tagging is Done

#### Scenario: Too many topics
- **WHEN** the model answers 5 topics
- **THEN** the video keeps the first 3 distinct ones

#### Scenario: No topics
- **WHEN** the model answers `{"mood": "focus", "topics": []}`
- **THEN** the video is tagged `focus` with no topics

#### Scenario: Unknown mood
- **WHEN** the model answers `{"mood": "sleepy", "topics": ["chess"]}`
- **THEN** the run is a failed attempt and the video's tagging is Retrying with one failed attempt

#### Scenario: Not JSON
- **WHEN** the model answers `It is a chess video.`
- **THEN** the run is a failed attempt and nothing is stored

#### Scenario: Reasoning before the answer
- **WHEN** the model's answer is reasoning ending in `</think>` followed by a usable JSON object
- **THEN** the JSON after the last `</think>` is used

### Requirement: Topic Normalization
A topic SHALL be lowercased, every run of characters that are not letters or digits SHALL become one hyphen, and leading and trailing hyphens SHALL be removed; one longer than 40 characters SHALL be dropped. A normalized topic SHALL become a topic already in use when both are the same once hyphens are removed and a final `s` is dropped.

#### Scenario: Case and spaces
- **WHEN** the model answers the topic `  World Championship!`
- **THEN** it is stored as `world-championship`

#### Scenario: Plural of a topic in use
- **WHEN** `chess-tournament` is in use and the model answers `Chess tournaments`
- **THEN** it is stored as `chess-tournament`

#### Scenario: Joined form of a topic in use
- **WHEN** `world-championship` is in use and the model answers `worldchampionship`
- **THEN** it is stored as `world-championship`

#### Scenario: New topic
- **WHEN** no topic like it is in use and the model answers `sourdough`
- **THEN** it is stored as `sourdough`

#### Scenario: Too long
- **WHEN** the model answers a topic of 60 characters
- **THEN** that topic is dropped

### Requirement: Stored Tags
A usable answer SHALL replace the video's tags with its mood (none when `unsure`), its topics, the model that answered, the author `AI` and the time, and SHALL make the video's tagging Done. Tags SHALL be deleted with their video. Topics SHALL NOT be shown anywhere in the web UI.

#### Scenario: Tags recorded
- **WHEN** `claude-haiku-5-5` tags a video `focus` with `chess` at 10:00
- **THEN** the video's tags are `focus`, `chess`, model `claude-haiku-5-5`, author `AI`, at 10:00

#### Scenario: Video deleted
- **WHEN** a tagged video is deleted
- **THEN** its tags are gone

### Requirement: Tagging Failures
A failed tagging attempt SHALL follow `video-retries`: Retrying with backoff, Failed after 11 consecutive failed attempts. An unavailable provider SHALL make the tagging wait 6 hours without spending an attempt, as in "Waiting For Ollama". A server fault or failed server check SHALL be a failed attempt.

#### Scenario: Ollama unreachable
- **WHEN** a Pending tagging runs at 10:00 while nothing answers at the Ollama URL
- **THEN** the tagging stays Pending with no failed attempts and its task runs again at 16:00

#### Scenario: Server fault
- **WHEN** the tagging call fails with a server error
- **THEN** the tagging is Retrying with one failed attempt, due 10 minutes later

#### Scenario: Eleventh failure
- **WHEN** a tagging Retrying with 10 failed attempts fails again
- **THEN** it is Failed

### Requirement: Tagging Settings Change Retries Failed Taggings
Changing the provider, the Ollama URL, `tagging_model`, `tagging_context_length`, `anthropic_tagging_model` or `anthropic_tagging_effort` SHALL put every Failed tagging back to Pending with no failed attempts. Turning `tagging_enabled` on or off SHALL NOT.

#### Scenario: Model changed after failures
- **WHEN** a video's tagging is Failed and a client changes `anthropic_tagging_model`
- **THEN** the video's tagging is Pending with no failed attempts

#### Scenario: Only turned on
- **WHEN** a video's tagging is Failed and a client turns `tagging_enabled` on
- **THEN** the video's tagging stays Failed

### Requirement: Tagging Backfill
A `backfill_tags` task SHALL schedule the tagging of every video that should be tagged (see "Videos That Get Tagged") and whose tagging is Pending, at most once per video, and log one line counting the eligible, queued, already tagged and skipped (watched and published more than 90 days ago) videos. It SHALL be scheduled when a preferences save makes tagging available, and at daemon start while tagging is available. It SHALL do nothing but log while tagging is unavailable.

#### Scenario: Turning tagging on
- **WHEN** AI is on and a client turns `tagging_enabled` on, with 40 downloaded unwatched videos, 10 watched videos published in the past 90 days and 25 watched videos published earlier, none tagged
- **THEN** a `backfill_tags` task is scheduled, and when it runs 50 taggings are queued and its log line counts 50 eligible, 50 queued, 0 already tagged and 25 skipped

#### Scenario: Daemon start with tags done
- **WHEN** the daemon starts with tagging available and every eligible video tagged
- **THEN** `backfill_tags` runs, queues nothing and logs 0 queued

#### Scenario: Already queued
- **WHEN** `backfill_tags` runs while one eligible video's tagging is already queued
- **THEN** that video's tagging is not queued twice

#### Scenario: Shown in the tasks list
- **WHEN** a `backfill_tags` task is pending
- **THEN** `GET /api/tasks` lists it with `task_type` `backfill_tags`

#### Scenario: AI off at start
- **WHEN** the daemon starts with AI off
- **THEN** no `backfill_tags` task is scheduled

### Requirement: Tagging Log
Each tagging run SHALL log, for its video, the model, the input and output tokens, the stored mood and topics, and how long the call took; a failed attempt SHALL log its reason.

#### Scenario: Tagged
- **WHEN** a video is tagged `listen` with `chess`
- **THEN** a log line names the video, the model, the tokens, `listen` and `chess`
