## Walking skeleton

- [ ] Create every type and signature of design.md's `## Types & Signatures` and wire them: `youtube_channel_id` on `ChannelView` (set from the channel in `ChannelViewSearcher`) and on `ChannelListItemResponse` (from the view); `youtube_channel_id` on TS `ChannelListItem` with a default in the `aChannel` builder (`web/src/test/helpers.tsx`) and `some_channel_list_item_response()` updated to the stored `"UC123"`; `web/src/lib/confetti.ts` (constants, `celebratesChannel` returning `false`, `confettiPieces` returning `[]`); `usePrefersReducedMotion`; `Confetti` rendering `null`; `ChannelDetail` rendering `<Confetti key={id} />` when `celebratesChannel(...)`; `viewport.reducedMotion` + `preferReducedMotion()` with `matchesQuery` answering `REDUCED_MOTION_QUERY` from it (reset in `setup.ts`'s `afterEach`); an empty `confetti-cannon` keyframe in `index.css`; in `e2e-tests/fake-youtube/catalogue.json` a channel `UC9IKtxn9AIGelnYmwYr0Lxw` / `@yarrtubecodely` with one new fixture video, exported as `CODELYTV_CHANNEL` from `e2e-tests/helpers/fakeYoutube.js`. Done when `cargo build` succeeds and `scripts/run-tests.sh --lint --arch --web --rust` passes, no new tests.

## Behaviour

- [ ] Listed channels carry their YouTube channel id: `it_should_list_channels_with_their_youtube_channel_id`.
- [ ] Confetti plays on the CodelyTV channel page: `plays confetti when the CodelyTV channel page opens`, `shows no confetti on another channel's page`, `shows no confetti if reduced motion is preferred`, `plays the confetti again when the CodelyTV channel page is reopened` (App.test.tsx); with group 3's `celebrates only the CodelyTV channel`, `shoots about 90 pieces from both cannons`, `colours every piece from the confetti palette`, `starts every piece within 220 ms`. Includes the real "side cannons" keyframes and piece styling per the design canvas and the attached screenshots.
- [ ] Confetti ends by itself: `ends the confetti by itself`.

## End to end

- [ ] `e2e-tests/tests/channelConfetti.spec.js`: `channel confetti: plays on the CodelyTV channel page, lets clicks through, ends and replays`.

## Verification

- [ ] Run `cargo build`, `scripts/run-tests.sh --lint` and `scripts/run-tests.sh --arch --web --rust --e2e`; all pass.
- [ ] Look against the design: start `scripts/run-local.sh` on a free port with fresh videos, add `@CodelyTV` through `POST /api/channels` (video limit 1), open its page in the Playwright browser and take screenshots at ~250 ms and ~2 s; assert pieces leave from both side edges of the content area, use the palette and are gone by ~3.5 s; compare with `01-side-250ms.png` / `02-side-2000ms.png` in the task's attachments.
- [ ] Other channel and reduced motion against the real program: on the same local server, add another channel and open its page (no confetti element in the DOM); emulate `prefers-reduced-motion: reduce` in the Playwright browser and open the CodelyTV page (no confetti element in the DOM, page usable). Then stop the server and delete `yarrtube.sqlite3` and the fresh videos dir.
