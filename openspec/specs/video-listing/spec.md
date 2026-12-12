# video-listing Specification

## Purpose

Provides an HTTP endpoint to list the videos belonging to a single tracked playlist, so a playlist's contents can be browsed.

## Requirements

### Requirement: List Videos For A Playlist
The system SHALL provide an HTTP endpoint that, given a tracked playlist's ID, returns every video recorded for that playlist except those whose download is Unavailable (excluded) or Discarded (see `video-discard`), including each video's ID, title, status, quality (when downloaded), filename (when downloaded), thumbnail filename (when present), duration in seconds (when present), whether it has been watched, and its saved playback position in seconds. The returned videos SHALL be ordered by their current position in the source YouTube playlist.

#### Scenario: Playlist has videos
- **WHEN** a client requests the videos of a tracked playlist that has one or more recorded videos
- **THEN** the daemon responds with HTTP status 200 and a list containing each of those videos

#### Scenario: Playlist has no videos
- **WHEN** a client requests the videos of a tracked playlist that has no recorded videos
- **THEN** the daemon responds with HTTP status 200 and an empty list

#### Scenario: Playlist does not exist
- **WHEN** a client requests the videos of a playlist ID that is not currently tracked
- **THEN** the daemon responds with HTTP status 400 and does not return a list

#### Scenario: YouTube-linked playlist's videos are ordered by playlist position
- **WHEN** a client requests the videos of a YouTube-linked playlist
- **THEN** the daemon returns them ordered by their position in the source YouTube playlist, matching the order they appear in on YouTube

#### Scenario: Playlist videos include their watch state
- **WHEN** a client requests the videos of a tracked playlist that has a watched video and a partly watched video
- **THEN** each returned video reports whether it has been watched and its saved playback position

#### Scenario: Excluded videos are omitted
- **WHEN** a client requests the videos of a tracked playlist that has an excluded video alongside other videos
- **THEN** the returned list contains the other videos and does not contain the excluded one

#### Scenario: Discarded videos are omitted
- **WHEN** a client requests the videos of a tracked playlist that has a Discarded video alongside other videos
- **THEN** the returned list contains the other videos and does not contain the Discarded one

### Requirement: List Videos For A Channel
The system SHALL provide an HTTP endpoint that, given a tracked channel's handle, returns every video recorded for that channel except those whose download is Unavailable (excluded) or Discarded (see `video-discard`), including each video's ID, title, status, quality (when downloaded), filename (when downloaded), thumbnail filename (when present), duration in seconds (when present), whether it has been watched, and its saved playback position in seconds, ordered by recency (most recently uploaded first).

#### Scenario: Channel has videos
- **WHEN** a client requests the videos of a tracked channel that has one or more recorded videos
- **THEN** the daemon responds with HTTP status 200 and a list containing each of those videos, ordered most recent first

#### Scenario: Channel has no videos
- **WHEN** a client requests the videos of a tracked channel that has no recorded videos
- **THEN** the daemon responds with HTTP status 200 and an empty list

#### Scenario: Channel does not exist
- **WHEN** a client requests the videos of a channel handle that is not currently tracked
- **THEN** the daemon responds with HTTP status 400 and does not return a list

#### Scenario: Channel videos include their watch state
- **WHEN** a client requests the videos of a tracked channel that has a watched video and a partly watched video
- **THEN** each returned video reports whether it has been watched and its saved playback position

#### Scenario: Excluded videos are omitted
- **WHEN** a client requests the videos of a tracked channel that has an excluded video alongside other videos
- **THEN** the returned list contains the other videos and does not contain the excluded one

#### Scenario: Discarded videos are omitted
- **WHEN** a client requests the videos of a tracked channel that has a Discarded video alongside other videos
- **THEN** the returned list contains the other videos and does not contain the Discarded one

### Requirement: Listed Videos Include Sync Time
The system SHALL include each video's recorded sync time in the responses that list the videos of a playlist and of a channel, and SHALL report it as absent for a video that has none.

#### Scenario: Downloaded video is listed
- **WHEN** a client lists the videos of a tracked playlist or channel that has a downloaded video
- **THEN** that video's entry includes its sync time

#### Scenario: Video without a sync time is listed
- **WHEN** a client lists the videos of a tracked playlist or channel that has a video with no recorded sync time
- **THEN** that video's entry reports its sync time as absent

### Requirement: Listed Videos Include Their Metadata
The system SHALL include each video's publish time and channel name, taken from its generated metadata, in the responses that list the videos of a playlist and of a channel. These responses SHALL NOT include the video's description. For a video whose metadata has not been generated, the system SHALL report both as absent.

#### Scenario: Video with generated metadata is listed
- **WHEN** a client lists the videos of a tracked playlist or channel that has a video with generated metadata
- **THEN** that video's entry includes its publish time and the name of the channel that published it, and no description

#### Scenario: Video without generated metadata is listed
- **WHEN** a client lists the videos of a tracked playlist or channel that has a video whose metadata has not been generated
- **THEN** that video's entry reports its publish time and channel name as absent, and every other field is still returned

### Requirement: List Home Videos Across Sources
The system SHALL provide an HTTP endpoint that returns, in one response, the downloaded videos of the home sections across every tracked channel and every tracked playlist not excluded from home, so that a YouTube video appears in at most one section.

A playlist excluded from home SHALL NOT be the source of any video in any section. A video it tracks SHALL still appear when another source that is not excluded tracks it, through that source.

"New for you" SHALL come first, as described in `home-ranking`'s "New For You", "New For You Wildcard" and "New For You Reasons", under `new_for_you`, each video with its `reason`.

"Continue watching" SHALL hold up to 3 videos the user has started and not finished recently:
- each is unwatched, with a saved playback position that counts as started (see `watch-state`'s "Started Playback Position"), was last played within the past 5 days, and is neither abandoned nor fatigued out (see `home-ranking`)
- ordered by last played time, most recent first

"Quick watches" SHALL hold up to 6 short videos:
- each is unwatched, with a recorded duration shorter than 15 minutes (900 seconds), neither abandoned nor fatigued out, and not shown under "New for you", "Continue watching" or any category section
- ordered by `home-ranking`'s "Home Ranking Score"

Category sections, described in "Home Category Sections", SHALL come after "Continue watching" and before "Quick watches".

In these sections, a YouTube video tracked by more than one source SHALL appear once, from a tracking channel when there is one.

"Latest videos" SHALL hold up to 18 videos that are not shown under "New for you", "Continue watching", any category section or "Quick watches", ordered by sync time, newest first, once per source that tracks them, whether or not they are abandoned or fatigued out.

Only the videos a section shows SHALL be left out of the sections after it.

Each returned video SHALL include:
- its ID and title
- its thumbnail filename and duration in seconds, when present
- whether it has been watched, its saved playback position in seconds, and whether it is in progress
- the source that tracks it: kind (`playlist` or `channel`), identifier, display name, storage path, and, for a channel source, that channel's avatar filename when present

#### Scenario: Each video in its own section
- **WHEN** one downloaded video is in progress, another is a quick watch and a third is neither
- **THEN** the daemon responds with HTTP status 200, and each video appears only in its own section

#### Scenario: Nothing downloaded
- **WHEN** no downloaded video is recorded
- **THEN** the daemon responds with HTTP status 200, four empty sections and no category sections

#### Scenario: A started short video counts as continue watching
- **WHEN** a video qualifies for both "Continue watching" and "Quick watches"
- **THEN** it appears under "Continue watching" only

#### Scenario: A video shown above is not repeated in latest videos
- **WHEN** a video appears under "New for you", "Continue watching", a category section or "Quick watches"
- **THEN** it does not appear under "Latest videos"

#### Scenario: A new for you video is not repeated below
- **WHEN** a short, fresh video of a followed source appears under "New for you"
- **THEN** it does not appear under "Quick watches" or any category section

#### Scenario: Sections are bounded
- **WHEN** more videos qualify for a section than it holds
- **THEN** "Continue watching" holds at most 3 videos, "Quick watches" at most 6, and "Latest videos" at most 18

#### Scenario: A video left out of a full section can appear further down
- **WHEN** a video qualifies for a section that is already full
- **THEN** it can appear in a later section it qualifies for

#### Scenario: Continue watching is ordered by last played time
- **WHEN** two videos qualify for "Continue watching", one last played 1 hour ago and one 3 days ago
- **THEN** the one played 1 hour ago comes first

#### Scenario: A video not played for over a week is not continued
- **WHEN** an unwatched, downloaded video with a saved position was last played more than 7 days ago
- **THEN** it does not appear under "Continue watching", and appears under "Latest videos" instead

#### Scenario: A video not played for over 5 days is not continued
- **WHEN** an unwatched, downloaded video with a started position was last played 6 days ago
- **THEN** it does not appear under "Continue watching", and appears under "Latest videos" instead

#### Scenario: A barely started video is not continued
- **WHEN** an unwatched video's saved position is 30 seconds or less
- **THEN** it does not appear under "Continue watching"

#### Scenario: A video sampled for a small share is not continued
- **WHEN** an unwatched 40-minute video played within the past 5 days has a saved position of 7 minutes (under 20%)
- **THEN** it does not appear under "Continue watching", and appears under "Latest videos" instead

#### Scenario: A video played for 20% is continued
- **WHEN** an unwatched 40-minute video played within the past 5 days has a saved position of 8 minutes
- **THEN** it appears under "Continue watching"

#### Scenario: A long video played for 10 minutes is continued
- **WHEN** an unwatched 2-hour video played within the past 5 days has a saved position of 10 minutes
- **THEN** it appears under "Continue watching"

#### Scenario: A video with no known duration is continued past 30 seconds
- **WHEN** an unwatched video with no recorded duration, played within the past 5 days, has a saved position of 31 seconds
- **THEN** it appears under "Continue watching"

#### Scenario: A watched or never played video is not continued
- **WHEN** a video is watched, or has no last played time
- **THEN** it does not appear under "Continue watching"

#### Scenario: An abandoned long video is not continued
- **WHEN** an unwatched 3-hour video was last played 4 days ago at 12 minutes
- **THEN** it does not appear under "Continue watching", and appears under "Latest videos" instead

#### Scenario: A fatigued-out video is not continued
- **WHEN** a video that qualifies for "Continue watching" is fatigued out
- **THEN** it does not appear under "Continue watching", and appears under "Latest videos" instead

#### Scenario: Quick watches are ordered by score
- **WHEN** two short, unwatched videos of the same age come from sources with affinity 0.7 and 0.2
- **THEN** the one from the source with affinity 0.7 comes first under "Quick watches"

#### Scenario: Quick watches are ordered by sync time
- **WHEN** two short, unwatched videos have the same score and were synced at different times
- **THEN** the more recently synced one comes first under "Quick watches"

#### Scenario: Fatigued-out and abandoned videos are not quick watches
- **WHEN** a short, unwatched video is fatigued out or abandoned
- **THEN** it does not appear under "Quick watches", and appears under "Latest videos" instead

#### Scenario: A video of 15 minutes or longer is not a quick watch
- **WHEN** an unwatched video lasts 900 seconds or more
- **THEN** it does not appear under "Quick watches"

#### Scenario: A video without a recorded duration is not a quick watch
- **WHEN** an unwatched video has no recorded duration
- **THEN** it does not appear under "Quick watches"

#### Scenario: A watched short video is not a quick watch
- **WHEN** a short video is watched
- **THEN** it does not appear under "Quick watches"

#### Scenario: Non-downloaded videos are excluded
- **WHEN** a video has not finished downloading
- **THEN** it appears in no section

#### Scenario: A video tracked by two sources appears once above latest videos
- **WHEN** a video that qualifies for "New for you", "Continue watching" or "Quick watches" is tracked by both a channel and a playlist
- **THEN** it appears once, from the channel

#### Scenario: Latest videos lists a video once per source
- **WHEN** a video under "Latest videos" is tracked by two different sources
- **THEN** it appears once per source that tracks it

#### Scenario: Latest videos are ordered by sync time
- **WHEN** videos under "Latest videos" were synced at different times
- **THEN** they are ordered newest first, whatever their score or fatigue

#### Scenario: Card fields
- **WHEN** a video is returned in any section
- **THEN** it includes its ID, title, thumbnail filename and duration when present, whether it has been watched, its saved playback position, whether it is in progress, and its source's kind, identifier, name and storage path

#### Scenario: Channel source includes the channel's avatar filename
- **WHEN** a returned video's source is a channel that has a recorded avatar filename
- **THEN** the source includes that avatar filename

#### Scenario: Playlist source has no avatar filename
- **WHEN** a returned video's source is a playlist
- **THEN** the source's avatar filename is absent

#### Scenario: Videos of a playlist excluded from home are left out
- **WHEN** a downloaded video that would qualify for any section is tracked only by a playlist excluded from home
- **THEN** it appears in no section

#### Scenario: A video also tracked by a source shown on home still appears
- **WHEN** a downloaded video is tracked by a playlist excluded from home and by a channel or playlist that is not
- **THEN** it appears as usual, with the source that is not excluded as its source

#### Scenario: Excluded videos leave room for others
- **WHEN** a playlist excluded from home holds more recently synced videos than a playlist shown on home
- **THEN** "Latest videos" and "Quick watches" fill with the shown playlist's videos, as if the excluded playlist were not tracked

#### Scenario: Including a playlist in home again
- **WHEN** a playlist excluded from home is included in home again
- **THEN** its downloaded videos appear in the home sections they qualify for

#### Scenario: A video shown in a category section is not a quick watch
- **WHEN** a short, unwatched video is shown in a category section
- **THEN** it does not appear under "Quick watches"

### Requirement: Listed Videos Include Their Subtitle Language
The system SHALL include each video's subtitle language in the responses that list the videos of a playlist and of a channel. The language SHALL be the code its subtitle file is named with (the base code, e.g. `es` for an `es-US` track). The system SHALL report it as absent for a video whose subtitles are not fetched.

#### Scenario: Video with fetched subtitles is listed
- **WHEN** a client lists the videos of a tracked playlist or channel that has a video whose subtitles were fetched as `Season 2026/S2026E031501 - Title.en.srt`
- **THEN** that video's entry reports its subtitle language as `en`

#### Scenario: Video without fetched subtitles is listed
- **WHEN** a client lists the videos of a tracked playlist or channel that has a video whose subtitle state is Missing or Unavailable
- **THEN** that video's entry reports its subtitle language as absent, and every other field is still returned

### Requirement: List Videos For A Category
The system SHALL provide an HTTP endpoint that, given a category's identifier, returns the downloaded videos of all the category's members, each YouTube video once, ordered by publish time, newest first, with a video whose publish time is unknown ordered by its sync time (the time the video was recorded by the system) instead. When a YouTube video is tracked by more than one member, it SHALL be returned from a tracking channel when there is one. Playlists excluded from home SHALL still contribute their videos. Each returned video SHALL include every field a video has in the responses that list the videos of a playlist and of a channel, taken from the copy of the source it is returned from: its status, quality, file name, thumbnail, duration, watch state and position, record and sync times, publish time, channel name and subtitle language. Each SHALL also include the source that tracks it and its categories. When no category has the identifier, the endpoint SHALL respond with HTTP status 404.

#### Scenario: Videos across members
- **WHEN** the category "Chess" has a channel member with 2 downloaded videos and a playlist member with 1 downloaded video
- **THEN** the daemon responds with HTTP status 200 and the 3 videos, newest first, each with its source

#### Scenario: Newest published first
- **WHEN** a member of the category has a video published later but recorded earlier than another of its videos
- **THEN** the video published later is returned first

#### Scenario: Publish time unknown
- **WHEN** a member of the category has downloaded videos whose metadata has not been generated
- **THEN** they are ordered by sync time, newest first

#### Scenario: Playback fields included
- **WHEN** a member of the category has a downloaded video whose subtitles were fetched as `en`
- **THEN** its entry includes the status `DOWNLOADED`, its quality, its file name, its sync time and the subtitle language `en`, as the member's own video listing does

#### Scenario: Metadata included
- **WHEN** a member of the category has a downloaded video with generated metadata
- **THEN** its entry includes its publish time and the name of the channel that published it, and no description

#### Scenario: Metadata not yet generated
- **WHEN** a member of the category has a downloaded video whose metadata has not been generated
- **THEN** its entry reports its publish time and channel name as absent, and every other field is still returned

#### Scenario: A video tracked by two members
- **WHEN** a YouTube video is tracked by both a channel member and a playlist member of the category
- **THEN** it is returned once, from the channel

#### Scenario: Only downloaded videos
- **WHEN** a member of the category has videos that are pending, downloading, failed or excluded
- **THEN** those videos are not returned

#### Scenario: Playlist excluded from home
- **WHEN** a playlist member of the category is excluded from home
- **THEN** its downloaded videos are still returned

#### Scenario: Category without members
- **WHEN** the category has no members
- **THEN** the daemon responds with HTTP status 200 and no videos

#### Scenario: Unknown category
- **WHEN** a client lists the videos of a category identifier that does not exist
- **THEN** the daemon responds with HTTP status 404

### Requirement: Home And Category Videos Include Their Categories
Each video returned by the home endpoint and the category videos endpoint SHALL include the identifiers of the categories it belongs to, ordered by category name ignoring case, each once. A video SHALL belong to a category when any of the category's members has that YouTube video downloaded, whichever source the video is returned from. Members whose unwatched count is hidden or that are excluded from home SHALL still count. A video in no category SHALL include an empty list.

#### Scenario: Video in one category
- **WHEN** a home video comes from the channel "@Hikaru", a member of "Chess" only
- **THEN** its category identifiers are those of ["Chess"]

#### Scenario: Ordered by category name
- **WHEN** the source of a home video is a member of "Streams" and "chess"
- **THEN** its category identifiers are those of ["chess", "Streams"]

#### Scenario: Category reached through another source
- **WHEN** a YouTube video is returned from the channel "@Hikaru", a member of "Chess", and is also tracked by the playlist "PLbest", a member of "Highlights" and excluded from home
- **THEN** its category identifiers are those of ["Chess", "Highlights"]

#### Scenario: Category reached by two members once
- **WHEN** a YouTube video is tracked by two members of "Chess"
- **THEN** "Chess" appears once among its category identifiers

#### Scenario: No category
- **WHEN** a home video's YouTube video is tracked by no member of any category
- **THEN** its category identifiers are an empty list

#### Scenario: Category videos include their categories
- **WHEN** a video listed for the category "Chess" is also tracked by a member of "Streams"
- **THEN** its category identifiers are those of ["Chess", "Streams"]

### Requirement: Home Category Sections
The home endpoint SHALL return up to 3 category sections, each with the category's identifier, name and color and up to 6 of its pending videos: downloaded, unwatched videos from the home sources that belong to the category, are neither abandoned nor fatigued out, and are not shown under "New for you", "Continue watching" or an earlier category section, ordered by `home-ranking`'s "Home Ranking Score". A category with no such videos SHALL get no section.

#### Scenario: Category with pending videos
- **WHEN** "Chess" has 2 downloaded, unwatched videos with the same score and no other category has any
- **THEN** the response holds one category section for "Chess", with its identifier, name and color, listing both videos, the more recently synced first

#### Scenario: Ordered by score
- **WHEN** "Chess" has two pending videos of the same age from sources with affinity 0.2 and 0.7
- **THEN** the video from the source with affinity 0.7 comes first in the "Chess" section

#### Scenario: Watched videos are not pending
- **WHEN** every downloaded video of "Chess" is watched
- **THEN** the response holds no category section for "Chess"

#### Scenario: Fatigued-out and abandoned videos are not pending
- **WHEN** the only unwatched videos of "Chess" are fatigued out or abandoned
- **THEN** the response holds no category section for "Chess"

#### Scenario: Category section is bounded
- **WHEN** "Chess" has 10 pending videos
- **THEN** its section holds the 6 with the best scores

#### Scenario: Continue watching videos are left out
- **WHEN** a video of "Chess" is shown under "Continue watching"
- **THEN** it does not appear in the "Chess" section

#### Scenario: New for you videos are left out
- **WHEN** a video of "Chess" is shown under "New for you"
- **THEN** it does not appear in the "Chess" section

#### Scenario: Video in two categories appears once
- **WHEN** a pending video belongs to "Chess" and "Streams", and both get a section
- **THEN** it appears only in the first of the two sections

#### Scenario: Excluded playlists do not feed category sections
- **WHEN** a pending video of "Highlights" is tracked only by a playlist excluded from home
- **THEN** it appears in no category section

#### Scenario: Video reached through a source shown on home
- **WHEN** a pending video belongs to "Highlights" through a playlist excluded from home and is also tracked by a channel that is not excluded
- **THEN** it can appear in the "Highlights" section, with the channel as its source

### Requirement: Home Category Section Ranking
Categories SHALL be ranked by their number of pending videos not shown under "New for you" or "Continue watching", counted in full and not only up to 6, most first, ties broken by category name ignoring case. Sections SHALL follow the ranking; a category left without videos once those shown in earlier sections are removed SHALL be skipped and the next ranked category SHALL take its place, until 3 sections are filled or no category remains.

#### Scenario: Most pending first
- **WHEN** "Chess" has 4 pending videos, "Science" has 9 and "Streams" has 1
- **THEN** the sections are, in order, "Science", "Chess" and "Streams"

#### Scenario: At most three sections
- **WHEN** 5 categories have pending videos
- **THEN** only the 3 with the most pending videos get a section

#### Scenario: Ties by name
- **WHEN** "chess" and "Astronomy" both have 3 pending videos
- **THEN** "Astronomy" comes before "chess"

#### Scenario: Emptied category is skipped
- **WHEN** every pending video of the second-ranked category is shown in the first-ranked section, and a fourth category has pending videos
- **THEN** the second-ranked category gets no section and the fourth one does

#### Scenario: Fatigued-out videos are not counted
- **WHEN** "Chess" has 5 unwatched videos of which 3 are fatigued out, and "Science" has 3 pending videos
- **THEN** "Science" comes before "Chess"

### Requirement: Home Sections Follow Preferences
The home endpoint SHALL return an empty list for each section turned off in the preferences: "New for you" when `home_show_new_for_you` is off, "Continue watching" when `home_show_continue_watching` is off, `listen` and `focus` when `home_show_moods` is off, "Quick watches" when `home_show_quick_watches` is off, "Latest videos" when `home_show_latest` is off, and no category sections when `home_show_categories` or `categories_enabled` is off. A section turned off SHALL show no video, so videos it would have held can appear in the sections after it.

#### Scenario: New for you turned off
- **WHEN** `home_show_new_for_you` is off and a fresh, short video of a followed source is downloaded
- **THEN** "New for you" is empty and the video appears under "Quick watches"

#### Scenario: Continue watching turned off
- **WHEN** `home_show_continue_watching` is off and an unwatched short video has been started recently
- **THEN** "Continue watching" is empty and the video appears under "Quick watches"

#### Scenario: Categories turned off
- **WHEN** `categories_enabled` is off and "Chess" has pending videos
- **THEN** the response holds no category sections, and Chess's videos can appear under "Quick watches" or "Latest videos"

#### Scenario: Home category sections turned off
- **WHEN** `categories_enabled` is on, `home_show_categories` is off and "Chess" has pending videos
- **THEN** the response holds no category sections

#### Scenario: Latest videos turned off
- **WHEN** `home_show_latest` is off
- **THEN** "Latest videos" is empty and the other sections are unchanged

#### Scenario: Mood rows turned off
- **WHEN** tagging is available, `home_show_moods` is off and 4 short unwatched videos are tagged `listen`
- **THEN** `listen` is empty and the videos appear under "Quick watches"

#### Scenario: Everything on
- **WHEN** every preference is on
- **THEN** the home response is the same as without preferences

### Requirement: Home Videos Include Their Publish Date
Every video the home endpoint returns, in every section, SHALL include its YouTube publish date as `published_at`, an RFC 3339 timestamp, or `null` when the publish date is unknown.

#### Scenario: Video with a publish date
- **WHEN** a video under "Latest videos" was published on 2026-10-28
- **THEN** its entry has a `published_at` on 2026-10-28

#### Scenario: Unknown publish date
- **WHEN** a home video's publish date is unknown
- **THEN** its entry has `published_at` set to `null`

### Requirement: Listed Videos Include Their Chapters
The system SHALL include each video's recorded chapters, in playback order, in the responses that list the videos of a playlist, of a channel and of a category: each chapter's start and end in whole seconds and its title. A video recorded as having no chapters, or whose chapters were never checked, SHALL be reported with an empty chapter list.

#### Scenario: Video with chapters is listed
- **WHEN** a client lists the videos of a tracked playlist, channel or category that has a video recorded with chapters "Game 1" (0–1037 s) and "Game 2" (1037–2201 s)
- **THEN** that video's entry includes exactly those two chapters, in that order, each with its start, end and title

#### Scenario: Video without chapters is listed
- **WHEN** a client lists the videos of a tracked playlist, channel or category that has a video recorded as having no chapters
- **THEN** that video's entry includes an empty chapter list

#### Scenario: Video with unchecked chapters is listed
- **WHEN** a client lists the videos of a tracked playlist, channel or category that has a video whose chapters were never checked
- **THEN** that video's entry includes an empty chapter list, and every other field is still returned

### Requirement: Listed Videos Include Their Summary
The system SHALL include each video's AI summary text in the responses that list the videos of a playlist, of a channel and of a category. It SHALL be reported as absent for a video with no stored summary, and for one whose summary is hidden (see `video-summaries`). In a category, whether it is hidden SHALL follow the source the video is returned from.

#### Scenario: Video with a summary is listed
- **WHEN** AI and summaries are on and a client lists the videos of a tracked playlist, channel or category whose source has summaries enabled and that has a video with a stored summary
- **THEN** that video's entry includes the summary's text

#### Scenario: Video without a summary is listed
- **WHEN** a client lists a video that has no stored summary, whether it is waiting for one or was given up on
- **THEN** that video's entry reports its summary as absent, and every other field is still returned

#### Scenario: Hidden summary is listed
- **WHEN** a client lists a video whose stored summary is hidden
- **THEN** that video's entry reports its summary as absent

#### Scenario: Category video returned from a channel that opted out
- **WHEN** a category lists a YouTube video tracked by a channel with `summaries_enabled` `false` and a playlist with it `true`
- **THEN** the video is returned from the channel and reports its summary as absent

### Requirement: Listed Videos Include Their Steps
The system SHALL include, for each video in the responses that list the videos of a playlist, a channel or a category, its download status and a `steps` object with an entry for each of `download`, `thumbnail`, `subtitles`, `chapters`, `quality`, `summary` and `categorization`. Each entry SHALL hold the step's status (`PENDING`, `RETRYING`, `DONE`, `UNAVAILABLE` or `FAILED`; the download also `IN_PROGRESS`), its consecutive failed attempts, when its next attempt is due (only while Retrying) and its last failure reason (only while Retrying or Failed, and only where one is recorded). The download status SHALL be one of `PENDING`, `IN_PROGRESS`, `DOWNLOADED`, `RETRYING`, `FAILED` and `UNAVAILABLE`; `ERRORED_RETRYING`, `ERRORED` and `EXCLUDED` SHALL no longer be returned.

#### Scenario: Retrying video is listed
- **WHEN** a client lists the videos of a playlist with a video whose first download attempt failed at 10:00 with "HTTP Error 503"
- **THEN** that video's status is `RETRYING` and its `download` step is `RETRYING` with 1 failed attempt, next attempt at 10:10 and failure "HTTP Error 503"

#### Scenario: Failed video is listed
- **WHEN** a client lists a video whose download gave up after 11 attempts
- **THEN** that video's status is `FAILED` and its `download` step is `FAILED` with 11 failed attempts, its last failure reason and no next attempt

#### Scenario: Downloaded video with a failed summary
- **WHEN** a client lists a downloaded video whose subtitles are Done and whose summary gave up
- **THEN** its status is `DOWNLOADED`, its `download` and `subtitles` steps are `DONE` and its `summary` step is `FAILED`

### Requirement: Listed Videos Include Their Episode Number
The system SHALL include each video's episode number in the responses that list the videos of a playlist, of a channel and of a category: for a playlist video the `<n>` of its `S01E<n>` file name, for a channel video its stored `<MMDDii>` number. It SHALL report the number as absent for a video that has none assigned yet.

#### Scenario: Playlist video with an episode
- **WHEN** a client lists the videos of a playlist whose video is stored as episode 7
- **THEN** that video's entry includes the episode number 7

#### Scenario: Video without an episode
- **WHEN** a client lists the videos of a playlist or channel holding a video with no episode number assigned
- **THEN** that video's entry reports its episode number as absent

### Requirement: Listed Videos Report In Progress
Every response that lists videos (the videos of a playlist, of a channel, of a category, and the home sections) SHALL include, for each video, whether it is in progress: unwatched, with a saved playback position that counts as started (see `watch-state`'s "Started Playback Position"). Unlike "Continue watching", it SHALL NOT depend on when the video was last played. The saved playback position SHALL still be reported as recorded, whether or not it counts as started.

#### Scenario: A video played for 20% is in progress
- **WHEN** a client lists the videos of a source with an unwatched 40-minute video saved at 8 minutes
- **THEN** that video's entry reports it in progress, with a saved position of 480 seconds

#### Scenario: A video played for under 20% is not in progress
- **WHEN** a client lists the videos of a source with an unwatched 40-minute video saved at 5 minutes
- **THEN** that video's entry reports it not in progress, with a saved position of 300 seconds

#### Scenario: A watched video is not in progress
- **WHEN** a client lists the videos of a source with a watched video
- **THEN** that video's entry reports it not in progress

#### Scenario: Not played for over a week is still in progress
- **WHEN** a client lists the videos of a source with an unwatched 40-minute video saved at 8 minutes and last played 10 days ago
- **THEN** that video's entry reports it in progress

### Requirement: Listed Videos Include Their Favorite State
Every listed video (a channel's, a playlist's, a category's, home's, the title search's and the favorites list) SHALL report whether it is a favorite (`favorite`). A channel's or playlist's videos SHALL also report whether the video is kept (`kept`): a favorite no longer among the source's current videos that the source keeps (see `channel-video-sync` and `playlist-reconciliation`).

#### Scenario: Favorite reported in a channel list
- **WHEN** a client lists a channel's videos and one of them is a favorite
- **THEN** that video reports `favorite: true` and the others `favorite: false`

#### Scenario: Kept video reported
- **WHEN** a client lists a channel's videos and one favorite has aged out of the window
- **THEN** that video reports `favorite: true` and `kept: true`, and is listed after the channel's listed uploads

#### Scenario: Favorite reported on home
- **WHEN** a favorite downloaded video appears in home's latest videos
- **THEN** its card reports `favorite: true`

### Requirement: Home Mood Rows In The Response
The home endpoint SHALL return `listen` and `focus`, each a list of home cards with their `reason`, as `home-moods` describes. Their videos SHALL be left out of the category sections, "Quick watches" and "Latest videos", so a YouTube video stays in at most one section.

#### Scenario: Mood rows listed
- **WHEN** tagging is available and 3 candidates are tagged `listen`
- **THEN** the home response holds them under `listen`, each with its `reason`, and none of them under `latest`

#### Scenario: Without tagging
- **WHEN** AI is off
- **THEN** the home response holds `listen` and `focus` as empty lists
