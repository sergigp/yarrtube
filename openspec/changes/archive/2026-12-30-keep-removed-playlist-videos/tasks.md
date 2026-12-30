# Tasks

## Walking skeleton

- [x] Create every type and signature of design.md's `## Types & Signatures`, in the files it names: migration `0040_playlist_keep_removed_videos.sql` (whole) registered in `sqlite_migrations.rs`; `keep_removed_videos` on `Playlist` (`false` in `create`, `with_keep_removed_videos`), `PlaylistView`, `PlaylistSettingsChange` (in `is_empty`); `SqlitePlaylistRepository` reading and writing the column; `Video::stays_when_unlisted` returning `self.is_favorite() && !self.is_skipped()` (today's rule, setting ignored); `stays_now` replacing `is_favorite_now` with the same result; `keep_removed_videos` on `UpdatePlaylistRequest`, `PlaylistResponse` and `PlaylistListItemResponse` DTOs, the handler passing it into the change; web `PlaylistListItem.keep_removed_videos`, `UpdatePlaylistRequest.keep_removed_videos?`, `aPlaylist` builder default `false`, `web/src/lib/keptVideos.ts` with `unfavoriteDeletesKept` returning `video.kept`. Update existing expected values (playlist responses, rows) with the `false` default. Done when `cargo build` succeeds and `scripts/run-tests.sh --lint --arch --web --rust` passes, with no new test.

## Behaviour

- [x] A playlist keeping removed videos keeps its downloaded ones: `it_should_keep_a_downloaded_video_removed_from_a_playlist_keeping_removed_videos`, `it_should_keep_a_video_kept_by_the_playlist_across_later_passes`, `it_should_list_a_video_kept_by_the_playlist_again_once_back_on_youtube`, `it_should_keep_an_unfavorited_downloaded_video_if_playlist_keeps_removed_videos`, `it_should_keep_a_downloaded_video_that_became_private_if_playlist_keeps_removed_videos` (`src/application/tasks/reconcile_playlist_task/tests.rs`).
- [x] A playlist keeping removed videos still removes what isn't downloaded: `it_should_remove_a_video_not_downloaded_yet_if_playlist_keeps_removed_videos`, `it_should_remove_an_unavailable_video_if_playlist_keeps_removed_videos`, `it_should_remove_and_remember_a_discarded_video_if_playlist_keeps_removed_videos`.
- [x] Turning the setting off releases kept videos: `it_should_remove_kept_videos_not_favorite_once_playlist_stops_keeping_removed_videos`.
- [x] The setting through the API (`src/application/http/playlists/tests.rs`): `it_should_turn_on_keeping_removed_videos_of_a_playlist`, `it_should_turn_off_keeping_removed_videos_of_a_playlist`, `it_should_create_a_playlist_not_keeping_removed_videos`, `it_should_list_playlists_with_their_keep_removed_videos_setting`, and the nothing-to-update message naming `keep_removed_videos`.
- [x] The option in the Edit Playlist dialog (`web/src/components/EditPlaylistDialog.test.tsx`): `shows Keep videos removed from YouTube on for a playlist keeping them`, `sends keep_removed_videos when turned on, without asking`, `asks before turning off keeping removed videos, and sends it once confirmed`, `sends nothing and stays open when turning it off is cancelled`.
- [x] Unfavoriting a kept video in a playlist keeping removed videos (`web/src/components/PlaylistDetail.test.tsx`): `unfavorites a kept, downloaded video without asking when the playlist keeps removed videos`, `unfavorites from a kept card's menu without asking when the playlist keeps removed videos`, `asks before unfavoriting a kept video not downloaded yet when the playlist keeps removed videos`; with `web/src/lib/keptVideos.test.ts`: `deletes a kept video when the playlist doesn't keep removed videos`, `keeps a kept, downloaded video when the playlist keeps removed videos`, `deletes a kept video not downloaded yet even when the playlist keeps removed videos`, `never deletes a video that isn't kept`.

## Adapters

- [x] `SqlitePlaylistRepository`: `it_should_round_trip_the_playlists_keep_removed_videos_setting`.
- [x] Migrations: `it_should_start_stored_playlists_not_keeping_removed_videos_when_migrating` (`src/infrastructure/shared/sqlite_migrations.rs`).

## End to end

- [x] Fake YouTube playlist changes: add a fixture playlist with two videos to `e2e-tests/fake-youtube/catalogue.json` (exported by name in `e2e-tests/helpers/fakeYoutube.js`), a control route on `e2e-tests/fake-youtube/youtube-stub.js` that takes a video out of a fixture playlist's `playlistItems` listing and one that undoes every change, a helper calling them, and the reset run before each test in `e2e-tests/helpers/fixtures.js`. Document them in `e2e-tests/README.md`. Done when an existing e2e spec still passes and the stub, called by hand, lists the playlist without the video until reset.
- [x] `e2e-tests/tests/keepRemovedVideos.spec.js`: `keep videos removed from YouTube: a removed video stays kept, and turning it off removes it`.

## Documentation

- [x] README.md: next to the favorites line, say a playlist can keep every downloaded video that leaves its YouTube playlist ("Keep videos removed from YouTube" in its settings), and that Discard deletes a kept video.

## Verification

- [x] Run `cargo build`, `scripts/run-tests.sh --lint` and `scripts/run-tests.sh --arch --web --rust --e2e`; all pass.
- [x] API against the real program: start `scripts/run-local.sh --port <free port> --fresh-videos`, add a playlist with `POST /api/playlists`, then `PATCH /api/playlists/{id}` with `{"keep_removed_videos": true}`; assert the response and `GET /api/playlists` show `keep_removed_videos: true`, and `PATCH` with `{}` answers 400 naming the setting. Stop the server and delete `yarrtube.sqlite3` and the fresh videos dir.
- [x] Dialog in a headless browser (Playwright MCP) on the same server: open the playlist's settings, assert the "Keep videos removed from YouTube" option, turn it on and save (network shows `PATCH` with `{"keep_removed_videos":true}`), reopen, turn it off, save, assert the confirmation text, cancel (no request), save again and confirm (request sent); take a screenshot of the dialog and of the confirmation.
