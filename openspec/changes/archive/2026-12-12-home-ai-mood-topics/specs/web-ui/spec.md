## MODIFIED Requirements

### Requirement: Home Page Layout
The home view SHALL display its sections in this order: "New for you", "🎧 Just listen", "🧠 Focus", "Continue watching", up to 3 category sections, "Quick watches" and "Latest videos", loaded together in one request. A video SHALL appear in at most one section. "Latest videos" SHALL display up to 18 recently synced videos. "New for you" SHALL display up to 8 videos picked for the user, as described in "New For You Cards". "🎧 Just listen" and "🧠 Focus" SHALL display the `listen` and `focus` rows, up to 6 videos each, as described in "Home Mood Rows". "Continue watching" SHALL display up to 3 videos the user has started and not finished recently. "Quick watches" SHALL display up to 6 short unwatched videos. Each category section SHALL display up to 6 videos, as described in "Home Category Sections". "New for you", the mood rows, "Continue watching", the category sections and "Quick watches" SHALL be laid out as described in "Home Shelves"; "Latest videos" as a grid, and below the small breakpoint as described in "Mobile Latest Videos Feed". Cards SHALL be presented as described in "Video Card Presentation". "Latest videos" SHALL be hidden when it has no videos while another section has videos; when no section has videos, "Latest videos" SHALL be shown saying no videos have been synced yet. "New for you", the mood rows, "Continue watching", the category sections and "Quick watches" SHALL be hidden when they have no videos or when they cannot be loaded. While the home videos are loading, the view SHALL show placeholders as described in "Loading Placeholders" and no section heading. Section headings SHALL be set in the heading typeface, larger and bolder than card titles.

#### Scenario: Home view with recent videos
- **WHEN** one or more videos have been synced
- **THEN** the home view renders them under "Latest videos" as a grid of thumbnail-and-title cards

#### Scenario: Channel video card
- **WHEN** a video in any home section comes from a tracked channel
- **THEN** its card shows the channel's avatar beside the title and the channel's name on its meta line

#### Scenario: Playlist video card
- **WHEN** a video in any home section comes from a tracked playlist
- **THEN** its card shows a playlist icon beside the title and the playlist's name on its meta line

#### Scenario: New for you shown first
- **WHEN** the home response holds videos under "New for you", `listen`, `focus` and "Continue watching"
- **THEN** the home view shows a "New for you" section above every other section, then "🎧 Just listen", "🧠 Focus" and "Continue watching"

#### Scenario: Continue watching shown first
- **WHEN** at least one video has been started and not finished recently and "New for you" is empty
- **THEN** the home view shows a "Continue watching" section above the other sections, listing that video

#### Scenario: Continue watching card shows progress
- **WHEN** a video is shown under "Continue watching"
- **THEN** its thumbnail shows a progress bar proportional to its saved playback position over its duration

#### Scenario: Quick watches shown above latest videos
- **WHEN** at least one short unwatched video has been downloaded and is not shown in a category section
- **THEN** the home view shows a "Quick watches" section below "Continue watching" and the category sections, and above "Latest videos", listing that video

#### Scenario: Sections show a bounded number of videos
- **WHEN** more videos qualify for a section than it shows
- **THEN** "New for you" holds at most 8 videos, each mood row at most 6, "Continue watching" at most 3, each category section and "Quick watches" at most 6, and "Latest videos" shows at most 18

#### Scenario: A video appears in one section only
- **WHEN** a video qualifies for more than one home section
- **THEN** it is shown only in one of them, as the home response holds it

#### Scenario: Empty sections are hidden
- **WHEN** no video qualifies for "New for you", "Continue watching" or "Quick watches"
- **THEN** that section, including its heading, is not shown

#### Scenario: Empty latest videos hidden
- **WHEN** every video is shown under "New for you", a mood row, "Continue watching", a category section or "Quick watches"
- **THEN** "Latest videos", including its heading, is not shown

#### Scenario: Nothing synced yet
- **WHEN** no section has videos
- **THEN** "Latest videos" is shown with "No videos synced yet."

#### Scenario: Home videos loading
- **WHEN** the home videos are still loading
- **THEN** the view shows placeholder sections and no section heading, "Latest videos" included

#### Scenario: Optional sections that fail to load are hidden
- **WHEN** the home videos cannot be loaded
- **THEN** "New for you", the mood rows, "Continue watching", the category sections and "Quick watches" are not shown, and "Latest videos" shows the load error

#### Scenario: Mood rows right after new for you
- **WHEN** "New for you" is empty and the home response holds videos under `focus` and "Continue watching"
- **THEN** "🧠 Focus" is the first section, above "Continue watching"

### Requirement: Preferences View
The Settings page's "General" section, at `/settings/general`, SHALL show its preferences as switches, each in a card with a heading. The "Categories" card SHALL hold a "Categories" switch. Under it SHALL be the description "Group channels and playlists by topic and browse by category." and an "Also used by" row of links: "AI categorization" to `/settings/ai`, "Plex category playlists" to `/settings/plex` and "Home: More about" to the "Home sections" card. The "Home sections" card SHALL hold "New for you", "Just listen and Focus", "Continue watching", "More about…", "Quick watches" and "Latest videos", in that order. Toggling a switch SHALL save the preferences at once and update the whole application.

#### Scenario: Current values shown
- **WHEN** a user opens the General section and only `home_show_latest` is off
- **THEN** every switch is on except "Latest videos"

#### Scenario: Toggling saves
- **WHEN** a user turns off "Quick watches"
- **THEN** the preferences are saved with `home_show_quick_watches` off and the switch stays off after reloading the page

#### Scenario: Turning new for you off
- **WHEN** a user turns off "New for you" and goes back to home
- **THEN** the preferences are saved with `home_show_new_for_you` off and home shows no "New for you" section

#### Scenario: Turning mood rows off
- **WHEN** a user turns off "Just listen and Focus"
- **THEN** the preferences are saved with `home_show_moods` off

#### Scenario: Save fails
- **WHEN** a user toggles a switch and the save fails with "database is locked"
- **THEN** the view shows "Couldn't save: database is locked. Try again." and the switch returns to its saved value

#### Scenario: Following a cross-link
- **WHEN** a user activates "Plex category playlists"
- **THEN** the URL becomes `/settings/plex`

### Requirement: Preferences Help
Each preference switch SHALL show its description as text under its label, not in a tooltip, and SHALL have that description as its accessible description. The descriptions SHALL be:
- "Just listen and Focus": "Videos to just listen to, and videos to focus on, picked by AI. Need AI tagging on."
- "Continue watching": "Videos you started in the last 7 days and haven't finished."
- "More about…": "One section for each of up to 3 categories with unwatched videos."
- "Quick watches": "Unwatched videos under 15 minutes."
- "Latest videos": "Your newest downloads that aren't in a section above."

#### Scenario: Explaining a preference
- **WHEN** a user opens the General section
- **THEN** "Unwatched videos under 15 minutes." shows under "Quick watches" without any interaction

#### Scenario: Help on touch screens
- **WHEN** a user opens the General section
- **THEN** no "About <label>" control is shown

#### Scenario: Explaining mood rows
- **WHEN** a user opens the General section
- **THEN** "Videos to just listen to, and videos to focus on, picked by AI. Need AI tagging on." shows under "Just listen and Focus"

## ADDED Requirements

### Requirement: Home Mood Rows
The home view SHALL show the `listen` row titled "🎧 Just listen" and the `focus` row titled "🧠 Focus", right after "New for you", each hidden while empty. Their cards SHALL record impressions and plays with row `listen` or `focus`. The home view SHALL show no filter or toggle for them.

#### Scenario: Both rows
- **WHEN** the home response holds 4 videos under `listen` and 3 under `focus`
- **THEN** the home view shows "🎧 Just listen" with 4 cards then "🧠 Focus" with 3, below "New for you"

#### Scenario: Empty row
- **WHEN** the home response holds no video under `listen`
- **THEN** no "🎧 Just listen" heading is shown

#### Scenario: Impression of a mood card
- **WHEN** the first "🧠 Focus" card stays at least half visible for 1 second
- **THEN** the web UI sends an impression of its video with row `focus` and position 0

#### Scenario: Play from a mood card
- **WHEN** a user opens the second "🎧 Just listen" card of visit 3 and it starts playing
- **THEN** the web UI sends a play with origin `home`, visit 3, row `listen` and position 1

### Requirement: Mood Card Reasons Shown
Each mood row card SHALL show, below its meta line, a line from its reason: `topic_affinity` reads "You often watch videos like this from <source name>", `high_affinity` reads "You watch most of <source name>'s videos", and `mood` reads "Good for listening" in "🎧 Just listen" and "Good for focusing" in "🧠 Focus". Cards SHALL show no mood or topic otherwise.

#### Scenario: Topic reason
- **WHEN** a "🎧 Just listen" card of the channel "GothamChess" has the reason `topic_affinity`
- **THEN** it reads "You often watch videos like this from GothamChess"

#### Scenario: Mood reason in focus
- **WHEN** a "🧠 Focus" card has the reason `mood`
- **THEN** it reads "Good for focusing"

#### Scenario: Mood reason in just listen
- **WHEN** a "🎧 Just listen" card has the reason `mood`
- **THEN** it reads "Good for listening"

### Requirement: Tasks View Describes Tagging
The tasks view SHALL describe a `tag_video` task as "Tag <video> in <source>" ("Tagging …" while running) and a `backfill_tags` task as "Queue the tagging of untagged videos" ("Queuing …" while running), and count both in the AI task family.

#### Scenario: Pending tagging
- **WHEN** the tasks view lists a pending `tag_video` task of "Carlsen wins" in "GothamChess"
- **THEN** it reads "Tag Carlsen wins in GothamChess"

#### Scenario: Running backfill
- **WHEN** the tasks view lists a running `backfill_tags` task
- **THEN** it reads "Queuing the tagging of untagged videos"
