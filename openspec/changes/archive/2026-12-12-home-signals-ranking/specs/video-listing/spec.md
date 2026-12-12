## MODIFIED Requirements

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
The home endpoint SHALL return an empty list for each section turned off in the preferences: "New for you" when `home_show_new_for_you` is off, "Continue watching" when `home_show_continue_watching` is off, "Quick watches" when `home_show_quick_watches` is off, "Latest videos" when `home_show_latest` is off, and no category sections when `home_show_categories` or `categories_enabled` is off. A section turned off SHALL show no video, so videos it would have held can appear in the sections after it.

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

#### Scenario: Everything on
- **WHEN** every preference is on
- **THEN** the home response is the same as without preferences
