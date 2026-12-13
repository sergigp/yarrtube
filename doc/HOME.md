# Home

The home page picks videos from your library for you. It is all plain
arithmetic on what you do in Yarrtube, nothing sent anywhere. With
[AI tagging](AI.md#tagging) on, it also uses each video's mood and topics.

## Sections

From top to bottom; a video shows in one section only, and a section with
nothing to show is left out.

| Section | What it holds | Order |
|---|---|---|
| **New for you** | Up to 8 fresh videos from sources you keep up with, one of them a wildcard | Best score first |
| **🎧 Just listen** | Up to 6 unwatched videos that work with audio only | Best score first |
| **🧠 Focus** | Up to 6 unwatched videos that need your attention | Best score first |
| **Continue watching** | Up to 3 videos you started and played in the last 5 days | Last played first |
| **More about \<category\>** | Up to 3 categories with the most unwatched videos, 6 videos each | Best score first |
| **Quick watches** | Up to 6 unwatched videos under 15 minutes | Best score first |
| **Latest videos** | Your 18 newest downloads not shown above | Newest first |

## How much you like a source

Each channel and playlist has an affinity from 0 to 1, from its 20 most
recent videos published in the last 90 days:

- A video counts as watched when you played it to 90%, marked it watched on
  its own, or got at least halfway. Marking a whole channel, playlist or
  category watched does not count, and neither does a watch synced from Plex.
- Watching soon after publication counts for more, and so does a favorite.
- An abandoned or discarded video counts against the source.
- Unwatched videos published less than 48 hours ago are not counted yet.
- Recent videos weigh more: a video 30 days old weighs half.

A source is **followed** from an affinity of 0.35.

A video's **score** is its source's affinity × its freshness (halved every
72 hours since publication) × how little you have ignored it.

With AI tagging on, the score uses the **video's** affinity: its source's,
moved by the topic you watch most differently from the rest of that source (a
topic counts from 5 videos). A topic every video of a channel has moves
nothing.

## Mood rows

**Just listen** and **Focus** need AI tagging. A video nobody could tag takes
its source's mood when at least 5 of its videos are tagged and 70% of them
share one. A row shows once it has 3 videos tagged with its mood, and never
repeats a video of New for you or Continue watching.

While either row shows, **More about** and **Quick watches** are left out.
With both rows empty, AI off or the rows turned off, the home is as without
them.

Each card says why it is there:

- "You often watch videos like this from \<source\>": its topic.
- "You watch most of \<source\>'s videos": you watched at least 60% of them.
- "Good for listening" or "Good for focusing".

## New for you

Unwatched, not started videos of followed sources, published in the last 7
days: the 7 with the best scores, plus one wildcard in third place when there
are at least 2 of them.

The **wildcard** comes from a source you watch now and then but don't follow,
among its 5 best candidates, moving to the next one on each visit. A source
you never watched is never picked.

Each card says why it is there:

- "You watch most of \<source\>'s videos": you watched at least 60% of them.
- "New from \<source\>, which you keep up with": a followed source.
- "Something different": the wildcard.

## Fatigue

A video seen on the home page in several visits without being played sinks in
the rankings. After 8 such visits within 30 days it leaves every section but
Latest videos. Playing it resets the count.

## Abandoned videos

A video dropped within its first 10% and not played for 3 days counts as
abandoned: it leaves Continue watching and the ranked sections, and stays in
Latest videos.

## What is recorded

In Yarrtube's own database, kept for 180 days:

- **Visits** to the home page. A visit lasts until you are away for 30
  minutes.
- **Cards seen**: those at least half on screen for 1 second, once per video
  and visit, with the row and position.
- **Plays**: where each playback started (home, channel, search, queue, …)
  and how far it got, when it first reached half of the video, and whether the
  video was already watched. The wildcard card is recorded as its own row,
  `wildcard`.

## Home insights

**Settings → Home insights** (`/settings/home-insights`) shows whether the home
works, over the last 8 weeks (7-day periods ending now).

A visit is a **hit** when a video you opened from a home card plays at least
half its duration or 8 minutes within 12 hours of starting. It must not be a
rewatch, including a rewatch you stopped and picked up again. Only what
actually played counts: resuming a video past its half or up to its end does
not, and neither does seeking forward or marking it watched. The **hit rate** is
the share of visits that are hits; it shows from 5 visits.

The player sends what it played as `played_seconds` with each progress report
(`POST /api/videos/{id}/progress`).

- **Hits per row**: cards seen, plays and hits of each row.
- **Clicked cards**: which card of which row you play.
- **Ignored in New for you**: cards seen in 3 or more visits and never played.
- **Catch-up delay**: for the sources you like most, the median time from
  publication to watched.

The numbers come from `GET /api/home/metrics?weeks=8` (1 to 25 weeks).

## Turning sections off

**Settings → General → Home sections** has a switch per section. The API
names are `home_show_new_for_you`, `home_show_moods` (both mood rows),
`home_show_continue_watching`,
`home_show_categories`, `home_show_quick_watches` and `home_show_latest`
(`PATCH /api/preferences`).
