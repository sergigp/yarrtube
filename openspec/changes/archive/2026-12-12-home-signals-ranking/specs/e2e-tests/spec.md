## ADDED Requirements

### Requirement: Fresh Fixture Videos
The fake YouTube catalogue SHALL be able to give a fixture video a publish time relative to the moment it is served (e.g. 20 hours before), served the same way by the fake YouTube Data API and the stand-in `yt-dlp`, so a test can rely on videos published within the past days whatever the date of the run.

#### Scenario: Video published hours ago
- **WHEN** a fixture video is published 20 hours ago and a test adds its channel
- **THEN** the video's publish date, as the daemon records it, is about 20 hours before the test ran

### Requirement: Home Recommendations Coverage
The suite SHALL verify the "New for you" flow: once a channel's older fixture videos are watched, its fresh video is the first "New for you" card with its reason, seeing the card records an impression in the home visit, and opening it records a play from the home with that visit, row and position.

#### Scenario: Fresh video of a watched channel
- **WHEN** a test adds the fresh fixture channel, watches its two older videos to the end and opens the home
- **THEN** the first "New for you" card is the channel's fresh video reading "You watch most of <channel>'s videos", an impression of it in `new_for_you` at position 0 is sent for the home visit, and opening it sends a play with origin `home`, that visit, row `new_for_you` and position 0
