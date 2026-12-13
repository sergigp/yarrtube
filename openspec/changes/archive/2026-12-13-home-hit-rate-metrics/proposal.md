## Why

The home was reworked to learn from the owner's habits ("New for you", the wildcard, mood rows, ranked rows), but nothing shows whether it works, or whether later tuning helps or hurts. The owner agreed on one main measure, the home hit rate, and four supporting ones, and needs to see them over the last weeks.

## What Changes

- New endpoint `GET /api/home/metrics?weeks=<1..25, default 8>`, computed on request from the recorded signals: per week (rolling 7-day windows ending now, newest first) the home visits and the hits; for the whole window the clicked card positions, the hits per row, the ignored share of "New for you" and the catch-up delay of the 5 sources with the highest affinity.
- A visit is a **hit** when a play started from one of its home cards, not a rewatch, itself played at least half the video's duration or 8 minutes within 12 hours of starting. A manual or bulk mark is never a hit, and neither is a play that only resumes a video past its half or up to watched.
- What the signals change records falls short in four places, so plays, progress reports and rows record a little more:
  - each progress report of a play carries **`played_seconds`**, the seconds the player actually played (its played ranges summed), and the play keeps the most: positions alone cannot tell watching from resuming or seeking, so a "Continue watching" play resumed past 50% would be a hit after seconds;
  - each play records **when it got engaged** (played half or 8 minutes): without it the 12-hour limit cannot be checked, since a play only keeps its furthest position;
  - each play records whether it is a **rewatch**: the video was already watched when it started, or the latest earlier play of its YouTube video was a rewatch that never made it watched again (a rewatch unwatches the video as soon as it starts, so its second sitting starts on an unwatched video);
  - the wildcard card records its impressions and plays with the new row **`wildcard`** (its position still its place in "New for you"): its place is not fixed, so the row and position alone cannot say which card was the wildcard.
- New Settings section **"Home insights"** at `/settings/home-insights`: this week's hit rate as a large number next to last week's, with their counts; an 8-week trend of bars; small tables for hits per row, clicked positions, the ignored top-row share and the catch-up delay; a plain "not enough data yet" state under 5 visits; loading and error states. No charting dependency: bars are plain styled elements.
- Docs: `doc/HOME.md` gets a short "Home insights" note, `doc/ARCHITECTURE.md` mentions the metrics.

## Capabilities

### New Capabilities
- `home-metrics`: the home hit rate and its supporting measures, how each is computed and the endpoint serving them.

### Modified Capabilities
- `home-signals`: the `wildcard` row for impressions and plays; a play records whether it is a rewatch (a rewatch picked up again included), how much it played and when it got engaged; progress reports take `played_seconds`.
- `web-ui`: the "Home insights" Settings section and page; the wildcard card's impressions and plays use row `wildcard`; progress reports of a play carry `played_seconds`.
- `e2e-tests`: coverage of the "Home insights" page.

## Complexity

**Level:** medium · read-only calculations over existing tables plus two small migrations, a new progress field and a new page; the engagement and rewatch rules and the week bucketing are the part to review closely.

## Evidence

- Phone-width (390 px) screenshots of "Home insights" in light and dark themes, with data (seeded locally) and in its "not enough data yet" state.
- A `GET /api/home/metrics?weeks=8` response against a locally seeded database.
- A terminal session against the local server: a play resumed past half with `played_seconds` 15 stays unengaged, one with `played_seconds` 480 is engaged; a rewatch picked up again is recorded as a rewatch (the `video_plays` rows shown with `sqlite3`).

## Manual checks for the reviewer

- On a real phone, "Home insights" reads well at a glance (the big rate, the trend bars, the tables): visual judgement on a touch device, which headless mobile emulation and screenshots do not give.
