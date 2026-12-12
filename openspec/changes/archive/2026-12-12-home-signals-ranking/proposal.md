## Why

The owner rarely clicks anything on the home page because it learns nothing from their habits: new videos from channels they always watch don't stand out, interest that faded is never noticed, and the same ignored or abandoned videos keep coming back. The home has to learn from inferred signals alone, deterministically and with AI off.

## What Changes

- Record signals: home visits (a new one after 30 minutes without a home view), the home cards actually seen in a visit (visibility-based, once per video per visit, with row and position), every play with its origin (home row and position, channel, playlist, category, search, favorites, queue) and how far it got, and how each video became watched (playback, manual mark, bulk mark, Plex sync). Signals older than 180 days are pruned.
- Score each channel and playlist by affinity: the decayed share of its recent videos the owner really watched, with speed after publication as a secondary factor, favorites raising it and discards and abandonment lowering it. Bulk marks and Plex sync never count as watches, including old marks caught by a same-instant heuristic.
- Track per-video fatigue (home visits in which a card was seen and not played) and abandonment (a play stopped at or below 10% and not resumed for 3 days).
- New top home row "New for you": fresh videos ranked by `affinity × freshness × fatigue`, with one "Something different" wildcard at position 3 and a short template explanation on each card.
- "Continue watching" shrinks to 3 videos played within 5 days, abandoned and fatigued-out videos left out. Category sections and "Quick watches" order their videos by the same score and leave out fatigued-out and abandoned videos. "Latest videos" is unchanged.
- New preference `home_show_new_for_you`, default `true`, in the "Home sections" card.
- New endpoints: `POST /api/home/visits`, `POST /api/home/visits/{id}/impressions`, `POST /api/videos/{id}/plays`; `POST /api/videos/{id}/progress` accepts an optional `play_id`; `GET /api/videos/home` gains `new_for_you`.

## Capabilities

### New Capabilities
- `home-signals`: recording home visits, home impressions and plays with their origin, and their retention.
- `home-ranking`: source affinity, video fatigue, abandonment, the ranking score and the "New for you" selection with its wildcard and reasons.

### Modified Capabilities
- `video-listing`: home sections, their order, sizes, exclusions and ordering; "New for you" in the response; the new preference.
- `preferences`: `home_show_new_for_you`.
- `web-ui`: the home layout with "New for you", reason lines, impressions, play origins, the new switch.
- `e2e-tests`: fake YouTube can publish a video relative to the run's start.

## Impact

- Backend: new domain modules `recommendation`, `home_visit`, `video_play`; `WatchState` gains how it was watched; `VideoSearcher::list_home` composes the new home; new HTTP resource `home`; new SQLite tables and a `videos` column.
- Web: `Home.tsx`, `VideoGrid.tsx`, `useWatchProgress.ts`, `PreferencesView.tsx`, `api/` types, client and queries; new hooks for visits, impressions and play origins.
- Docs: `README.md`, new `doc/HOME.md`.
- e2e: fake YouTube catalogue and stubs.

```mermaid
---
title: Modules the change touches (green new, yellow changed, red removed, plain unchanged callers)
---
flowchart LR
  subgraph web[Web]
    Home[Home.tsx]:::changed
    Grid[VideoGrid.tsx]:::changed
    Watch[useWatchProgress.ts]:::changed
    Prefs[PreferencesView.tsx]:::changed
  end
  subgraph app[Application]
    HomeHttp[http/home]:::new
    VideosHttp[http/videos]:::changed
  end
  subgraph domain[Domain]
    Searcher[VideoSearcher]:::changed
    Reco[recommendation]:::new
    Visit[HomeVisitRecorder]:::new
    Play[VideoPlayRecorder]:::new
    WatchUpd[VideoWatchStateUpdater]:::changed
    PlexSync[PlexWatchSyncer]
  end
  subgraph infra[Infrastructure]
    Repos[sqlite visit / impression / play repos]:::new
    VideoRepo[sqlite_video_repository]:::changed
  end
  Home --> HomeHttp
  Watch --> VideosHttp
  HomeHttp --> Visit
  VideosHttp --> Play
  VideosHttp --> Searcher
  Searcher --> Reco
  Visit --> Repos
  Play --> Repos
  PlexSync --> WatchUpd
  WatchUpd --> VideoRepo
  classDef new fill:#d4f5d4,stroke:#2e7d32,color:#000
  classDef changed fill:#fff1c2,stroke:#b58900,color:#000
  classDef removed fill:#f8d4d4,stroke:#c62828,stroke-dasharray:4,color:#000
```

## Complexity

**Level:** high · new storage (3 tables, 1 column, migration), a scoring model, a recomposed home endpoint and visibility tracking in the web, across both sides.

## Evidence

- A phone-width screenshot of the home with "New for you" first, its reason lines and the "Something different" card at position 3.
- The HTTP requests a home visit and a play from it send (visit, impressions, play with origin, progress with `play_id`), from the browser's network log.
- The `GET /api/videos/home` response before and after a video is ignored past the fatigue limit.

## Manual checks for the reviewer

- On a real phone, "New for you" as the first row (about 1.3 cards on screen) with its reason lines reads well and is worth a tap: visual judgement on a real touch device, which headless mobile emulation does not give.
