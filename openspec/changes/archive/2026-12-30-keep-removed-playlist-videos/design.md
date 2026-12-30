## Review

- A playlist setting `keep_removed_videos` (off by default) makes a reconcile pass keep a downloaded video that left the YouTube playlist, as a favorite is kept today. Example: turn on "Keep videos removed from YouTube" for "Lofi beats", take `S01E004` out of the playlist on YouTube, sync: `S01E004` stays listed, badged "Kept", playable, with its files.
- Reuse the existing `kept` flag of `playlist_videos`, not a second "kept by setting" flag: whether a kept video stays is re-decided each pass from favorite + setting + downloaded, so turning the setting off releases non-favorites with no extra state.
- The keep rule is one entity query, `Video::stays_when_unlisted(keep_downloaded)`, not a second branch in the reconciler; Unavailable and Discarded never stay, so Discard stays the way to delete a kept video.
- The setting is offered in the playlist's settings only (dialog and `PATCH`), not when adding a playlist: nothing is downloaded, so nothing can be lost, before it can be turned on in settings. This settles the brief's open point.
- The "unfavorite deletes files" warning is decided in the web UI by a pure function of the video's `kept`, `status` and the playlist's setting, not by a new field on video responses.
- New/changed types: `Playlist`, `PlaylistView`, `PlaylistSettingsChange` gain `keep_removed_videos`; `Video::stays_when_unlisted`; web `PlaylistListItem`, `UpdatePlaylistRequest`, `unfavoriteDeletesKept`.
- Schema: migration `0040_playlist_keep_removed_videos.sql` adds `playlists.keep_removed_videos` (default 0; `migrations/**` is a human-reviewed path). API: `PATCH /api/playlists/{id}` accepts `keep_removed_videos`; create and list responses include it.
- Out of scope: channels, a global setting, recovering deleted videos, keeping files when the playlist is deleted from Yarrtube.
- Assumptions: the setting is read once at the start of a pass (a change saved mid-pass applies from the next one); the turn-off confirmation is always shown when going on → off, without counting kept videos; a kept video whose file goes missing is reset for redownload by the existing healing and, no longer downloaded, is removed at the next pass.
- Risks: a kept video re-read as Downloaded mid-pass is kept even if read In Progress (the re-read wins, as for favorites today); e2e needs a mutable fake YouTube, reset between tests.
- Decided while building: the fake YouTube's reset isn't run before every test in `fixtures.js`: the stub is shared by all workers, so a reset before one test would undo another worker's change. A `fakeYoutube` fixture resets after the tests that changed it instead.
- Decided while building: the API and dialog checks ran against the real program pointed at the fake YouTube stub (`YARRTUBE_YOUTUBE_API_URL`), since no real `YOUTUBE_API_KEY` is available.
- Check: the test names in ## Test Plan are the behaviour contract; review those and the verification report, not the prose below.

## Diagrams

Colours: green = new, yellow = changed, red = removed, plain = unchanged.

```mermaid
---
title: A playlist video no longer listed on YouTube, per pass
---
stateDiagram-v2
    Listed --> Kept: unlisted and (favorite or keep_removed_videos and Downloaded), not Unavailable/Discarded
    Listed --> Removed: unlisted otherwise
    Kept --> Kept: still unlisted and still stays
    Kept --> Listed: back in the YouTube playlist
    Kept --> Removed: still unlisted, no longer stays (unfavorited, setting off, discarded, not downloaded)
    class Kept changed
    classDef new fill:#d4f5d4,stroke:#2e7d32,color:#000
    classDef changed fill:#fff1c2,stroke:#b58900,color:#000
    classDef removed fill:#f8d4d4,stroke:#c62828,stroke-dasharray:4,color:#000
```

```mermaid
---
title: playlists table
---
erDiagram
    playlists {
        TEXT id PK
        INTEGER categorization_enabled
        INTEGER keep_removed_videos "new, NOT NULL DEFAULT 0"
    }
    playlist_videos {
        INTEGER kept
    }
    playlists ||--o{ playlist_videos : has
    class playlists changed
    classDef new fill:#d4f5d4,stroke:#2e7d32,color:#000
    classDef changed fill:#fff1c2,stroke:#b58900,color:#000
    classDef removed fill:#f8d4d4,stroke:#c62828,stroke-dasharray:4,color:#000
```

## Types & Signatures

```sql
-- migrations/0040_playlist_keep_removed_videos.sql
-- Whether a playlist keeps its downloaded videos once they leave the YouTube playlist.
ALTER TABLE playlists ADD COLUMN keep_removed_videos INTEGER NOT NULL DEFAULT 0;
```

```rust
// src/infrastructure/shared/sqlite_migrations.rs
const PLAYLIST_KEEP_REMOVED_VIDEOS_SQL: &str =
    include_str!("../../../migrations/0040_playlist_keep_removed_videos.sql");
// registered as the next `M::up(..)`
```

```rust
// src/domain/playlist/playlist.rs
pub struct Playlist {
    // ...existing fields
    /// Keeps a downloaded video once it leaves the YouTube playlist.
    pub keep_removed_videos: bool, // `false` in `Playlist::create`
}

impl Playlist {
    pub fn with_keep_removed_videos(self, keep_removed_videos: bool) -> Self;
}
```

```rust
// src/domain/playlist/playlist_settings_change.rs
pub struct PlaylistSettingsChange {
    // ...existing fields
    pub keep_removed_videos: Option<bool>, // counted by `is_empty`
}
```

```rust
// src/domain/playlist/playlist_view.rs
pub struct PlaylistView {
    // ...existing fields
    pub keep_removed_videos: bool,
}
```

```rust
// src/domain/video/video.rs
impl Video {
    /// Whether it stays in a source that no longer lists it: a favorite, or
    /// a Downloaded video when `keep_downloaded`; never Unavailable or Discarded.
    pub fn stays_when_unlisted(&self, keep_downloaded: bool) -> bool;
}
```

```rust
// src/domain/services/playlist_video_reconciler.rs (private helper, replaces `is_favorite_now`)
impl PlaylistVideoReconciler {
    /// Whether `video` stays though unlisted, by the pass's copy or the one
    /// stored now (it may have been favorited, discarded or downloaded since).
    fn stays_now(&self, playlist: &Playlist, video: &Video) -> anyhow::Result<bool>;
}
```

```ts
// web/src/lib/keptVideos.ts
/** Whether unfavoriting `video` gets it removed, with its files, at the next sync. */
export function unfavoriteDeletesKept(
  video: Pick<Video, 'kept' | 'status'>,
  keepsRemovedVideos: boolean,
): boolean
```

```ts
// web/src/api/types.ts
export interface PlaylistListItem { /* ... */ keep_removed_videos: boolean }
// web/src/api/client.ts
export interface UpdatePlaylistRequest { /* ... */ keep_removed_videos?: boolean }
```

## Call Stack

Reconcile (recurring, initial, on demand):

1. `ReconcilePlaylistTask::run` / `PlaylistCreated` subscriber / `POST /api/playlists/{id}/reconcile` → `PlaylistVideoReconciler::{reconcile, initial_reconcile, force_reconcile}(id)`
2. → `reconcile_playlist(&playlist, on_listing_failure)` → `sync_membership_with_youtube(&playlist, ..)`
3. → known listed videos: `refresh_known_video(..)` (unchanged: a kept one back in the listing is saved `listed_at(position, now)`, no longer kept)
4. → `keep_or_remove_videos_not_in(&playlist, &stored, &current_ids, last_listed_position)`
   - per unlisted `(pv, video)`: `stays_now(&playlist, video)` → `video_repository.find(&video.id)` → `[video, stored].any(|v| v.stays_when_unlisted(playlist.keep_removed_videos))`
   - stays → `playlist_video_repository.save(&pv.keep(position, now))`, positions after `last_listed_position` in previous order
   - otherwise → `remove_video(&playlist, video)` (unchanged: remembers a Discarded one, deletes rows, publishes `VideoRemovedFromPlaylist`)

Update setting:

1. `PATCH /api/playlists/{id}` handler → `PlaylistSettingsChange { keep_removed_videos: request.keep_removed_videos, .. }` (the "nothing to update" message names it too)
2. → `run_blocking` → `PlaylistUpdater::update_settings(id, change)` → `apply_settings` → `playlist.with_keep_removed_videos(..)` → `PlaylistRepository::update(&playlist)`
3. → `PlaylistResponse::from(playlist)` with `keep_removed_videos`

List: `GET /api/playlists` → `PlaylistViewSearcher` copies `playlist.keep_removed_videos` into `PlaylistView` → `PlaylistListItemResponse`.

Web UI:

1. `EditPlaylistForm` submit → when `playlist.keep_removed_videos && !keepRemoved` → `ConfirmDialog` → confirm → `onSave({ keep_removed_videos: false, ...others })` → `updatePlaylist(id, body)` (`PATCH`); cancel → nothing sent, dialog stays.
2. `PlaylistDetail` → per video `unfavoriteDeletesKept(video, playlist.keep_removed_videos)` → passed to `VideoGrid` (card menu) and `WatchView` → `VideoDetail` (`FavoriteButton`) and `VideoListPane` (`VideoActionsMenu`), which pass `kept: { sourceName }` (the confirmation) only when it deletes; the "Kept" badge still follows `video.kept`. Channel pages keep today's behaviour.

## Test Plan

### 1. Through the entry point

Behaviour: a playlist keeping removed videos keeps its downloaded ones (`src/application/tasks/reconcile_playlist_task/tests.rs`)
- `it_should_keep_a_downloaded_video_removed_from_a_playlist_keeping_removed_videos`: the non-favorite downloaded video stays stored with its episode number, its row is `kept` after the listed ones, no event in the outbox.
- `it_should_keep_a_video_kept_by_the_playlist_across_later_passes`: a second pass leaves the kept row and video unchanged, no event.
- `it_should_list_a_video_kept_by_the_playlist_again_once_back_on_youtube`: back at position 1, its single row is not kept and at position 1; no new video stored, no `VideoAddedToPlaylist`.
- `it_should_keep_an_unfavorited_downloaded_video_if_playlist_keeps_removed_videos`: a kept, no-longer-favorite downloaded video stays kept.
- `it_should_keep_a_downloaded_video_that_became_private_if_playlist_keeps_removed_videos`: an item now private stays kept.

Behaviour: a playlist keeping removed videos still removes what isn't downloaded (same module)
- `it_should_remove_a_video_not_downloaded_yet_if_playlist_keeps_removed_videos`: a Pending video is deleted and `VideoRemovedFromPlaylist` (not downloaded) published.
- `it_should_remove_an_unavailable_video_if_playlist_keeps_removed_videos`: deleted, not kept.
- `it_should_remove_and_remember_a_discarded_video_if_playlist_keeps_removed_videos`: deleted, its YouTube id remembered as discarded; the same for a kept video discarded before the pass.

Behaviour: turning the setting off releases kept videos (same module)
- `it_should_remove_kept_videos_not_favorite_once_playlist_stops_keeping_removed_videos`: kept non-favorite A deleted with `VideoRemovedFromPlaylist` marked downloaded; kept favorite B stays kept.

Behaviour: the setting through the API (`src/application/http/playlists/tests.rs`)
- `it_should_turn_on_keeping_removed_videos_of_a_playlist`: `PATCH` with only `keep_removed_videos: true` answers the playlist with it `true`; stored so; other fields unchanged.
- `it_should_turn_off_keeping_removed_videos_of_a_playlist`: `false` stored and returned; kept rows unchanged.
- `it_should_create_a_playlist_not_keeping_removed_videos`: the created response has `keep_removed_videos: false`.
- `it_should_list_playlists_with_their_keep_removed_videos_setting`: the listed item carries the stored value.
- the existing nothing-to-update test asserts the message naming the new field.

Behaviour: the option in the Edit Playlist dialog (`web/src/components/EditPlaylistDialog.test.tsx`)
- `shows Keep videos removed from YouTube on for a playlist keeping them`
- `sends keep_removed_videos when turned on, without asking`: body is `{ keep_removed_videos: true }`, dialog closes.
- `asks before turning off keeping removed videos, and sends it once confirmed`: confirmation names deletion of non-favorite kept videos at the next sync; body `{ keep_removed_videos: false }`.
- `sends nothing and stays open when turning it off is cancelled`

Behaviour: unfavoriting a kept video in a playlist keeping removed videos (`web/src/components/PlaylistDetail.test.tsx`)
- `unfavorites a kept, downloaded video without asking when the playlist keeps removed videos`: from the detail pane, `DELETE /api/videos/{id}/favorite` sent with no confirmation; "Kept" badge still shown.
- `unfavorites from a kept card's menu without asking when the playlist keeps removed videos`
- `asks before unfavoriting a kept video not downloaded yet when the playlist keeps removed videos`

### 2. Real adapters

`src/infrastructure/repositories/sqlite_playlist_repository.rs`
- `it_should_round_trip_the_playlists_keep_removed_videos_setting`: insert then update; `find` returns it.

`src/infrastructure/shared/sqlite_migrations.rs`
- `it_should_start_stored_playlists_not_keeping_removed_videos_when_migrating`: a playlist stored before 0040 reads `keep_removed_videos = 0`.

### 3. Below the entry point

`web/src/lib/keptVideos.test.ts` (supports the unfavorite behaviour)
- `deletes a kept video when the playlist doesn't keep removed videos`
- `keeps a kept, downloaded video when the playlist keeps removed videos`
- `deletes a kept video not downloaded yet even when the playlist keeps removed videos`
- `never deletes a video that isn't kept`

### 4. End to end

`e2e-tests/tests/keepRemovedVideos.spec.js`
- `keep videos removed from YouTube: a removed video stays kept, and turning it off removes it`: add a fixture playlist with two videos, turn the option on in its settings, take one video out on the fake YouTube, Sync: it is still listed with "Kept" and plays; turn the option off, confirm, Sync: it is gone.
