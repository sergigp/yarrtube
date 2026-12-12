## Why

The home was reworked to learn from the owner's habits ("New for you", the wildcard, mood rows, ranked rows), but nothing shows whether it works, or whether later tuning helps or hurts. The owner agreed on one main measure, the home hit rate, and four supporting ones, and needs to see them over the last weeks.

## What Changes

- New endpoint `GET /api/home/metrics?weeks=<1..25, default 8>`, computed on request from the recorded signals: per week (rolling 7-day windows ending now, newest first) the home visits and the hits; for the whole window the clicked card positions, the hits per row, the ignored share of "New for you" and the catch-up delay of the 5 sources with the highest affinity.
- A visit is a **hit** when a play started from one of its home cards, of a video not already watched, reached half the video's duration or made it watched through playback within 12 hours of starting. A manual or bulk mark is never a hit.
- What the signals change records falls short in three places, so plays and rows record a little more (nothing new is collected):
  - each play records **when it first reached half** the video's known duration or made it watched: without it the 12-hour limit cannot be checked, since a play only keeps its furthest position;
  - each play records whether the video was **already watched** when it started: a rewatch unwatches the video as soon as it starts, so it cannot be told apart afterwards;
  - the wildcard card records its impressions and plays with the new row **`wildcard`** (its position still its place in "New for you"): its place is not fixed, so the row and position alone cannot say which card was the wildcard.
- New Settings section **"Home insights"** at `/settings/home-insights`: this week's hit rate as a large number next to last week's, with their counts; an 8-week trend of bars; small tables for hits per row, clicked positions, the ignored top-row share and the catch-up delay; a plain "not enough data yet" state under 5 visits; loading and error states. No charting dependency: bars are plain styled elements.
- Docs: `doc/HOME.md` gets a short "Home insights" note, `doc/ARCHITECTURE.md` mentions the metrics.

## Capabilities

### New Capabilities
- `home-metrics`: the home hit rate and its supporting measures, how each is computed and the endpoint serving them.

### Modified Capabilities
- `home-signals`: the `wildcard` row for impressions and plays; a play records whether its video was already watched and when it first reached half its duration.
- `web-ui`: the "Home insights" Settings section and page; the wildcard card's impressions and plays use row `wildcard`.
- `e2e-tests`: coverage of the "Home insights" page.

## Complexity

**Level:** medium · read-only calculations over existing tables plus one small migration and a new page; the hit rules and week bucketing are the part to review closely.

## Evidence

- Phone-width (390 px) screenshots of "Home insights" in light and dark themes, with data (seeded locally) and in its "not enough data yet" state.
- A `GET /api/home/metrics?weeks=8` response against a locally seeded database.

## Manual checks for the reviewer

- On a real phone, "Home insights" reads well at a glance (the big rate, the trend bars, the tables): visual judgement on a touch device, which headless mobile emulation and screenshots do not give.
