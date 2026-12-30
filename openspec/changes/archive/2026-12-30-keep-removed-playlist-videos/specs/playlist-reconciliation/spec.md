## ADDED Requirements

### Requirement: Playlists Keeping Removed Videos Keep Downloaded Ones (YouTube-Linked Playlists)
When a playlist keeps removed videos (see `playlist-crud`), a reconcile pass SHALL keep a stored video whose download is Downloaded and that is no longer in the source YouTube playlist, as it keeps a favorite: record, episode number and files stay, no `VideoRemovedFromPlaylist`, marked kept, after the listed videos, across later passes. Videos not downloaded yet, Unavailable or Discarded SHALL be removed as before.

#### Scenario: Downloaded video removed from the YouTube playlist
- **WHEN** a playlist keeps removed videos and its downloaded, non-favorite video numbered `S01E004` is no longer in the YouTube playlist
- **THEN** it stays stored as `S01E004` with its files, is marked kept, is placed after the listed videos, and no `VideoRemovedFromPlaylist` is published for it

#### Scenario: Kept across later passes
- **WHEN** a later pass of that playlist still doesn't find the kept video in the YouTube playlist
- **THEN** it stays kept, with the same episode number and files

#### Scenario: Kept video back in the YouTube playlist
- **WHEN** a video kept this way is added back to its YouTube playlist at position 1
- **THEN** it is no longer kept, is listed at position 1, and the playlist still has a single stored copy of it

#### Scenario: Video not downloaded yet
- **WHEN** a playlist keeps removed videos and a stored video whose download is Pending or In Progress is no longer in the YouTube playlist
- **THEN** it is removed and `VideoRemovedFromPlaylist` is published for it, as for a playlist not keeping removed videos

#### Scenario: Unavailable video
- **WHEN** a playlist keeps removed videos and a stored video whose download is Unavailable is no longer in the YouTube playlist
- **THEN** it is removed, not marked kept

#### Scenario: Discarded video
- **WHEN** a playlist keeps removed videos and a stored video whose download is Discarded is no longer in the YouTube playlist
- **THEN** the playlist remembers its YouTube id and it is removed, not marked kept

#### Scenario: Kept video discarded
- **WHEN** a video kept this way is discarded and the next pass doesn't find it in the YouTube playlist
- **THEN** it is removed and remembered as discarded, its files deleted

#### Scenario: Unfavoriting a kept, downloaded video
- **WHEN** a playlist keeps removed videos and a kept, downloaded favorite is unfavorited
- **THEN** the next pass that doesn't find it in the YouTube playlist keeps it

### Requirement: Turning Off Keeping Removed Videos Releases Them (YouTube-Linked Playlists)
Once a playlist no longer keeps removed videos, its next reconcile pass whose listing succeeds SHALL remove each kept video that is not a favorite and still not in the source YouTube playlist, as any video no longer in the playlist, publishing `VideoRemovedFromPlaylist` so its files are deleted. Kept favorites SHALL stay kept.

#### Scenario: Setting turned off
- **WHEN** a playlist that kept the non-favorite downloaded video A and the favorite B stops keeping removed videos, and its next pass finds neither in the YouTube playlist
- **THEN** A is removed with a `VideoRemovedFromPlaylist` marking it downloaded, and B stays kept

## MODIFIED Requirements

### Requirement: Removed Video Cleanup (YouTube-Linked Playlists)
The system SHALL delete a stored video's record when a reconcile pass for a
YouTube-linked playlist finds that it is no longer present in the source
YouTube playlist, unless it is a favorite, which is kept instead (see
"Favorites Are Kept (YouTube-Linked Playlists)"), or a downloaded video of a
playlist keeping removed videos, which is kept too (see "Playlists Keeping
Removed Videos Keep Downloaded Ones (YouTube-Linked Playlists)"). It SHALL
remember a removed Discarded video's YouTube id for
the playlist before deleting its record, SHALL log each such deletion, and
SHALL publish a
`VideoRemovedFromPlaylist` event carrying that video's title, its recorded
filename (if any), and whether it had been downloaded.

#### Scenario: Previously stored video no longer in the YouTube playlist
- **WHEN** a reconcile pass finds that a video previously stored for a YouTube-linked playlist, not a favorite, is no longer a member of that playlist on YouTube, and the playlist doesn't keep removed videos
- **THEN** the system deletes its stored record and logs the deletion

#### Scenario: Deletion publishes a VideoDeleted event
- **WHEN** a reconcile pass deletes a stored video's record because it is no longer in the source YouTube playlist
- **THEN** the system publishes a `VideoRemovedFromPlaylist` event containing the playlist ID, the video ID, the video's title, its recorded filename (if any), and whether the video had been downloaded

#### Scenario: Removing a discarded video remembers it
- **WHEN** a reconcile pass deletes the record of a video whose download is Discarded because it is no longer in the source YouTube playlist
- **THEN** the playlist remembers its YouTube id, then its stored record is deleted

### Requirement: Only Watchable Items Count As Playlist Members (YouTube-Linked Playlists)
The system SHALL treat an item of the source YouTube playlist as a member of
the playlist only when YouTube reports its privacy status as public or
unlisted. Items reported as private, items with no privacy status (such as
deleted videos), and items with any other privacy status SHALL be ignored by
the membership diff, as if they were not in the playlist at all.

#### Scenario: Playlist contains a private video not yet stored
- **WHEN** a reconcile pass for a YouTube-linked playlist finds a private item that has no stored record for that playlist
- **THEN** the system does not store it, does not fetch its thumbnail, and does not publish a `VideoAddedToPlaylist` event for it

#### Scenario: Playlist contains a deleted video
- **WHEN** a reconcile pass for a YouTube-linked playlist finds an item with no privacy status
- **THEN** the system ignores it the same way as a private item

#### Scenario: Playlist contains an unlisted video
- **WHEN** a reconcile pass for a YouTube-linked playlist finds an unlisted item that has no stored record for that playlist
- **THEN** the system stores it with status PENDING, the same as a public item

#### Scenario: Stored video that is not downloaded becomes private
- **WHEN** a reconcile pass for a YouTube-linked playlist finds that a stored video that is not downloaded is now private on YouTube
- **THEN** the system deletes its stored record and publishes a `VideoRemovedFromPlaylist` event, the same as for a video no longer in the playlist

#### Scenario: Downloaded video becomes private
- **WHEN** a reconcile pass for a YouTube-linked playlist that doesn't keep removed videos finds that a downloaded, non-favorite video is now private on YouTube
- **THEN** the system deletes its stored record and publishes a `VideoRemovedFromPlaylist` event marking it as downloaded, so its local file is removed

#### Scenario: Downloaded video becomes private in a playlist keeping removed videos
- **WHEN** a reconcile pass for a YouTube-linked playlist that keeps removed videos finds that a downloaded video is now private on YouTube
- **THEN** the system keeps it, marked kept, with its files

### Requirement: Favorites Are Kept (YouTube-Linked Playlists)
A reconcile pass SHALL keep a stored favorite that is no longer in the source YouTube playlist instead of removing it: its record, episode number, files and pending work stay, no `VideoRemovedFromPlaylist` is published, and it is marked kept. A video favorited while the pass runs SHALL be kept too. An Unavailable favorite SHALL NOT be kept: it is removed like any video no longer in the playlist, since no view shows it to unfavorite.

#### Scenario: Favorite removed from the YouTube playlist
- **WHEN** a stored favorite numbered `S01E004` is no longer in its YouTube playlist
- **THEN** it stays stored as `S01E004` with its files, is marked kept, and no `VideoRemovedFromPlaylist` is published for it

#### Scenario: Kept video's number is not reused
- **WHEN** the kept favorite holds the playlist's highest episode `6` and a later pass stores a new video
- **THEN** the new video's episode is `7`

#### Scenario: Favorited during the pass
- **WHEN** a stored video is favorited while the listing that no longer has it runs
- **THEN** it is kept, not removed

#### Scenario: Unfavorited kept video
- **WHEN** a kept video of a playlist that doesn't keep removed videos is unfavorited and the next reconcile pass doesn't find it in the YouTube playlist
- **THEN** it is removed like any video no longer in the playlist, and its files are deleted

#### Scenario: Unavailable favorite
- **WHEN** a stored favorite whose download is Unavailable is no longer in its YouTube playlist
- **THEN** it is removed, not marked kept
