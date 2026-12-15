## Review

- Opening the CodelyTV channel page plays a ~3 s CSS "side cannons" confetti over its content area: open `/channels/@codelytv` and ~90 green/yellow/blue/… pieces shoot up from both edges, fall and fade; any other channel shows nothing.
- Match on the YouTube channel id `UC9IKtxn9AIGelnYmwYr0Lxw` (decided, Q1 = a), not on the `@handle`; so `GET /api/channels` items gain `youtube_channel_id`, the one backend change.
- Ends on a timer (~3 s after mount, then unmounted), not on `animationend`: deterministic and testable with fake timers.
- Replays because the overlay mounts with the page (keyed by channel id): every open, not once per session (decided in the brief).
- Changed types: `ChannelView`, `ChannelListItemResponse`, TS `ChannelListItem`. New: `Confetti` component, `lib/confetti.ts` (`celebratesChannel`, `confettiPieces`), `usePrefersReducedMotion` hook.
- Storage/schema: none (the id is already stored). Public API: additive field on `GET /api/channels`.
- Out of scope: configuring it (other channels, settings), playlists, Home, any other page.
- Assumed: overlay covers the channel page's content area, not the sidebar (as the screenshots show); a switch from another channel straight to CodelyTV also plays it; the e2e fake CodelyTV channel gets a non-CodelyTV handle (`@yarrtubecodely`) so the e2e test proves the id match.
- Assumed: the overlay is `role="img"` named "Confetti" plus `aria-hidden`, so tests find it with `{ hidden: true }` (repo lint forbids test ids) while screen readers skip it.
- Risks: fidelity to the design canvas is visual judgement (reviewer's manual check); the `matchMedia` test stub matches every unknown query on desktop, so it must learn the reduced-motion query or desktop tests would skip the confetti.
- Decided while building: tests find the overlay with `getByLabelText('Confetti')`, not `getByRole('img', { name, hidden: true })`: Testing Library computes an empty accessible name for an `aria-hidden` element, so the role query never matches it by name. The e2e spec uses `getByLabel('Confetti', { exact: true })` (a plain substring also matches the channel's "Actions for …" button).
- Decided while building: the Verification tasks that add the real `@CodelyTV` can't run (no YouTube API key); they were run against the e2e fake CodelyTV channel (`@yarrtubecodely`, same id) in the real Docker image and Chromium instead: screenshots at ~250 ms and ~2 s show pieces leaving both side edges of the content area in the palette, gone by ~3.5 s; another channel and `prefers-reduced-motion: reduce` showed no confetti element.
- Check: the test names in ## Test Plan are the behaviour contract; review those and the verification report, not the prose below.

## Types & Signatures

```rust
// src/domain/channel/channel_view.rs
pub struct ChannelView {
    pub id: ChannelHandle,
    pub name: String,
    pub youtube_channel_id: String, // new, copied from Channel
    // …existing fields unchanged
}
```

```ts
// web/src/api/types.ts
export interface ChannelListItem {
  // …existing fields
  /** The channel's YouTube id (`UC…`), stable across handle and name changes. */
  youtube_channel_id: string
}
```

```ts
// web/src/lib/confetti.ts
export const CODELYTV_CHANNEL_ID = 'UC9IKtxn9AIGelnYmwYr0Lxw'
export const CONFETTI_COLORS: readonly string[] // #3fa168 #5cc085 #f5c542 #4f8ff7 #f1f1f1 #e8743b #c86bd9
export const CONFETTI_DURATION_MS: number // ~3000

export interface ConfettiPiece {
  side: 'left' | 'right'
  shape: 'square' | 'strip' | 'dot'
  color: string
  delayMs: number // 0–220
  // launch angle/speed, drift, spin, size: whatever the CSS keyframes read as custom properties
}

/** Whether the channel with this YouTube id gets the confetti. */
export function celebratesChannel(youtubeChannelId: string): boolean;
/** About 90 pieces, split between both cannons; `random` returns [0, 1). */
export function confettiPieces(random: () => number): ConfettiPiece[];
```

```ts
// web/src/hooks/usePrefersReducedMotion.ts
export const REDUCED_MOTION_QUERY = '(prefers-reduced-motion: reduce)'
export function usePrefersReducedMotion(): boolean; // over useMediaQuery
```

```tsx
// web/src/components/Confetti.tsx
/** A one-shot confetti overlay over its positioned parent; never intercepts pointer input. */
export function Confetti(): JSX.Element | null;
```

```ts
// web/src/test/viewport.ts
export const viewport: { desktop: boolean; phoneLandscape: boolean; reducedMotion: boolean }
/** Runs the calling `describe`'s tests with reduced motion preferred. */
export function preferReducedMotion(): void;
```

```css
/* web/src/index.css */
@keyframes confetti-cannon { /* launch up from the side, fall with gravity, drift, flutter, fade; driven by per-piece custom properties */ }
```

## Call Stack

List channels:
- `list_channels(State<ChannelViewSearcher>)` → `ChannelViewSearcher::search_all()` → `channel_view(channel, …)` sets `youtube_channel_id: channel.youtube_channel_id` → `ChannelListItemResponse::from(view)` adds `youtube_channel_id`.

Open a channel page:
- `ChannelDetail` (route `/channels/:id`) → `useChannels()` → `channel = channels.find(id)`
- → if `celebratesChannel(channel.youtube_channel_id)`: render `<Confetti key={id} />` inside the page's root container (made `relative`)
- `Confetti` → `usePrefersReducedMotion()`: true → `null`
- → otherwise `useState(() => confettiPieces(Math.random))`, renders an `absolute inset-0 pointer-events-none overflow-hidden` container (`role="img"`, `aria-label="Confetti"`, `aria-hidden`) with one span per piece animated by `confetti-cannon`
- → `useEffect`: `setTimeout(CONFETTI_DURATION_MS)` → state `done` → returns `null`; cleared on unmount.

## Test Plan

1. Through the entry point

Listed channels carry their YouTube channel id:
- `application/http/channels/tests.rs` `it_should_list_channels_with_their_youtube_channel_id`: a channel stored with YouTube id `UC9IKtxn9AIGelnYmwYr0Lxw` is listed with `youtube_channel_id` = that id (whole `ChannelListItemResponse`).

Confetti plays on the CodelyTV channel page (`web/src/components/ChannelDetail.test.tsx`, then `web/src/App.test.tsx`):
- `plays confetti when the CodelyTV channel page opens`: channel with `youtube_channel_id` CodelyTV's → the "Confetti" image is shown next to the channel header, found only with `{ hidden: true }` (absent from the accessibility tree).
- `shows no confetti on another channel's page`: a channel named "CodelyTV" with handle `@codelytv` but another YouTube id → no "Confetti".
- `shows no confetti if reduced motion is preferred`: with `preferReducedMotion()`, CodelyTV page → no "Confetti", header still shown.
- `App.test.tsx` `plays the confetti again when the CodelyTV channel page is reopened`: open CodelyTV from the sidebar (confetti), open another channel from the sidebar (none), back to CodelyTV (confetti again).

Confetti ends by itself (`web/src/components/ChannelDetail.test.tsx`):
- `ends the confetti by itself`: fake timers; confetti shown, after `CONFETTI_DURATION_MS` it is gone and the channel header is still shown.

3. Below the entry point (`web/src/lib/confetti.test.ts`, supports "Confetti plays on the CodelyTV channel page")
- `celebrates only the CodelyTV channel`: `true` for `UC9IKtxn9AIGelnYmwYr0Lxw`, `false` for another id and for `@codelytv`.
- `shoots about 90 pieces from both cannons`: about 90 pieces, both sides used, squares, strips and dots all present (seeded `random`).
- `colours every piece from the confetti palette`: every colour is one of `CONFETTI_COLORS`.
- `starts every piece within 220 ms`: every `delayMs` in [0, 220].

4. End to end (`e2e-tests/tests/channelConfetti.spec.js`)
- `channel confetti: plays on the CodelyTV channel page, lets clicks through, ends and replays`: add the fake CodelyTV channel (`CODELYTV_CHANNEL`), open its page → confetti visible; click a page control while it plays and see its effect (Playwright fails the click if the overlay intercepts it); confetti gone within ~5 s; go home and back → confetti visible again.
