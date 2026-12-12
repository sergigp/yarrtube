## MODIFIED Requirements

### Requirement: Home Page Layout
The home view SHALL display its sections in this order: "New for you", "Continue watching", up to 3 category sections, "Quick watches" and "Latest videos", loaded together in one request. A video SHALL appear in at most one section. "Latest videos" SHALL display up to 18 recently synced videos. "New for you" SHALL display up to 8 videos picked for the user, as described in "New For You Cards". "Continue watching" SHALL display up to 3 videos the user has started and not finished recently. "Quick watches" SHALL display up to 6 short unwatched videos. Each category section SHALL display up to 6 videos, as described in "Home Category Sections". "New for you", "Continue watching", the category sections and "Quick watches" SHALL be laid out as described in "Home Shelves"; "Latest videos" as a grid, and below the small breakpoint as described in "Mobile Latest Videos Feed". Cards SHALL be presented as described in "Video Card Presentation". "Latest videos" SHALL be hidden when it has no videos while another section has videos; when no section has videos, "Latest videos" SHALL be shown saying no videos have been synced yet. "New for you", "Continue watching", the category sections and "Quick watches" SHALL be hidden when they have no videos or when they cannot be loaded. While the home videos are loading, the view SHALL show placeholders as described in "Loading Placeholders" and no section heading. Section headings SHALL be set in the heading typeface, larger and bolder than card titles.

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
- **WHEN** the home response holds videos under "New for you" and "Continue watching"
- **THEN** the home view shows a "New for you" section above every other section, then "Continue watching"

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
- **THEN** "New for you" holds at most 8 videos, "Continue watching" at most 3, each category section and "Quick watches" at most 6, and "Latest videos" shows at most 18

#### Scenario: A video appears in one section only
- **WHEN** a video qualifies for more than one home section
- **THEN** it is shown only in the first of them, in section order

#### Scenario: Empty sections are hidden
- **WHEN** no video qualifies for "New for you", "Continue watching" or "Quick watches"
- **THEN** that section, including its heading, is not shown

#### Scenario: Empty latest videos hidden
- **WHEN** every video is shown under "New for you", "Continue watching", a category section or "Quick watches"
- **THEN** "Latest videos", including its heading, is not shown

#### Scenario: Nothing synced yet
- **WHEN** no section has videos
- **THEN** "Latest videos" is shown with "No videos synced yet."

#### Scenario: Home videos loading
- **WHEN** the home videos are still loading
- **THEN** the view shows placeholder sections and no section heading, "Latest videos" included

#### Scenario: Optional sections that fail to load are hidden
- **WHEN** the home videos cannot be loaded
- **THEN** "New for you", "Continue watching", the category sections and "Quick watches" are not shown, and "Latest videos" shows the load error

### Requirement: Home Shelves
At or above the small breakpoint, "New for you", "Continue watching", each category section and "Quick watches" SHALL each show their videos in a single row whose number of columns follows the width available to the content area, not the viewport. A section SHALL show only as many videos as fit in that row and SHALL never leave a partial second row. "Latest videos" SHALL keep a multi-row grid whose rows are always complete except possibly the last. Below the small breakpoint, those same sections SHALL be horizontal rows the user can swipe, each card about three quarters of the content width so that the next card peeks in, snapping card by card.

#### Scenario: Wide desktop
- **WHEN** a category section has 6 videos and the content area fits 5 columns
- **THEN** the section shows 5 videos in one row and no second row

#### Scenario: Collapsed sidebar or narrower content
- **WHEN** the content area narrows so that only 3 columns fit
- **THEN** each shelf section shows 3 videos in one row

#### Scenario: Swiping a shelf on a phone
- **WHEN** a user on a phone-width viewport views "Continue watching" with 4 videos
- **THEN** the section shows one card at about three quarters of the width with the next card peeking in, and swiping horizontally brings the next card into place

#### Scenario: Swiping new for you on a phone
- **WHEN** a user on a phone-width viewport views "New for you" with 6 videos
- **THEN** the section is the first row, one card at about three quarters of the width with the next card peeking in, swiped card by card

### Requirement: Home Card Category Chips
On the home view's "New for you", "Continue watching", "Quick watches" and "Latest videos" sections, each video card SHALL show the video's categories, in the order the video lists them, as small text chips below its meta line. Each chip SHALL show the category's name in a dark shade of the category's hue, over a soft tint of that hue. A card SHALL show at most 2 chips, followed by a "+N" chip when the video has more categories. A video in no category SHALL show no chip row. Cards in "More about <category>" sections and on a category's view SHALL NOT show chips.

#### Scenario: One category
- **WHEN** a video under "Latest videos" belongs to "Chess"
- **THEN** its card shows one chip reading "Chess", tinted with Chess's hue

#### Scenario: Many categories
- **WHEN** a video under "Continue watching" belongs to "AI & Code", "Chess" and "Science"
- **THEN** its card shows the chips "AI & Code", "Chess" and "+1"

#### Scenario: No category
- **WHEN** a video under "Quick watches" belongs to no category
- **THEN** its card shows no chip row

#### Scenario: Category sections show no chips
- **WHEN** a user views the "More about Chess" section or the "Chess" view
- **THEN** no card in it shows a category chip

### Requirement: Preferences View
The Settings page's "General" section, at `/settings/general`, SHALL show its preferences as switches, each in a card with a heading. The "Categories" card SHALL hold a "Categories" switch. Under it SHALL be the description "Group channels and playlists by topic and browse by category." and an "Also used by" row of links: "AI categorization" to `/settings/ai`, "Plex category playlists" to `/settings/plex` and "Home: More about" to the "Home sections" card. The "Home sections" card SHALL hold "New for you", "Continue watching", "More about…", "Quick watches" and "Latest videos", in that order. Toggling a switch SHALL save the preferences at once and update the whole application.

#### Scenario: Current values shown
- **WHEN** a user opens the General section and only `home_show_latest` is off
- **THEN** every switch is on except "Latest videos"

#### Scenario: Toggling saves
- **WHEN** a user turns off "Quick watches"
- **THEN** the preferences are saved with `home_show_quick_watches` off and the switch stays off after reloading the page

#### Scenario: Turning new for you off
- **WHEN** a user turns off "New for you" and goes back to home
- **THEN** the preferences are saved with `home_show_new_for_you` off and home shows no "New for you" section

#### Scenario: Save fails
- **WHEN** a user toggles a switch and the save fails with "database is locked"
- **THEN** the view shows "Couldn't save: database is locked. Try again." and the switch returns to its saved value

#### Scenario: Following a cross-link
- **WHEN** a user activates "Plex category playlists"
- **THEN** the URL becomes `/settings/plex`

## ADDED Requirements

### Requirement: New For You Cards
Each "New for you" card SHALL show, below its meta line, a short line explaining why it is there, from its reason: `high_affinity` reads "You watch most of <source name>'s videos", `fresh_from_followed` reads "New from <source name>, which you keep up with", and `wildcard` reads "Something different".

#### Scenario: High affinity card
- **WHEN** a "New for you" card of the channel "Aleix Martínez" has the reason `high_affinity`
- **THEN** it reads "You watch most of Aleix Martínez's videos"

#### Scenario: Followed source card
- **WHEN** a "New for you" card of the playlist "Chess Openings" has the reason `fresh_from_followed`
- **THEN** it reads "New from Chess Openings, which you keep up with"

#### Scenario: Wildcard card
- **WHEN** the third "New for you" card has the reason `wildcard`
- **THEN** it reads "Something different"

#### Scenario: Other rows show no reason
- **WHEN** a video is shown under "Continue watching", a category section, "Quick watches" or "Latest videos"
- **THEN** its card shows no reason line

### Requirement: Home Visits
Each time the home view is opened, the web UI SHALL send `POST /api/home/visits` and use the visit it answers for the impressions and plays of that home view.

#### Scenario: Opening the home
- **WHEN** a user opens the home view
- **THEN** the web UI sends `POST /api/home/visits` once

#### Scenario: Coming back to the home
- **WHEN** a user opens a video from the home and comes back to the home
- **THEN** the web UI sends `POST /api/home/visits` again

### Requirement: Home Impressions
The web UI SHALL record an impression of a home card, with its row and position in the row, once at least half of the card has been visible for 1 continuous second, at most once per video per visit. A card scrolled or swiped out of view before that SHALL NOT be recorded. Rendering a card SHALL NOT by itself record it.

#### Scenario: Card seen
- **WHEN** the second "New for you" card stays at least half visible for 1 second
- **THEN** the web UI sends an impression of its video with row `new_for_you` and position 1

#### Scenario: Card off screen
- **WHEN** a "Quick watches" card stays outside the visible part of its swipe row
- **THEN** no impression of it is sent

#### Scenario: Glimpsed card
- **WHEN** a card becomes visible and leaves the view after half a second
- **THEN** no impression of it is sent

#### Scenario: Seen again in the same visit
- **WHEN** a card already recorded in this visit scrolls out of view and back for another second
- **THEN** no second impression of it is sent

#### Scenario: Category row
- **WHEN** a card in "More about Chess" is seen
- **THEN** its impression has row `category` and the category's id

### Requirement: Play Origin
When playback of a selected video first starts, the web UI SHALL send `POST /api/videos/{id}/plays` with its origin, and SHALL send that play's id with every progress report of it, beacons included. The origin is `home` (with the card's visit, row and position) from a home card, `search` from the search dialog, `queue` when picked while another video was selected on the same page, otherwise the page: `channel`, `playlist`, `category` or `favorites`.

#### Scenario: Play from a home card
- **WHEN** a user opens the first "New for you" card of visit 3 and the video starts playing
- **THEN** the web UI sends a play with origin `home`, visit 3, row `new_for_you` and position 0

#### Scenario: Play from a channel page
- **WHEN** a user opens a channel's view and picks one of its videos, which starts playing
- **THEN** the web UI sends a play with origin `channel`

#### Scenario: Play from the queue
- **WHEN** a video is playing on a playlist's view and the user picks another one from "Up next"
- **THEN** the web UI sends a play of the new video with origin `queue`

#### Scenario: Play from search
- **WHEN** a user picks a video in the search dialog and it starts playing
- **THEN** the web UI sends a play with origin `search`

#### Scenario: Pausing and resuming
- **WHEN** a playing video is paused and resumed
- **THEN** no second play is sent

#### Scenario: Progress carries the play
- **WHEN** a play has id 7 and the player reports progress, also as a beacon when the page is hidden
- **THEN** each report carries `play_id` 7

#### Scenario: Recording the play fails
- **WHEN** sending the play fails
- **THEN** playback continues and progress is reported without `play_id`
