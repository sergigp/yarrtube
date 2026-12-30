## ADDED Requirements

### Requirement: Fake YouTube Playlist Changes
A spec SHALL be able to take a video out of a fixture playlist of the fake YouTube Data API, so that the daemon's next listing of that playlist no longer has it. Every such change SHALL be undone before the next test starts, so no test sees a playlist changed by another.

#### Scenario: Video taken out of a fixture playlist
- **WHEN** a spec takes a video out of a fixture playlist and the daemon then syncs that playlist
- **THEN** the daemon's listing of the playlist no longer has that video

#### Scenario: Next test
- **WHEN** a test took a video out of a fixture playlist
- **THEN** the next test sees the fixture playlist with all its videos

### Requirement: Keep Removed Videos Coverage
The suite SHALL verify that a playlist with "Keep videos removed from YouTube" turned on in its settings keeps a downloaded video taken out of its YouTube playlist, badged "Kept", across a sync, and that turning the setting off, once confirmed, makes the next sync remove it.

#### Scenario: Kept, then released
- **WHEN** a user turns on "Keep videos removed from YouTube" for a fixture playlist whose videos are downloaded, a video is taken out of it on the fake YouTube, and the user syncs it
- **THEN** the video is still listed with a "Kept" badge and plays; after the user turns the setting off, confirms and syncs again, the video is no longer listed
