# Proposal

## Why

GitHub issue #235: a user loses downloaded videos when they leave a tracked YouTube playlist (taken out, deleted or made private), and can't turn that off. Favorites already survive, but only when starred before they disappear.

## What Changes

- A playlist gets a setting, `keep_removed_videos` ("Keep videos removed from YouTube"), off by default and for every existing playlist.
- With it on, a reconcile pass keeps a **downloaded** video that is no longer listed in the YouTube playlist, the way favorites are kept today: same `kept` state, "Kept" badge, files and episode number protected, placed after the listed videos. Not-yet-downloaded, Unavailable and Discarded videos are still removed.
- A kept video that comes back to the YouTube playlist becomes a normal listed video again (already true for kept favorites).
- Turning the setting off makes the next sync remove the kept videos that aren't favorites, with their files.
- `PATCH /api/playlists/{id}` accepts `keep_removed_videos`; playlist responses (create and list) include it.
- Web UI: a "Keep videos removed from YouTube" option in the playlist's settings dialog; turning it off asks for confirmation first. In a playlist keeping removed videos, unfavoriting a kept, downloaded video no longer warns that its files will be deleted.
- e2e: the fake YouTube gains a way for a spec to take a video out of a fixture playlist.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `playlist-reconciliation`: removed-video cleanup keeps downloaded videos of a playlist keeping removed videos; turning the setting off releases them.
- `playlist-crud`: new `keep_removed_videos` setting: default, update, listed and created responses.
- `web-ui`: option in the Edit Playlist dialog with a confirmation when turned off; the unfavorite-kept confirmation is skipped when unfavoriting doesn't delete.
- `e2e-tests`: the fake YouTube can take a video out of a fixture playlist; coverage of the keep-removed-videos flow.

## Complexity

**Level:** medium · one reconcile rule plus a new playlist setting across schema, API and UI, and a mutable fake YouTube for e2e.

## Evidence

- Screenshot of the Edit Playlist dialog with the "Keep videos removed from YouTube" option, and of the confirmation shown when turning it off.
- Screenshot of a playlist page showing a non-favorite video badged "Kept" after it left the (fake) YouTube playlist.
- The e2e run output with the new spec passing.
