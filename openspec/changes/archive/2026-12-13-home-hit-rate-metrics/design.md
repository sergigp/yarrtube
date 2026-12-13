## Review

- `GET /api/home/metrics?weeks=8` computes the home hit rate per week and the supporting measures on request from the recorded signals, and Settings → "Home insights" shows them; e.g. 12 visits this week, 5 of them with a "New for you" card that played half its video or 8 minutes within 12 h → "42%" with "5 of 12 visits", next to last week's.
- A play is a hit only for what it played itself (the human's rule: "at least 50% or 8 minutes"): the player sends `played_seconds` (its played ranges summed) with each report of a play, the play keeps the most and gets `engaged_at` once it reaches half the known duration or 480 s; not the furthest position (a resumed "Continue watching" play past 50% was a hit after 15 s, F1), not furthest minus first position (a seek forward would count), and becoming watched no longer counts by itself (a play resumed at 88% would be a hit).
- A rewatch is a play of a watched video, or one whose YouTube video's latest earlier play was a rewatch that did not make it watched (F2: a rewatch unwatches the video, so its second sitting starts unwatched); not only the video's state at start.
- Recorded because the signals cannot answer the rules otherwise (the brief's "say why"): `video_plays.engaged_at` (only the furthest position is kept, so the 12-hour limit is uncheckable), `video_plays.played_seconds` (positions can't tell watching from seeking or resuming), `video_plays.rewatch`, row `wildcard` (its place in "New for you" is not fixed).
- Weeks are rolling 7-day periods ending now, not calendar weeks; the backend returns counts only, rates, the 5-visit minimum and texts are web formatting in `web/src/lib/homeInsights.ts`; trend bars are plain styled elements, no charting dependency. Catch-up delay reuses affinity's `VideoOutcome` and score over `VideoSearcherApi::list_downloaded_across_sources`.
- New types: `MetricsWeeks`, `MetricsRow`, `WeeklyHits`, `RowHits`, `ClickedPosition`, `TopRowNeglect`, `SourceCatchUp`, `HomeMetrics`, `ReadHomeMetricsError`, `PlayedSeconds`, `PlayProgress`; service `HomeMetricsReader`. Changed: `HomeRow::Wildcard`, `VideoPlay`, `NewVideoPlay`, `VideoPlayRecorderApi::record_progress`, `VideoWatchStateUpdaterApi::update`, `HomeVisitRepository`, `VideoPlayRepository` (`list_started_since`, `find_latest_of`), `VideoSource::name`, `Video::known_duration_seconds` public.
- Storage: `0038_play_hit_facts.sql` (built) plus `0039_play_engagement.sql`: `played_seconds`, `half_watched_at` renamed `engaged_at` and cleared (set by the old rule), index on `(youtube_id, started_at)`; a new migration, not an edit of 0038, since a database that ran 0038 would never get the column. API: new `GET /api/home/metrics`; `played_seconds` on progress reports; row `wildcard`.
- Assumed: brief's defaults (12 h from the play's start, rewatches not hits, wildcard its own row, 5-visit minimum, page under Settings); 8 minutes is content time (2× speed counts 8 min in 4); a play's played time is per page load, never added across plays; plays recorded before 0039 never count; category sections merge into one `category` row; catch-up lists the top 5 sources by affinity.
- Out of scope: ranking, rows, retention, export, automatic tuning. Risks: very little data at first, so "not enough data" for a while; F3's race (two reports crossing the threshold at once) stays: a later report sets `engaged_at` again.
- Check: the test names in ## Test Plan are the behaviour contract; review those and the verification report, not the prose below.

## Diagrams

Colours: green = new, yellow = changed, red = removed, plain = unchanged.

```mermaid
---
title: Home metrics types and the service around them
---
classDiagram
  class HomeMetricsReader
  class HomeMetrics
  class WeeklyHits
  class RowHits
  class ClickedPosition
  class TopRowNeglect
  class SourceCatchUp
  class MetricsRow
  class VideoPlay
  class PlayedSeconds
  class HomeRow
  class VideoSearcher
  class HomeSignalsReader
  HomeMetricsReader --> VideoSearcher : list_downloaded_across_sources()
  HomeMetricsReader --> HomeSignalsReader : read(videos)
  HomeMetricsReader --> HomeMetrics : builds
  HomeMetrics *-- WeeklyHits
  HomeMetrics *-- RowHits
  HomeMetrics *-- ClickedPosition
  HomeMetrics *-- TopRowNeglect
  HomeMetrics *-- SourceCatchUp
  RowHits ..> MetricsRow
  MetricsRow ..> HomeRow : of
  WeeklyHits ..> VideoPlay : is_home_hit
  VideoPlay *-- PlayedSeconds
  class PlayedSeconds:::new
  class HomeMetricsReader:::new
  class HomeMetrics:::new
  class WeeklyHits:::new
  class RowHits:::new
  class ClickedPosition:::new
  class TopRowNeglect:::new
  class SourceCatchUp:::new
  class MetricsRow:::new
  class VideoPlay:::changed
  class HomeRow:::changed
  class VideoSearcher:::changed
  classDef new fill:#d4f5d4,stroke:#2e7d32,color:#000
  classDef changed fill:#fff1c2,stroke:#b58900,color:#000
  classDef removed fill:#f8d4d4,stroke:#c62828,stroke-dasharray:4,color:#000
```

```mermaid
---
title: Tables the metrics read (video_plays gains three columns)
---
erDiagram
  home_visits {
    INTEGER id PK
    TEXT started_at
    TEXT last_seen_at
  }
  home_impressions {
    INTEGER visit_id
    TEXT youtube_id
    TEXT row_kind "now also wildcard"
    INTEGER position
    TEXT seen_at
  }
  video_plays {
    INTEGER id PK
    TEXT youtube_id
    TEXT started_at
    TEXT origin
    INTEGER visit_id
    TEXT row_kind "now also wildcard"
    INTEGER position
    INTEGER became_watched
    INTEGER played_seconds "new"
    TEXT engaged_at "new"
    INTEGER rewatch "new"
  }
  home_visits ||--o{ home_impressions : "seen in"
  home_visits ||--o{ video_plays : "started from"
  class video_plays changed
  classDef new fill:#d4f5d4,stroke:#2e7d32,color:#000
  classDef changed fill:#fff1c2,stroke:#b58900,color:#000
  classDef removed fill:#f8d4d4,stroke:#c62828,stroke-dasharray:4,color:#000
```

## Types & Signatures

```rust
// src/domain/home_metrics/metrics_weeks.rs
/// How many 7-day periods the metrics cover: 1 to 25 (signals are kept 180 days).
pub struct MetricsWeeks(u32);
impl MetricsWeeks {
    /// "Weeks must be between 1 and 25 (got 26)" / "Weeks must be between 1 and 25 (got \"many\")".
    pub fn new(value: &str) -> Result<Self, ValidationError>;
    pub fn value(&self) -> u32;
}

// src/domain/home_metrics/metrics_row.rs
/// A home row as the metrics count it, in home order; every category section is one row.
pub enum MetricsRow { NewForYou, Wildcard, Listen, Focus, ContinueWatching, Categories, QuickWatches, Latest }
impl MetricsRow {
    pub fn of(row: &HomeRow) -> Self;
    /// "new_for_you", "wildcard", "listen", "focus", "continue_watching", "category", "quick_watches", "latest".
    pub fn as_str(&self) -> &'static str;
}

// src/domain/home_metrics/home_hit.rs
const HIT_WITHIN: Duration = Duration::hours(12);
/// From the home, not a rewatch, engaged within 12 h of starting.
pub fn is_home_hit(play: &VideoPlay) -> bool;

// src/domain/home_metrics/weekly_hits.rs
pub struct WeeklyHits { pub starts_at: DateTime<Utc>, pub ends_at: DateTime<Utc>, pub visits: u32, pub hits: u32 }
impl WeeklyHits {
    /// One per 7-day period ending now, newest first; a visit is a hit when one of its plays is.
    pub fn of(visits: &[HomeVisit], plays: &[VideoPlay], weeks: &MetricsWeeks, now: DateTime<Utc>) -> Vec<Self>;
}

// src/domain/home_metrics/row_hits.rs
pub struct RowHits { pub row: MetricsRow, pub cards_seen: u32, pub plays: u32, pub hits: u32 }
impl RowHits {
    /// Rows with impressions or home plays, in home order.
    pub fn of(impressions: &[HomeImpression], plays: &[VideoPlay]) -> Vec<Self>;
}

// src/domain/home_metrics/clicked_position.rs
pub struct ClickedPosition { pub row: MetricsRow, pub position: u32, pub plays: u32 }
impl ClickedPosition {
    /// Home plays per row and position, by row order then position.
    pub fn of(plays: &[VideoPlay]) -> Vec<Self>;
}

// src/domain/home_metrics/top_row_neglect.rs
const IGNORED_FROM_VISITS: usize = 3;
pub struct TopRowNeglect { pub seen: u32, pub ignored: u32 }
impl TopRowNeglect {
    /// YouTube videos seen in new_for_you or wildcard; ignored: seen there in ≥3 visits, no play since first seen there.
    pub fn of(impressions: &[HomeImpression], plays: &[VideoPlay]) -> Self;
}

// src/domain/home_metrics/source_catch_up.rs
const TOP_SOURCES: usize = 5;
pub struct SourceCatchUp { pub source_name: String, pub watched: u32, pub median_delay_minutes: i64 }
impl SourceCatchUp {
    /// Top 5 sources by affinity with a video really watched (`VideoOutcome`, marked) since `since`; median publish → watched.
    pub fn of(videos: &[SourcedVideo], signals: &HomeSignals, since: DateTime<Utc>, now: DateTime<Utc>) -> Vec<Self>;
}

// src/domain/home_metrics/home_metrics.rs
pub struct HomeMetrics {
    pub weeks: Vec<WeeklyHits>,
    pub rows: Vec<RowHits>,
    pub positions: Vec<ClickedPosition>,
    pub top_row: TopRowNeglect,
    pub catch_up: Vec<SourceCatchUp>,
}

// src/domain/home_metrics/errors.rs
pub enum ReadHomeMetricsError { Videos(ListVideosError), Repository(anyhow::Error) }
```

```rust
// src/domain/services/home_metrics_reader.rs
pub struct HomeMetricsReader {
    home_visit_repository: Arc<dyn HomeVisitRepository>,
    home_impression_repository: Arc<dyn HomeImpressionRepository>,
    video_play_repository: Arc<dyn VideoPlayRepository>,
    video_searcher: VideoSearcher,
    home_signals_reader: HomeSignalsReader,
    clock: Arc<dyn Clock>,
}
pub trait HomeMetricsReaderApi: Send + Sync {
    /// The hit rate per week and the supporting measures over the last `weeks` × 7 days.
    fn read(&self, weeks: MetricsWeeks) -> Result<HomeMetrics, ReadHomeMetricsError>;
}

// src/domain/services/video_searcher.rs (changed)
pub trait VideoSearcherApi: Send + Sync {
    /// Every downloaded video of every tracked channel, then of every tracked playlist not excluded from home, once per source.
    fn list_downloaded_across_sources(&self) -> Result<Vec<SourcedVideo>, ListVideosError>;
    // ...existing operations
}
```

```rust
// src/domain/home_visit/home_row.rs (changed): + Wildcard ("wildcard"); message
// "Row must be one of new_for_you, wildcard, listen, focus, continue_watching, category, quick_watches or latest (got \"…\")"
pub enum HomeRow { NewForYou, Wildcard, ContinueWatching, Category(CategoryId), QuickWatches, Latest, Listen, Focus }

// src/domain/video_play/played_seconds.rs
/// Seconds of a video actually played during one play, seeks excluded.
pub struct PlayedSeconds(i64);
impl PlayedSeconds {
    /// "Played seconds must not be negative (got -1)".
    pub fn new(seconds: i64) -> Result<Self, ValidationError>;
    pub fn none() -> Self;
    pub fn seconds(&self) -> i64;
}

// src/domain/video_play/play_progress.rs
/// What a progress report says about its play.
pub struct PlayProgress { pub play_id: VideoPlayId, pub played: PlayedSeconds }

// src/domain/video_play/new_video_play.rs (changed)
pub struct NewVideoPlay {
    pub video_id: VideoId,
    pub youtube_id: YoutubeVideoId,
    pub origin: PlayOrigin,
    pub started_at: DateTime<Utc>,
    /// The video was watched when the play started, or it picks up an unfinished rewatch.
    pub rewatch: bool,
}

// src/domain/video_play/video_play.rs (changed)
const ENGAGED_AFTER_SECONDS: i64 = 480;
pub struct VideoPlay {
    pub id: VideoPlayId,
    pub video_id: VideoId,
    pub youtube_id: YoutubeVideoId,
    pub origin: PlayOrigin,
    pub started_at: DateTime<Utc>,
    pub furthest_position: PlaybackPosition,
    pub became_watched: bool,
    /// The most played time any report of this play gave.
    pub played: PlayedSeconds,
    /// First time `played` reached half the known duration or 480 s (was `half_watched_at`).
    pub engaged_at: Option<DateTime<Utc>>,
    pub rewatch: bool,
}
impl VideoPlay {
    pub fn record_progress(self, position: PlaybackPosition, played: PlayedSeconds, duration_seconds: Option<i64>, became_watched: bool, now: DateTime<Utc>) -> Self;
    /// A rewatch that never made the video watched again: the next play of its YouTube video continues it.
    pub fn leaves_a_rewatch_unfinished(&self) -> bool;
}

// src/domain/services/video_play_recorder.rs (changed)
pub trait VideoPlayRecorderApi: Send + Sync {
    fn start(&self, video_id: &VideoId, origin: PlayOrigin) -> Result<VideoPlay, RecordPlayError>;
    fn record_progress(&self, progress: PlayProgress, position: PlaybackPosition, duration_seconds: Option<i64>, became_watched: bool) -> Result<(), RecordPlayError>;
}

// src/domain/services/video_watch_state_updater.rs (changed): `play: Option<VideoPlayId>` becomes `Option<PlayProgress>`
pub trait VideoWatchStateUpdaterApi: Send + Sync {
    fn update(&self, id: &VideoId, position: PlaybackPosition, reported_duration: Option<VideoDuration>, was_watched: bool, play: Option<PlayProgress>) -> Result<bool, UpdateWatchStateError>;
    // ...existing
}

// src/domain/video/video.rs (changed)
impl Video { pub fn known_duration_seconds(&self, reported_duration: Option<VideoDuration>) -> Option<i64>; }

// src/domain/video/sourced_video.rs (changed)
impl VideoSource { pub fn name(&self) -> String; }
```

```rust
// src/infrastructure/repositories/sqlite_home_visit_repository.rs (changed)
pub trait HomeVisitRepository: Send + Sync {
    fn list_started_since(&self, since: DateTime<Utc>) -> anyhow::Result<Vec<HomeVisit>>;
    // ...existing
}

// src/infrastructure/repositories/sqlite_video_play_repository.rs (changed): reads and writes played_seconds, engaged_at, rewatch
pub trait VideoPlayRepository: Send + Sync {
    fn list_started_since(&self, since: DateTime<Utc>) -> anyhow::Result<Vec<VideoPlay>>;
    /// The play of this YouTube video started last (highest id among equal starts).
    fn find_latest_of(&self, youtube_id: &YoutubeVideoId) -> anyhow::Result<Option<VideoPlay>>;
    // ...existing
}
```

```sql
-- migrations/0038_play_hit_facts.sql
-- When a play first reached half its video's known duration or made it
-- watched; NULL until then and for plays recorded before this column.
ALTER TABLE video_plays ADD COLUMN half_watched_at TEXT;
-- Whether the video was already watched when the play started.
ALTER TABLE video_plays ADD COLUMN rewatch INTEGER NOT NULL DEFAULT 0;
```

```sql
-- migrations/0039_play_engagement.sql
-- Seconds of the video actually played during the play, seeks excluded.
ALTER TABLE video_plays ADD COLUMN played_seconds INTEGER NOT NULL DEFAULT 0;
-- When the play first played half its video's known duration or 8 minutes.
ALTER TABLE video_plays RENAME COLUMN half_watched_at TO engaged_at;
-- Set by the furthest-position rule, which resumed plays satisfied at once.
UPDATE video_plays SET engaged_at = NULL;
-- The latest play of a YouTube video, to recognise a rewatch picked up again.
CREATE INDEX IF NOT EXISTS idx_video_plays_youtube_id ON video_plays (youtube_id, started_at);
```

```ts
// web/src/api/types.ts (changed)
export interface VideoProgress { position_seconds: number; duration_seconds?: number; was_watched: boolean; play_id?: number; played_seconds?: number }
export type HomeRow = 'new_for_you' | 'wildcard' | Mood | 'continue_watching' | 'category' | 'quick_watches' | 'latest'
export interface MetricsWeek { starts_at: string; ends_at: string; visits: number; hits: number }
export interface RowHits { row: HomeRow; cards_seen: number; plays: number; hits: number }
export interface ClickedPosition { row: HomeRow; position: number; plays: number }
export interface SourceCatchUp { source_name: string; watched: number; median_delay_minutes: number }
export interface HomeMetrics {
  weeks: MetricsWeek[]
  rows: RowHits[]
  positions: ClickedPosition[]
  top_row: { seen: number; ignored: number }
  catch_up: SourceCatchUp[]
}

// web/src/api/client.ts (changed)
export function getHomeMetrics(weeks: number): Promise<HomeMetrics>

// web/src/api/queries.ts (changed)
export function useHomeMetrics(): UseQueryResult<HomeMetrics>   // weeks 8

// web/src/lib/homeInsights.ts
export const MIN_VISITS = 5
export type WeekRate =
  | { kind: 'no_data' }
  | { kind: 'not_enough'; visits: number; hits: number }
  | { kind: 'rate'; percent: number; visits: number; hits: number }
export function weekRate(week: MetricsWeek): WeekRate
export function rateText(rate: WeekRate): string            // "42%", "Not enough data", "No data"
export function countsText(week: MetricsWeek): string       // "5 of 12 visits", "1 of 1 visit"
export function weekLabel(week: MetricsWeek, rate: WeekRate): string   // "Week of 3 Nov: 42%, 5 of 12 visits"
export function windowVisits(weeks: MetricsWeek[]): number
export function notEnoughDataText(visits: number, weeks: number): string
export function metricsRowName(row: HomeRow): string     // wildcard → "Something different", category → "Categories"
export function ignoredText(topRow: HomeMetrics['top_row']): string    // "2 of 9 cards ignored (22%)"
export function formatDelay(minutes: number): string        // "45 min", "20 h", "2 d 4 h"

// web/src/lib/playedSeconds.ts
/** The played ranges summed, rounded down. */
export function playedSeconds(played: TimeRanges): number

// web/src/lib/newForYouReason.ts (changed)
export function newForYouRow(reason: NewForYouReason): HomeRow   // wildcard → 'wildcard', else 'new_for_you'

// web/src/components/HomeInsightsView.tsx
export function HomeInsightsView(): JSX.Element
```

## Call Stack

**Reading the metrics** (`GET /api/home/metrics?weeks=8`)
- `home::home_metrics(State<HomeMetricsReader>, Query<HomeMetricsQuery { weeks: Option<String> }>)`: `MetricsWeeks::new(weeks.as_deref().unwrap_or("8"))?` → `run_blocking(|| reader.read(weeks))`
  - `now = clock.now()`, `since = now − 7 d × weeks`
  - `home_visit_repository.list_started_since(since)`, `home_impression_repository.list_seen_since(since)`, `video_play_repository.list_started_since(since)`
  - `videos = video_searcher.list_downloaded_across_sources()` (`Videos`), `signals = home_signals_reader.read(&videos)` (`Repository`)
  - `HomeMetrics { weeks: WeeklyHits::of(&visits, &plays, &weeks, now), rows: RowHits::of(&impressions, &plays), positions: ClickedPosition::of(&plays), top_row: TopRowNeglect::of(&impressions, &plays), catch_up: SourceCatchUp::of(&videos, &signals, since, now) }`
    - every hit count goes through `is_home_hit(play)`: `origin.home_spot().is_some() && !rewatch && engaged_at.is_some_and(|at| at − started_at ≤ 12 h)`
    - `SourceCatchUp::of`: `LegacyBulkMarks::among(videos)`; per video `VideoOutcome::of` → `ReallyWatched { at }` with `watch.watched_at == Some(at)`, `at ≥ since`, `signals.published_at[youtube_id]` known; group by `source.show_key()`; rank by `signals.affinity_of(&source).score_per_mille` desc; take 5; median of `at − published_at` in minutes (even count: mean of the middle two, floored)
  - → `200 HomeMetricsResponse`; both error variants → 500

**Starting a play** (changed): `VideoPlayRecorder::start(video_id, origin)` → `find_video` → `ensure_visit_exists` → `rewatch = video.watch.is_watched() || video_play_repository.find_latest_of(&video.youtube_id)?.is_some_and(|play| play.leaves_a_rewatch_unfinished())` (`rewatch && !became_watched`) → `insert(&NewVideoPlay { .., rewatch })`.

**Reporting progress** (changed): `videos::record_video_progress` → `played = request.played_seconds.map(PlayedSeconds::new).transpose()?` (validated even without `play_id`) → `play = play_id.map(|play_id| PlayProgress { play_id, played: played.unwrap_or(PlayedSeconds::none()) })` → `VideoWatchStateUpdater::update(&id, position, reported_duration, was_watched, play)` → when not stale and `play` is `Some`: `video_play_recorder.record_progress(progress, position, first_copy.known_duration_seconds(reported_duration), !before && watched)` → `find(&progress.play_id)` → `save(&play.record_progress(position, progress.played, duration_seconds, became_watched, clock.now()))`.
- `VideoPlay::record_progress`: `furthest_position = max`, `played = max(self.played, played)`, `became_watched ||=`; `engaged_at` kept, else `now` when `played × 2 ≥ duration` (known) or `played ≥ ENGAGED_AFTER_SECONDS`.
- Web: `useWatchProgress` `capture()` adds `played_seconds: playedSeconds(element.played)` to the progress held; `report()` sends it only alongside `play_id` (fetch and beacon).

**Web**
- `settingsRoutes` → `<Route path="home-insights" element={<HomeInsightsView />} />`; `SettingsView` `SECTIONS` + `{ path: 'home-insights', label: 'Home insights' }`, status "Hit rate and trends".
- `HomeInsightsView` → `useHomeMetrics()` → `getHomeMetrics(8)`; loading → `Busy` placeholder; error → "Failed to load home insights: …"; `windowVisits(weeks) < MIN_VISITS` → `notEnoughDataText`; else hit rate (`weekRate(weeks[0])`, `weekRate(weeks[1])`), trend (`weeks` reversed, bar height = percent, `aria-label`/text via `weekLabel`), tables with `metricsRowName`, `formatDelay`, `ignoredText`.
- `Home` → "New for you" `HomeSection` passes the row per card: `onCardSeen` / `linkStateOf` use `newForYouRow(video.reason)` instead of the fixed `'new_for_you'`.

## Test Plan

### 1. Through the entry point

**Home hits** — `src/application/http/home/tests.rs` (plays seeded with `engaged_at`; how a play gets engaged is "Plays get engaged by what they played")
- `it_should_count_a_visit_as_a_hit_if_a_home_play_passed_half` — week 0 `{ visits: 1, hits: 1 }`.
- `it_should_not_count_a_hit_if_the_video_was_only_marked_watched` — play at 20%, video marked by hand → hits 0.
- `it_should_count_a_hit_reached_after_the_visit_within_12_hours` — engaged 5 h after start → hit.
- `it_should_not_count_a_hit_reached_after_12_hours` — 13 h → no hit.
- `it_should_not_count_a_watched_through_play_never_engaged_as_a_hit` — home play `became_watched`, `engaged_at` None → hits 0.
- `it_should_not_count_a_rewatch_as_a_hit`.
- `it_should_not_count_a_play_from_elsewhere_as_a_hit` — channel-origin play during the visit.

**Weekly counts** — `src/application/http/home/tests.rs`
- `it_should_list_8_empty_weeks_if_nothing_recorded` — whole `HomeMetricsResponse` with 8 zero weeks and their bounds.
- `it_should_count_visits_and_hits_per_week_newest_first` — 3 visits (1 hit) 2 days ago, 2 (2 hits) 9 days ago.
- `it_should_leave_visits_before_the_window_out` — `weeks=2`, visit 15 days ago.
- `it_should_fail_to_read_metrics_if_weeks_out_of_range` — 400 `Weeks must be between 1 and 25 (got 26)` (unmigrated db).

**Hits per row and clicked positions** — `src/application/http/home/tests.rs`
- `it_should_count_seen_plays_and_hits_per_row` — `new_for_you` 4 seen / 2 plays / 1 hit.
- `it_should_count_the_wildcard_as_its_own_row`.
- `it_should_merge_category_sections_into_one_row`.
- `it_should_list_mood_rows_only_if_used` — `listen` present, no `focus`.
- `it_should_count_home_plays_per_row_and_position`.

**Ignored "New for you" cards** — `src/application/http/home/tests.rs`
- `it_should_count_new_for_you_cards_seen_in_3_visits_and_never_played`.
- `it_should_not_count_a_card_played_after_it_was_seen` — played from its channel page.
- `it_should_not_count_a_card_seen_in_2_visits`.

**Catch-up delay** — `src/application/http/home/tests.rs`
- `it_should_report_the_median_catch_up_delay_of_a_source` — 18/20/30 h → 1200 min, watched 3.
- `it_should_leave_bulk_marks_out_of_catch_up`.
- `it_should_list_the_5_sources_with_the_highest_affinity` — 7 sources → 5, highest first.

**Plays get engaged by what they played** — `src/application/http/videos/tests.rs` (replaces `it_should_record_when_a_play_got_half_watched`, `it_should_not_half_watch_a_play_of_unknown_duration`)
- `it_should_engage_a_play_that_played_half` — 1000 s video, position 500, `played_seconds` 500 → play `{ played: 500, engaged_at: Some(now) }`.
- `it_should_engage_a_play_that_played_8_minutes` — 3600 s video, `played_seconds` 480 → engaged now.
- `it_should_not_engage_a_play_resumed_past_half` — position 615, `played_seconds` 15 → `{ furthest: 615, played: 15, engaged_at: None }`.
- `it_should_not_engage_a_play_that_sought_forward` — position 900, `played_seconds` 20 → not engaged.
- `it_should_not_engage_a_play_only_for_making_the_video_watched` — resumed at 880, position 905, `played_seconds` 25 → `watched: true`, `became_watched`, not engaged.
- `it_should_engage_a_play_of_unknown_duration_after_8_minutes` — 300 → not engaged; then 480 → engaged.

**Plays keep their engagement and played time** — `src/application/http/videos/tests.rs` (replaces `it_should_keep_when_a_play_got_half_watched`)
- `it_should_keep_when_a_play_got_engaged` — engaged an hour ago, `played_seconds` 800 → keeps the hour-ago time.
- `it_should_keep_the_most_played_time` — played 300; reports of 100 and of no `played_seconds` → stays 300.
- `it_should_fail_to_record_progress_if_played_seconds_negative` — 400 `Played seconds must not be negative (got -1)` (unmigrated db).

**Plays record rewatches** — `src/application/http/videos/tests.rs`, `src/application/http/home/tests.rs`
- `it_should_record_a_play_of_a_watched_video_as_a_rewatch` (videos).
- `it_should_record_a_play_picking_up_an_unfinished_rewatch_as_a_rewatch` (videos) — earlier rewatch play, not `became_watched`, video unwatched → `rewatch: true`.
- `it_should_record_a_rewatch_picked_up_on_another_copy` (videos) — earlier rewatch play of the channel copy, new play of the playlist copy → rewatch.
- `it_should_not_record_a_rewatch_after_a_finished_one` (videos) — earlier rewatch `became_watched`, video then unwatched → not a rewatch.
- `it_should_not_record_a_rewatch_picking_up_an_unfinished_first_watch` (videos).
- `it_should_record_a_wildcard_impression` (home).

**Plays report what was played** — `web/src/hooks/useWatchProgress.test.tsx`
- `sends the play id with every progress report` and `sends the play id with the beacon` (existing) — bodies now also carry `played_seconds`.
- `sends the seconds played, not the seeked ones` — `played` ranges [0, 20] and [500, 510.6] → `played_seconds` 30.
- `keeps reporting without a play id when recording the play fails` (existing) — body has neither `play_id` nor `played_seconds`.

**Home insights page** — `web/src/components/HomeInsightsView.test.tsx`
- `shows this week's hit rate next to last week's` — "42%", "5 of 12 visits", "30%", "3 of 10 visits".
- `shows no data for a week without visits`.
- `shows not enough data for a week under 5 visits`.
- `shows the trend of 8 weeks oldest first` — listitems' text via `weekLabel`.
- `shows hits per row with the wildcard as something different`.
- `shows clicked cards numbered from 1`.

**Home insights measures and states** — `web/src/components/HomeInsightsView.test.tsx`
- `shows the ignored share of new for you` — "2 of 9 cards ignored (22%)".
- `shows the catch-up delay per source` — "20 h".
- `says when no source was caught up`.
- `explains there is not enough data yet under 5 visits` — exact sentence, no table.
- `shows a placeholder while loading` — `pendingForever()`.
- `shows the error if loading fails` — `{ status: 500, error: 'database is locked' }`.

**Home insights in Settings** — `web/src/components/SettingsView.test.tsx`
- `opens home insights from the section nav` — URL `/settings/home-insights`, status "Hit rate and trends".

**Wildcard card signals** — `web/src/components/Home.test.tsx`, `web/src/App.test.tsx`
- `Home.test.tsx`: `records the wildcard card with the wildcard row` — body `{ row: 'wildcard', position: 2 }`.
- `App.test.tsx`: `records a play from the wildcard card with the wildcard row`.

### 2. Real adapters

**`sqlite_video_play_repository.rs`**
- `it_should_round_trip_an_engaged_rewatch` (replaces `it_should_round_trip_a_half_watched_rewatch`) — `played`, `engaged_at`, `rewatch`.
- `it_should_list_plays_started_since`.
- `it_should_find_the_latest_play_of_a_youtube_video` — three plays of two YouTube videos, two with the same start → the later id.
- `it_should_find_no_latest_play_of_an_unplayed_youtube_video`.

**`sqlite_home_visit_repository.rs`**
- `it_should_list_visits_started_since`.

**`sqlite_home_impression_repository.rs`**
- `it_should_round_trip_a_wildcard_impression`.

### 3. Below the entry point

- `src/domain/home_metrics/metrics_weeks.rs` (supports "Weekly counts"): `it_should_accept_1_to_25_weeks`, `it_should_fail_if_weeks_out_of_range` (0, 26), `it_should_fail_if_weeks_not_a_number`.
- `src/domain/home_visit/home_row.rs` (supports "Plays record rewatches"): the existing accept/reject tests updated for `wildcard` and the new message.
- `src/domain/video_play/played_seconds.rs` (supports "Plays keep their engagement and played time"): `it_should_accept_zero_and_positive_seconds`, `it_should_fail_if_negative`.
- `src/domain/video_play/video_play.rs`: its tests `it_should_record_when_half_watched_first`, `it_should_keep_the_first_half_watched_time`, `it_should_half_watch_once_watched_through` are removed: the rule they pinned is gone and the videos acceptance tests cover the new one.
- `src/domain/home_metrics/source_catch_up.rs` (supports "Catch-up delay"): `it_should_take_the_mean_of_the_middle_two_for_an_even_count`.
- `web/src/lib/homeInsights.test.ts` (supports "Home insights page", "measures and states"): `weekRate` no data / under 5 / rate rounding; `countsText` singular; `notEnoughDataText` singular and plural; `metricsRowName` every row; `ignoredText` rounding and none seen; `formatDelay` minutes, hours, days.
- `web/src/lib/newForYouReason.test.ts` (supports "Wildcard card signals"): `newForYouRow` per reason kind.
- `web/src/lib/playedSeconds.test.ts` (supports "Plays report what was played"): `sums the played ranges rounded down`, `is 0 with nothing played`.

### 4. End to end

- `e2e-tests/tests/homeRecommendations.spec.js`: a step added to `shows a fresh video of a watched channel first in New for you and records its impression and play` — after the play, open Settings → "Home insights" and see "Not enough data yet: the home had 1 visit in the last 8 weeks. Hit rates show from 5 visits." (covers the `GET /api/home/metrics` route).
- Same test, a step before leaving the player: the progress report sent when the home link is clicked carries the play's `play_id` and a numeric `played_seconds`.
