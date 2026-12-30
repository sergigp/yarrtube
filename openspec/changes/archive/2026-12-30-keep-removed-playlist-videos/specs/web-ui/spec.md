## ADDED Requirements

### Requirement: Keep Removed Videos In The Edit Playlist Dialog
The edit playlist dialog SHALL show a "Keep videos removed from YouTube" option (a checkbox or switch, like its other settings), on when the playlist keeps removed videos, explaining that downloaded videos taken out of the YouTube playlist, deleted or made private stay stored. Saving a change of it SHALL send `keep_removed_videos` with the other changed settings; turning it on SHALL save without asking.

#### Scenario: Dialog shows the current setting
- **WHEN** a user opens the settings of a playlist that keeps removed videos
- **THEN** the "Keep videos removed from YouTube" option is on

#### Scenario: Turning it on
- **WHEN** a user turns the option on and saves
- **THEN** the application sends `keep_removed_videos` `true` alone, without asking, and closes the dialog

### Requirement: Turning Off Keep Removed Videos Asks For Confirmation
Saving the edit playlist dialog with "Keep videos removed from YouTube" turned off on a playlist that keeps removed videos SHALL ask for confirmation first, saying that the kept videos that aren't favorites will be deleted at the next sync. Cancelling SHALL send nothing and keep the dialog open.

#### Scenario: Turning it off, confirmed
- **WHEN** a user turns the option off on a playlist keeping removed videos, saves, and confirms
- **THEN** the confirmation said kept videos that aren't favorites will be deleted at the next sync, and the application sends `keep_removed_videos` `false` and closes the dialog

#### Scenario: Turning it off, cancelled
- **WHEN** a user turns the option off, saves, and cancels the confirmation
- **THEN** no request is sent and the settings dialog stays open

## MODIFIED Requirements

### Requirement: Unfavoriting A Kept Video Asks For Confirmation
In a channel's or playlist's own views (its video list and grid, and their detail pane), unfavoriting a kept video, from the detail pane or the actions menu, SHALL ask for confirmation first, saying that the video is no longer in its channel or playlist and that its files are deleted at the next sync. Cancelling SHALL send nothing. Elsewhere (the Favorites, category and home views), unfavoriting SHALL send at once, as these views don't show whether a video is kept. In a playlist keeping removed videos, unfavoriting a kept video that is downloaded SHALL send at once too, as it stays kept.

#### Scenario: Confirming
- **WHEN** a user unfavorites the kept video "Old talk" of the channel "Talks" and confirms
- **THEN** the dialog said "Old talk" is no longer in "Talks" and its files will be deleted at the next sync, and the application sends `DELETE /api/videos/{id}/favorite`

#### Scenario: Cancelling
- **WHEN** a user unfavorites a kept video and cancels the confirmation
- **THEN** no request is sent and the video stays a favorite

#### Scenario: Kept card's menu asks
- **WHEN** a user chooses "Remove from favorites" from the menu of a playlist card badged "Kept"
- **THEN** the confirmation is shown and nothing is sent until the user confirms

#### Scenario: Unfavoriting from the Favorites view
- **WHEN** a user unfavorites a kept video in the Favorites view
- **THEN** the application sends `DELETE /api/videos/{id}/favorite` without asking, and the video leaves the list

#### Scenario: Kept, downloaded video of a playlist keeping removed videos
- **WHEN** a user unfavorites a kept, downloaded video of a playlist that keeps removed videos, from its detail pane or its card's menu
- **THEN** the application sends `DELETE /api/videos/{id}/favorite` without asking, and the video stays listed with its "Kept" badge

#### Scenario: Kept video not downloaded, in a playlist keeping removed videos
- **WHEN** a user unfavorites a kept video whose download is Pending in a playlist that keeps removed videos
- **THEN** the confirmation is shown, as it leaves at the next sync
