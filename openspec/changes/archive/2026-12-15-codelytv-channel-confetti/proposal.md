## Why

A small easter egg for a channel the user follows: opening the CodelyTV channel page celebrates it with a short confetti burst. Purely cosmetic.

## What Changes

- `GET /api/channels` list items gain `youtube_channel_id` (the channel's `UC…` id, already stored), so the web UI can recognise a channel by its stable YouTube id.
- Every time the CodelyTV channel page (`/channels/:id`, YouTube channel id `UC9IKtxn9AIGelnYmwYr0Lxw`) opens, a ~3 s "side cannons" confetti animation plays over the page's content area, then removes itself. CSS only, no new npm dependency.
- The overlay never blocks clicks, is hidden from screen readers, and is not shown when the browser prefers reduced motion.
- Every other channel page is unchanged.
- The e2e fake YouTube catalogue gains a channel with CodelyTV's YouTube id, so the end-to-end suite can open its page.

## Capabilities

### New Capabilities

- `channel-confetti`: the confetti easter egg on the CodelyTV channel page.

### Modified Capabilities

- `channel-crud`: listed channels include their YouTube channel id.
- `e2e-tests`: coverage of the confetti on the CodelyTV channel page.

## Complexity

**Level:** low · one additive field on a list response plus a self-contained web component; no schema change.

## Evidence

Two screenshots of the CodelyTV channel page in a browser, one during the burst (~250 ms) and one during the fall (~2 s), next to the design's attached screenshots; and one of another channel's page with no confetti.

## Manual checks for the reviewer

- Visual fidelity to the approved design canvas ("Channel page · confetti on enter", side cannons): how the burst and fall look and feel is visual judgement no tool asserts.
