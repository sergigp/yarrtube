## Review

- The home learns from inferred signals: opening home records a visit, seen cards record impressions, every play records its origin; `GET /api/videos/home` now starts with `new_for_you` (fresh videos of sources the owner really watches, one "Something different" wildcard at position 3, a reason per card), and ignored or abandoned videos sink and leave the ranked rows. E.g. 8 of Aleix's last 10 videos watched → his video published 18 h ago is the first card, reading "You watch most of Aleix Martínez's videos".
- One `plays` row per play, updated with its furthest position, not an append-only event per progress report (same data for the metrics change, ~240× fewer rows); ids allocated by SQLite `AUTOINCREMENT` and returned by the insert (the allocation deviation), not generated UUIDs, so ids are integers.
- How a video became watched is a new `videos.watched_via` column set by each mark path; old rows stay `NULL` and are classified at read time by a pure function (≥3 YouTube videos watched within 5 s → bulk), not by a one-off SQL backfill in the migration.
- Affinity, fatigue and the ranking are pure functions in `domain/recommendation`, computed on every home request (hundreds–thousands of videos); ranking sits behind one function `home_ranking::ranked` for the mood rows to reuse. No cache.
- Thresholds (assumed, from the brief's defaults): affinity over the 20 newest videos of 90 days, half-life 30 d, prior 0.2 weight 1; followed ≥ 0.35; freshness half-life 72 h; "New for you" 7 days old max, 7 picks + 1 wildcard; fatigued out at 8 ignored visits in 30 d; abandoned ≤ 10% and 3 d; Continue watching 3 videos, 5 days; retention 180 d, pruned when a visit starts.
- Assumed: in-progress fresh videos stay out of "New for you" (they belong in Continue watching); the wildcard rotates by the latest visit id; a rewatch that unwatches a video forgets how it was watched; category sections keep their pending-count ranking.
- New types: `WatchedVia`, `HomeVisit`, `HomeVisitId`, `HomeRow`, `RowPosition`, `HomeSpot`, `HomeImpression`, `VideoPlay`, `NewVideoPlay`, `VideoPlayId`, `PlayOrigin`, `SourceAffinity`, `AffinityEvidence`, `VideoOutcome`, `LegacyBulkMarks`, `VideoFatigue`, `HomeSignals`, `NewForYouReason`, `NewForYouPick`, `NewForYouVideoView`; services `HomeVisitRecorder`, `VideoPlayRecorder`, `HomeSignalsReader`; ports `HomeVisitRepository`, `HomeImpressionRepository`, `VideoPlayRepository`.
- Storage: migration `0036_home_signals.sql` (column + 3 tables). API: `POST /api/home/visits`, `POST /api/home/visits/{id}/impressions`, `POST /api/videos/{id}/plays`, `play_id` on progress, `new_for_you` on home, `home_show_new_for_you` preference. Out of scope: AI/mood rows, metrics, feedback buttons, downloads/sync/Plex.
- Risks: thresholds are guesses tuned on scenarios, not real data; per-video metadata lookups on each home request (N queries, measured only if slow); old Plex marks are indistinguishable from playback (owner never watches in Plex).
- Decided in verification: the Call Stack now shows the play origin worked out in `WatchView` with `watchPageOf`, and an unusable progress `play_id` ignored, matching the two decisions above.
- Check: the test names in ## Test Plan are the behaviour contract; review those and the verification report, not the prose below.
- Decided while building: a progress `play_id` that can name no play (zero or negative) is ignored like an unknown one, not rejected with 400, since the spec says such a play is ignored.
- Decided while building: `WatchView` works out the play origin once for the four source pages (with `watchPageOf`), not each page calling `playOriginOf`; a video is `queue` when picked after another was autoplayed or played, so picking over the untouched default counts as the page.

## Diagrams

Colours: green = new, yellow = changed, red = removed, plain = unchanged.

```mermaid
---
title: Recommendation types and the services around them
---
classDiagram
  class VideoSearcher
  class HomeSignalsReader
  class HomeSignals
  class SourceAffinity
  class VideoFatigue
  class VideoOutcome
  class LegacyBulkMarks
  class NewForYouPick
  class NewForYouReason
  class HomeVisitRecorder
  class VideoPlayRecorder
  class VideoWatchStateUpdater
  class WatchState
  class WatchedVia
  VideoSearcher --> HomeSignalsReader : read(videos)
  HomeSignalsReader --> HomeSignals : builds
  HomeSignals *-- SourceAffinity
  HomeSignals *-- VideoFatigue
  SourceAffinity ..> VideoOutcome
  VideoOutcome ..> LegacyBulkMarks
  VideoSearcher ..> NewForYouPick : new_for_you()
  NewForYouPick *-- NewForYouReason
  VideoWatchStateUpdater --> VideoPlayRecorder : record_progress
  WatchState *-- WatchedVia
  class VideoSearcher:::changed
  class HomeSignalsReader:::new
  class HomeSignals:::new
  class SourceAffinity:::new
  class VideoFatigue:::new
  class VideoOutcome:::new
  class LegacyBulkMarks:::new
  class NewForYouPick:::new
  class NewForYouReason:::new
  class HomeVisitRecorder:::new
  class VideoPlayRecorder:::new
  class VideoWatchStateUpdater:::changed
  class WatchState:::changed
  class WatchedVia:::new
  classDef new fill:#d4f5d4,stroke:#2e7d32,color:#000
  classDef changed fill:#fff1c2,stroke:#b58900,color:#000
  classDef removed fill:#f8d4d4,stroke:#c62828,stroke-dasharray:4,color:#000
```

```mermaid
---
title: Tables the change touches
---
erDiagram
  videos {
    TEXT id PK
    TEXT youtube_id
    TEXT watched_at
    TEXT watched_via "new: playback, manual, bulk, plex"
    TEXT last_played_at
  }
  home_visits {
    INTEGER id PK
    TEXT started_at
    TEXT last_seen_at
  }
  home_impressions {
    INTEGER visit_id
    TEXT youtube_id
    TEXT video_id
    TEXT row_kind
    TEXT category_id
    INTEGER position
    TEXT seen_at
  }
  video_plays {
    INTEGER id PK
    TEXT video_id
    TEXT youtube_id
    TEXT started_at
    TEXT origin
    INTEGER visit_id
    TEXT row_kind
    TEXT category_id
    INTEGER position
    INTEGER furthest_position_seconds
    INTEGER became_watched
  }
  home_visits ||--o{ home_impressions : "seen in"
  home_visits ||--o{ video_plays : "started from"
  videos ||--o{ video_plays : "played"
  class videos changed
  class home_visits new
  class home_impressions new
  class video_plays new
  classDef new fill:#d4f5d4,stroke:#2e7d32,color:#000
  classDef changed fill:#fff1c2,stroke:#b58900,color:#000
  classDef removed fill:#f8d4d4,stroke:#c62828,stroke-dasharray:4,color:#000
```

```mermaid
---
title: Composing the home
---
sequenceDiagram
  box rgb(212,245,212) New
    participant R as HomeSignalsReader
    participant Rec as recommendation fns
  end
  box rgb(255,241,194) Changed
    participant H as list_home_videos
    participant S as VideoSearcher
  end
  box Unchanged
    participant Repo as repositories
  end
  H->>S: list_home(HOME_LIMITS)
  S->>Repo: preferences, downloaded videos per source
  S->>R: read(&videos)
  R->>Repo: metadata, discards per source, impressions since now-30d, latest visit
  R->>Rec: SourceAffinity::of, VideoFatigue::of
  R-->>S: HomeSignals
  S->>Rec: new_for_you(&videos, &signals, now, 8)
  S->>Rec: ranked(category / quick-watch candidates, &signals, now)
  S-->>H: HomeVideos { new_for_you, continue_watching, categories, quick_watches, latest }
```

```mermaid
---
title: A play and its progress
---
sequenceDiagram
  box rgb(212,245,212) New
    participant P as VideoPlayRecorder
    participant PR as VideoPlayRepository
  end
  box rgb(255,241,194) Changed
    participant HP as videos handlers
    participant U as VideoWatchStateUpdater
  end
  HP->>P: start(&video_id, origin)
  alt video or home visit unknown
    P-->>HP: Err(VideoNotFound / VisitNotFound) → 404
  end
  P->>PR: insert(&NewVideoPlay)
  PR-->>HP: VideoPlay { id } → 201
  HP->>U: update(&id, position, duration, was_watched, Some(play_id))
  U->>U: apply record_playback to every copy
  alt report not stale
    U->>P: record_progress(play_id, position, became_watched)
    P->>PR: find(play_id), save(&play.record_progress(..))
  end
  U-->>HP: watched → 200
```

## Types & Signatures

```rust
// src/domain/video/watched_via.rs
/// How a video became watched.
pub enum WatchedVia { Playback, Manual, Bulk, Plex }
impl WatchedVia {
    pub fn as_str(&self) -> &'static str;
    pub fn new(value: &str) -> Result<Self, ValidationError>;
}

// src/domain/video/watch_state.rs (changed)
const IN_PROGRESS_WINDOW: Duration = Duration::days(5);
const ABANDONED_AFTER: Duration = Duration::days(3);
const ABANDONED_MAX_SHARE_PERCENT: i64 = 10;
pub struct WatchState {
    pub watched_at: Option<DateTime<Utc>>,
    pub position: PlaybackPosition,
    pub last_played_at: Option<DateTime<Utc>>,
    /// `None` while unwatched, and for watches recorded before it was known.
    pub watched_via: Option<WatchedVia>,
}
impl WatchState {
    pub fn mark_watched(self, now: DateTime<Utc>, via: WatchedVia) -> Self;
    pub fn is_abandoned(&self, duration_seconds: Option<i64>, now: DateTime<Utc>) -> bool;
    // record_playback marks via Playback and clears watched_via when it unwatches;
    // adopt marks via Plex.
}

// src/domain/video/video.rs (changed)
impl Video {
    pub fn mark_watched(self, now: DateTime<Utc>, via: WatchedVia) -> Self;
    pub fn is_abandoned(&self, now: DateTime<Utc>) -> bool;
}

// src/domain/video/home_limits.rs (changed)
pub struct HomeLimits {
    pub new_for_you: usize,
    pub continue_watching: usize,
    pub category_sections: usize,
    pub category_videos: usize,
    pub quick_watches: usize,
    pub latest: usize,
}

// src/domain/video/new_for_you_video_view.rs
pub struct NewForYouVideoView { pub video: HomeVideoView, pub reason: NewForYouReason }

// src/domain/video/home_videos.rs (changed)
pub struct HomeVideos {
    pub new_for_you: Vec<NewForYouVideoView>,
    pub continue_watching: Vec<HomeVideoView>,
    pub categories: Vec<HomeCategorySection>,
    pub quick_watches: Vec<HomeVideoView>,
    pub latest: Vec<HomeVideoView>,
}

// src/domain/preferences/preferences.rs (changed): + pub home_show_new_for_you: bool (default true)
// src/domain/preferences/preferences_change.rs (changed): + pub home_show_new_for_you: Option<bool>
```

```rust
// src/domain/home_visit/home_visit_id.rs
pub struct HomeVisitId(i64);
impl HomeVisitId { pub fn new(value: i64) -> Result<Self, ValidationError>; pub fn value(&self) -> i64; }

// src/domain/home_visit/home_visit.rs
const VISIT_GAP: Duration = Duration::minutes(30);
pub struct HomeVisit { pub id: HomeVisitId, pub started_at: DateTime<Utc>, pub last_seen_at: DateTime<Utc> }
impl HomeVisit {
    /// Last seen less than 30 minutes before `now`.
    pub fn continues_at(&self, now: DateTime<Utc>) -> bool;
    pub fn with_last_seen_at(self, last_seen_at: DateTime<Utc>) -> Self;
}

// src/domain/home_visit/home_row.rs
pub enum HomeRow { NewForYou, ContinueWatching, Category(CategoryId), QuickWatches, Latest }
impl HomeRow {
    /// "Row must be one of new_for_you, …" / "category_id is required for the category row".
    pub fn new(row: &str, category_id: Option<CategoryId>) -> Result<Self, ValidationError>;
    pub fn as_str(&self) -> &'static str;
}

// src/domain/home_visit/row_position.rs
pub struct RowPosition(u32);
impl RowPosition { pub fn new(value: i64) -> Result<Self, ValidationError>; pub fn value(&self) -> u32; }

// src/domain/home_visit/home_spot.rs
/// Where a card sat in a home visit.
pub struct HomeSpot { pub visit_id: HomeVisitId, pub row: HomeRow, pub position: RowPosition }

// src/domain/home_visit/home_impression.rs
pub struct HomeImpression {
    pub spot: HomeSpot,
    pub youtube_id: YoutubeVideoId,
    pub video_id: VideoId,
    pub seen_at: DateTime<Utc>,
}

// src/domain/home_visit/errors.rs
pub enum OpenHomeVisitError { Repository(anyhow::Error) }
pub enum RecordImpressionError { VisitNotFound(HomeVisitId), VideoNotFound(VideoId), Repository(anyhow::Error) }
```

```rust
// src/domain/video_play/video_play_id.rs
pub struct VideoPlayId(i64);
impl VideoPlayId { pub fn new(value: i64) -> Result<Self, ValidationError>; pub fn value(&self) -> i64; }

// src/domain/video_play/play_origin.rs
pub enum PlayOrigin { Home(HomeSpot), Channel, Playlist, Category, Search, Favorites, Queue }
impl PlayOrigin {
    /// "Origin must be one of home, …" / "visit_id is required for a play from the home".
    pub fn new(kind: &str, home: Option<HomeSpot>) -> Result<Self, ValidationError>;
    pub fn kind(&self) -> &'static str;
}

// src/domain/video_play/new_video_play.rs
pub struct NewVideoPlay {
    pub video_id: VideoId,
    pub youtube_id: YoutubeVideoId,
    pub origin: PlayOrigin,
    pub started_at: DateTime<Utc>,
}

// src/domain/video_play/video_play.rs
pub struct VideoPlay {
    pub id: VideoPlayId,
    pub video_id: VideoId,
    pub youtube_id: YoutubeVideoId,
    pub origin: PlayOrigin,
    pub started_at: DateTime<Utc>,
    pub furthest_position: PlaybackPosition,
    pub became_watched: bool,
}
impl VideoPlay {
    /// Furthest position becomes the larger one; once watched through it, stays so.
    pub fn record_progress(self, position: PlaybackPosition, became_watched: bool) -> Self;
}

// src/domain/video_play/errors.rs
pub enum RecordPlayError { VideoNotFound(VideoId), VisitNotFound(HomeVisitId), Repository(anyhow::Error) }
```

```rust
// src/domain/recommendation/video_outcome.rs
/// What a video says about its source's affinity.
pub enum VideoOutcome { ReallyWatched { at: DateTime<Utc> }, Abandoned, NotWatched }
impl VideoOutcome {
    pub fn of(video: &Video, legacy_bulk: &LegacyBulkMarks, now: DateTime<Utc>) -> Self;
}

// src/domain/recommendation/legacy_bulk_marks.rs
/// YouTube videos whose old watch (no `watched_via`) was one of ≥3 within 5 seconds.
pub struct LegacyBulkMarks(HashSet<YoutubeVideoId>);
impl LegacyBulkMarks {
    pub fn among(videos: &[Video]) -> Self;
    pub fn contains(&self, youtube_id: &YoutubeVideoId) -> bool;
}

// src/domain/recommendation/affinity_evidence.rs
pub enum AffinityEvidence {
    Video { published_at: DateTime<Utc>, outcome: VideoOutcome, favorite: bool },
    Discard { discarded_at: DateTime<Utc> },
}

// src/domain/recommendation/source_affinity.rs
pub struct SourceAffinity {
    /// 0..=1000, thousandths, so views stay `Eq`.
    pub score_per_mille: u32,
    /// 0..=100, of evaluated videos really watched.
    pub watched_share_percent: u32,
    pub never_watched: bool,
}
impl SourceAffinity {
    pub fn of(evidence: &[AffinityEvidence], now: DateTime<Utc>) -> Self;
    /// No evidence: 0.2, never watched.
    pub fn unknown() -> Self;
    pub fn score(&self) -> f64;
    /// Score ≥ 0.35.
    pub fn is_followed(&self) -> bool;
    /// Below followed and not never watched.
    pub fn is_wildcard_source(&self) -> bool;
}

// src/domain/recommendation/video_fatigue.rs
pub struct VideoFatigue { ignored_visits: u32 }
impl VideoFatigue {
    /// `impressions` of one YouTube video.
    pub fn of(impressions: &[HomeImpression], last_played_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Self;
    pub fn none() -> Self;
    pub fn is_fatigued_out(&self) -> bool;
    /// 1 − ignored / 8, floored at 0.
    pub fn factor(&self) -> f64;
}

// src/domain/recommendation/home_signals.rs
pub struct HomeSignals {
    pub affinities: HashMap<ShowKey, SourceAffinity>,
    pub fatigue: HashMap<YoutubeVideoId, VideoFatigue>,
    pub published_at: HashMap<YoutubeVideoId, DateTime<Utc>>,
    pub latest_visit: Option<HomeVisitId>,
}
impl HomeSignals {
    pub fn affinity_of(&self, source: &VideoSource) -> SourceAffinity;
    pub fn fatigue_of(&self, youtube_id: &YoutubeVideoId) -> VideoFatigue;
    /// Fatigued out or abandoned: out of every ranked row and Continue watching.
    pub fn is_held_back(&self, video: &Video, now: DateTime<Utc>) -> bool;
}

// src/domain/recommendation/home_ranking.rs
/// The one ranking: affinity × freshness (half-life 72 h) × fatigue factor, ties newest sync first.
pub fn ranked(videos: Vec<SourcedVideo>, signals: &HomeSignals, now: DateTime<Utc>) -> Vec<SourcedVideo>;
pub fn score_of(video: &SourcedVideo, signals: &HomeSignals, now: DateTime<Utc>) -> f64;

// src/domain/recommendation/new_for_you_reason.rs
pub enum NewForYouReason { HighAffinity { watched_share_percent: u32 }, FreshFromFollowed, Wildcard }

// src/domain/recommendation/new_for_you_pick.rs
pub struct NewForYouPick { pub video: SourcedVideo, pub reason: NewForYouReason }

// src/domain/recommendation/new_for_you.rs
/// Up to `limit − 1` picks plus the wildcard at index 2 when there are ≥2 picks.
pub fn new_for_you(videos: &[SourcedVideo], signals: &HomeSignals, now: DateTime<Utc>, limit: usize) -> Vec<NewForYouPick>;
```

```rust
// src/domain/services/home_signals_reader.rs
pub struct HomeSignalsReader {
    video_metadata_repository: Arc<dyn VideoMetadataRepository>,
    discarded_video_repository: Arc<dyn DiscardedVideoRepository>,
    home_impression_repository: Arc<dyn HomeImpressionRepository>,
    home_visit_repository: Arc<dyn HomeVisitRepository>,
    clock: Arc<dyn Clock>,
}
pub trait HomeSignalsReaderApi: Send + Sync {
    /// Affinity of every source of `videos`, fatigue and publish date of each YouTube video, latest visit.
    fn read(&self, videos: &[SourcedVideo]) -> anyhow::Result<HomeSignals>;
}

// src/domain/services/video_searcher.rs (changed): + home_signals_reader: HomeSignalsReader

// src/domain/services/home_visit_recorder.rs
pub struct HomeVisitRecorder {
    home_visit_repository: Arc<dyn HomeVisitRepository>,
    home_impression_repository: Arc<dyn HomeImpressionRepository>,
    video_play_repository: Arc<dyn VideoPlayRepository>,
    video_repository: Arc<dyn VideoRepository>,
    clock: Arc<dyn Clock>,
}
pub trait HomeVisitRecorderApi: Send + Sync {
    /// Continues the latest visit seen < 30 min ago, else starts one and prunes signals > 180 days.
    fn open(&self) -> Result<HomeVisit, OpenHomeVisitError>;
    /// Once per YouTube video per visit; the first is kept.
    fn record_impression(&self, video_id: &VideoId, spot: HomeSpot) -> Result<(), RecordImpressionError>;
}

// src/domain/services/video_play_recorder.rs
pub struct VideoPlayRecorder {
    video_play_repository: Arc<dyn VideoPlayRepository>,
    home_visit_repository: Arc<dyn HomeVisitRepository>,
    video_repository: Arc<dyn VideoRepository>,
    clock: Arc<dyn Clock>,
}
pub trait VideoPlayRecorderApi: Send + Sync {
    fn start(&self, video_id: &VideoId, origin: PlayOrigin) -> Result<VideoPlay, RecordPlayError>;
    /// An unknown play is ignored.
    fn record_progress(&self, play_id: VideoPlayId, position: PlaybackPosition, became_watched: bool) -> Result<(), RecordPlayError>;
}

// src/domain/services/video_watch_state_updater.rs (changed): + video_play_recorder: VideoPlayRecorder
pub trait VideoWatchStateUpdaterApi: Send + Sync {
    fn update(
        &self,
        id: &VideoId,
        position: PlaybackPosition,
        reported_duration: Option<VideoDuration>,
        was_watched: bool,
        play: Option<VideoPlayId>,
    ) -> Result<bool, UpdateWatchStateError>;
    // mark_video_watched → WatchedVia::Manual; mark_channel/playlist/category_watched → Bulk; adopt → Plex
}
```

```rust
// src/infrastructure/repositories/sqlite_home_visit_repository.rs
pub trait HomeVisitRepository: Send + Sync {
    /// Allocates the next id.
    fn insert(&self, started_at: DateTime<Utc>) -> anyhow::Result<HomeVisit>;
    fn find(&self, id: &HomeVisitId) -> anyhow::Result<Option<HomeVisit>>;
    fn find_latest(&self) -> anyhow::Result<Option<HomeVisit>>;
    fn save(&self, visit: &HomeVisit) -> anyhow::Result<()>;
    fn delete_started_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()>;
}

// src/infrastructure/repositories/sqlite_home_impression_repository.rs
pub trait HomeImpressionRepository: Send + Sync {
    /// Idempotent per (visit, YouTube video): the first is kept.
    fn insert(&self, impression: &HomeImpression) -> anyhow::Result<()>;
    fn list_seen_since(&self, since: DateTime<Utc>) -> anyhow::Result<Vec<HomeImpression>>;
    fn delete_seen_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()>;
}

// src/infrastructure/repositories/sqlite_video_play_repository.rs
pub trait VideoPlayRepository: Send + Sync {
    /// Allocates the next id.
    fn insert(&self, play: &NewVideoPlay) -> anyhow::Result<VideoPlay>;
    fn find(&self, id: &VideoPlayId) -> anyhow::Result<Option<VideoPlay>>;
    fn save(&self, play: &VideoPlay) -> anyhow::Result<()>;
    fn delete_started_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()>;
}

// src/infrastructure/repositories/sqlite_video_repository.rs (changed): reads and writes videos.watched_via
```

```sql
-- migrations/0036_home_signals.sql
-- How a video became watched: playback, manual, bulk or plex. NULL while
-- unwatched and for watches recorded before this column existed.
ALTER TABLE videos ADD COLUMN watched_via TEXT;

-- Home visits: a new one after 30 minutes without a home view.
CREATE TABLE IF NOT EXISTS home_visits (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    started_at TEXT NOT NULL,
    last_seen_at TEXT NOT NULL
);

-- The home cards seen in a visit, once per YouTube video per visit.
CREATE TABLE IF NOT EXISTS home_impressions (
    visit_id INTEGER NOT NULL,
    youtube_id TEXT NOT NULL,
    video_id TEXT NOT NULL,
    row_kind TEXT NOT NULL,
    category_id TEXT,
    position INTEGER NOT NULL,
    seen_at TEXT NOT NULL,
    UNIQUE (visit_id, youtube_id)
);
CREATE INDEX IF NOT EXISTS idx_home_impressions_seen_at ON home_impressions (seen_at);

-- Plays: where each started and how far it got.
CREATE TABLE IF NOT EXISTS video_plays (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    video_id TEXT NOT NULL,
    youtube_id TEXT NOT NULL,
    started_at TEXT NOT NULL,
    origin TEXT NOT NULL,
    visit_id INTEGER,
    row_kind TEXT,
    category_id TEXT,
    position INTEGER,
    furthest_position_seconds INTEGER NOT NULL DEFAULT 0,
    became_watched INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_video_plays_started_at ON video_plays (started_at);
CREATE INDEX IF NOT EXISTS idx_video_plays_visit ON video_plays (visit_id);
```

```ts
// web/src/api/types.ts (changed)
export type NewForYouReason =
  | { kind: 'high_affinity'; watched_share: number }
  | { kind: 'fresh_from_followed' }
  | { kind: 'wildcard' }
export interface NewForYouVideo extends HomeVideo { reason: NewForYouReason }
export type HomeRow = 'new_for_you' | 'continue_watching' | 'category' | 'quick_watches' | 'latest'
export interface HomeSpot { visit_id: number; row: HomeRow; position: number; category_id?: string }
export type PlayOrigin =
  | ({ origin: 'home' } & HomeSpot)
  | { origin: 'channel' | 'playlist' | 'category' | 'search' | 'favorites' | 'queue' }
export interface HomeVisit { id: number; started_at: string }
// HomeVideos: + new_for_you: NewForYouVideo[]; VideoProgress: + play_id?: number;
// Preferences: + home_show_new_for_you: boolean

// web/src/api/client.ts (changed)
export function startHomeVisit(): Promise<HomeVisit>
export function recordHomeImpression(videoId: string, spot: HomeSpot): Promise<void>
export function startVideoPlay(videoId: string, origin: PlayOrigin): Promise<{ id: number }>

// web/src/lib/newForYouReason.ts
export function reasonText(reason: NewForYouReason, sourceName: string): string

// web/src/lib/playOrigin.ts
/** Navigation state a link carries so the page it opens knows where the play came from. */
export interface PlayOriginState { playOrigin: PlayOrigin }
export function playOriginOf(state: unknown, page: WatchPage, pickedWhileSelected: boolean): PlayOrigin
export function watchPageOf(pathname: string): WatchPage

// web/src/hooks/useHomeVisit.ts
/** Starts or continues a home visit once per mount; its id once answered. */
export function useHomeVisit(): number | undefined

// web/src/hooks/useCardImpression.ts
/** Calls `onSeen` once the element has been ≥50% visible for 1 s continuously. */
export function useCardImpression(onSeen: (() => void) | undefined): (element: Element | null) => void

// web/src/hooks/useWatchProgress.ts (changed)
export function useWatchProgress(videoElement: HTMLVideoElement | null, video: Video | null, origin: PlayOrigin | null): void

// web/src/components/VideoGrid.tsx (changed props)
// reasonOf?: (video: HomeVideo) => string | null
// onCardSeen?: (video: HomeVideo, index: number) => void
// linkStateOf?: (video: HomeVideo, index: number) => PlayOriginState | undefined
```

## Call Stack

**Opening the home** (`POST /api/home/visits`)
- `home::start_home_visit(State<HomeVisitRecorder>)` → `run_blocking(|| recorder.open())`
  - `home_visit_repository.find_latest()`; `Some(v) if v.continues_at(now)` → `save(&v.with_last_seen_at(now))`, return it
  - else `home_visit_repository.insert(now)`; then `cutoff = now − 180 d`: `home_visit_repository.delete_started_before(cutoff)`, `home_impression_repository.delete_seen_before(cutoff)`, `video_play_repository.delete_started_before(cutoff)`
  - → `200 HomeVisitResponse { id, started_at }`

**Recording an impression** (`POST /api/home/visits/{id}/impressions`, body `{ video_id, row, position, category_id }`)
- `home::record_home_impression(State<HomeVisitRecorder>, Path(id), Json(req))`: `HomeVisitId::new(id)?`, `VideoId::new(required(video_id))?`, `CategoryId::new` when given, `HomeRow::new(required(row), category_id)?`, `RowPosition::new(required(position))?`
  - `recorder.record_impression(&video_id, HomeSpot { visit_id, row, position })`
    - `home_visit_repository.find(&visit_id)` → `VisitNotFound` (404); `video_repository.find(&video_id)` → `VideoNotFound` (404)
    - `home_impression_repository.insert(&HomeImpression { spot, youtube_id, video_id, seen_at: now })`
  - → `204`

**Starting a play** (`POST /api/videos/{id}/plays`, body `{ origin, visit_id, row, position, category_id }`)
- `videos::start_video_play(State<VideoPlayRecorder>, Path(id), Json(req))`: when `origin == "home"`: `required(visit_id, MISSING_HOME_VISIT)` etc. build `HomeSpot`; `PlayOrigin::new(required(origin), spot)?`
  - `recorder.start(&video_id, origin)` → find video (404), for `Home` find visit (404), `video_play_repository.insert(&NewVideoPlay { .., started_at: now })`
  - → `201 VideoPlayResponse { id }`

**Reporting progress** (`POST /api/videos/{id}/progress`, body + optional `play_id`)
- `videos::record_video_progress(State<VideoWatchStateUpdater>, ..)`: `play_id.and_then(|id| VideoPlayId::new(id).ok())` (a `play_id` that can name no play is ignored)
  - `updater.update(&id, position, duration, was_watched, play)`: `copies = find_copies`; `stale = !was_watched && any copy watched`; `before = any copy watched`; apply `Video::update_watch_state` (→ `WatchState::record_playback`, marking `WatchedVia::Playback`); when `!stale` and `play` is `Some`: `video_play_recorder.record_progress(play, position, !before && watched)` → `find` (unknown → `Ok(())`), `save(&play.record_progress(..))`
  - → `200 { watched }`

**Marking watched** — `mark_video_watched` → `video.mark_watched(now, WatchedVia::Manual)`; `mark_copies_watched` (channel / playlist / category) → `WatchedVia::Bulk`; `PlexWatchSyncer` → `adopt` → `WatchState::adopt` sets `WatchedVia::Plex`.

**Listing the home** (`GET /api/videos/home`)
- `videos::list_home_videos(State<VideoSearcher>)` → `list_home(HOME_LIMITS { new_for_you: 8, continue_watching: 3, category_sections: 3, category_videos: 6, quick_watches: 6, latest: 18 })`
  - `limits.following(&preferences)` (new_for_you → 0 when `home_show_new_for_you` off)
  - `videos = downloaded_across_sources()`; `signals = home_signals_reader.read(&videos)`:
    - `LegacyBulkMarks::among(videos)`; per video `video_metadata_repository.find(id)` → `published_at`
    - per source (`ShowKey`): evidence = `VideoOutcome::of(..)` per video + `discarded_video_repository.list(source)` → `SourceAffinity::of(&evidence, now)`
    - `home_impression_repository.list_seen_since(now − 30 d)` grouped by YouTube video → `VideoFatigue::of(&group, video.watch.last_played_at, now)`
    - `home_visit_repository.find_latest()` → `latest_visit`
  - `new_for_you = recommendation::new_for_you(&videos, &signals, now, limits.new_for_you)`
  - continue watching from the rest: `is_continuable(now)` (5 d) and `!signals.is_held_back(..)`, last played first, up to 3
  - category sections from the rest: pending = unwatched, not held back; ranked by pending count (unchanged); videos `ranked(pending, &signals, now)`, up to 6
  - quick watches from the rest: `ranked(quick, &signals, now)` minus held back, up to 6
  - latest from the rest: unchanged (sync time, once per source, nothing held back)
  - → `HomeResponse { new_for_you: [NewForYouVideoResponse { ..card fields, reason }], .. }`

**Web**
- `Home` → `useHomeVisit()` (`startHomeVisit` on mount) → each section's `VideoGrid` gets `onCardSeen(video, index)` → `useCardImpression` → `recordHomeImpression(video.id, { visit_id, row, position: index, category_id })`, deduplicated per visit; `linkStateOf` → `{ playOrigin: { origin: 'home', visit_id, row, position } }`; "New for you" `reasonOf` → `reasonText(video.reason, video.source.name)`.
- `SearchDialog` result link → state `{ playOrigin: { origin: 'search' } }`.
- `ChannelDetail` / `PlaylistDetail` / `CategoryDetail` / `FavoritesDetail` → `WatchView` → `playOriginOf(location.state, watchPageOf(location.pathname), pickedWhileSelected)` → `VideoPlayer` → `useWatchProgress(element, video, origin)`: on the session's first `play` event → `startVideoPlay(video.id, origin)` → `session.playId`; every `recordVideoProgress` / `beaconVideoProgress` body carries `play_id` when known.
- `PreferencesView` "Home sections" card → "New for you" switch (`home_show_new_for_you`), first.

## Test Plan

### 1. Through the entry point

**Home visits** — `src/application/http/home/tests.rs`
- `it_should_start_the_first_home_visit` — 200, id 1, started_at = clock.
- `it_should_continue_a_visit_seen_within_30_minutes` — visit seen 10 min ago → same id, original started_at, last_seen_at = now in the repository.
- `it_should_continue_a_visit_each_view_extends` — started 50 min ago, seen 25 min ago → same id.
- `it_should_start_a_new_visit_after_30_minutes_away` — seen exactly 30 min ago → id 2.
- `it_should_prune_signals_older_than_180_days_if_a_visit_starts` — 181-day-old visit, impression, play deleted; 179-day-old kept.
- `it_should_prune_nothing_if_a_visit_continues`.

**Home impressions** — `src/application/http/home/tests.rs`
- `it_should_record_an_impression` — 204, repository holds the impression of the YouTube video with row, position, seen_at.
- `it_should_keep_the_first_impression_of_a_youtube_video_in_a_visit` — second row and the playlist copy ignored; another visit records its own.
- `it_should_record_a_category_impression_with_its_category`.
- `it_should_fail_to_record_an_impression_if_category_missing` — 400 `category_id is required for the category row`.
- `it_should_fail_to_record_an_impression_if_row_unknown` — 400 with the row message (unmigrated db).
- `it_should_fail_to_record_an_impression_if_visit_not_found` — 404, nothing recorded.
- `it_should_fail_to_record_an_impression_if_video_not_found` — 404.

**Visits and impressions from the web** — `web/src/components/Home.test.tsx`
- `starts a home visit when the home opens` — exactly one `POST /api/home/visits`.
- `records a card seen for a second with its row and position` — IntersectionObserver stub shows the 2nd "New for you" card, fake timers +1 s → body `{ video_id, row: 'new_for_you', position: 1 }` to `/api/home/visits/1/impressions`.
- `records nothing for a card glimpsed under a second`.
- `records a card once per visit`.
- `records a category card with its category`.

**Plays** — `src/application/http/videos/tests.rs`
- `it_should_record_a_play_from_a_channel_page` — 201 `{ id: 1 }`, repository play with origin Channel, started_at now, furthest 0.
- `it_should_record_a_play_from_the_home_with_its_spot`.
- `it_should_fail_to_record_a_home_play_if_visit_missing` — 400 `visit_id is required for a play from the home`.
- `it_should_fail_to_record_a_play_if_origin_unknown` — 400 with the origin message.
- `it_should_fail_to_record_a_play_if_video_not_found` — 404.
- `it_should_fail_to_record_a_home_play_if_visit_not_found` — 404.

**Play origin from the web** — `web/src/App.test.tsx`, `ChannelDetail.test.tsx`, `hooks/useWatchProgress.test.tsx`
- `App.test.tsx`: `records a play from the home card it was opened from` — click first "New for you" card, element `play` event → body `{ origin: 'home', visit_id: 1, row: 'new_for_you', position: 0 }`.
- `App.test.tsx`: `records a play from search`.
- `ChannelDetail.test.tsx`: `records a play from the channel page when playback starts`; `records a play from the queue when another video is picked`; `records one play across pause and resume`.
- `useWatchProgress.test.tsx` (hook test: report timing): `sends the play id with every progress report`; `sends the play id with the beacon`; `keeps reporting without a play id when recording the play fails`.

**Progress updates its play** — `src/application/http/videos/tests.rs`
- `it_should_raise_the_play_furthest_position_on_progress`.
- `it_should_keep_the_play_furthest_position_if_seeking_back`.
- `it_should_count_a_play_watched_if_progress_crosses_90_percent`.
- `it_should_leave_the_play_unchanged_if_report_stale`.
- `it_should_ignore_an_unknown_play_on_progress` — 200 as without `play_id`.

**How a video became watched** — `videos/tests.rs`, `channels/tests.rs`, `tasks/sync_plex_watch_state_task/tests.rs`
- `it_should_record_playback_as_how_a_video_became_watched` (videos).
- `it_should_record_a_manual_mark_as_how_a_video_became_watched` (videos).
- `it_should_record_a_bulk_mark_when_marking_a_channel_watched` (channels).
- `it_should_record_plex_as_how_a_video_became_watched` (plex task).
- `it_should_forget_how_a_video_became_watched_if_rewatched` (videos).

**New for you picks** — `src/application/http/videos/tests.rs` (`list_home`)
- `it_should_list_a_fresh_video_of_a_followed_source_first_in_new_for_you` — the Aleix case.
- `it_should_leave_sources_not_followed_out_of_new_for_you`.
- `it_should_leave_videos_older_than_7_days_out_of_new_for_you`.
- `it_should_leave_started_videos_out_of_new_for_you`.
- `it_should_leave_fatigued_out_videos_out_of_new_for_you`.
- `it_should_cap_new_for_you_at_7_picks_and_a_wildcard`.

**Affinity follows real watches** — `src/application/http/videos/tests.rs`
- `it_should_not_count_bulk_marks_as_watches_for_new_for_you`.
- `it_should_not_count_plex_marks_as_watches_for_new_for_you`.
- `it_should_not_count_old_same_instant_marks_as_watches_for_new_for_you`.
- `it_should_drop_a_source_from_new_for_you_once_its_new_videos_go_unwatched` — GothamChess case.
- `it_should_bring_a_source_back_to_new_for_you_once_watching_resumes`.

**Wildcard** — `src/application/http/videos/tests.rs`
- `it_should_put_the_wildcard_third_in_new_for_you`.
- `it_should_list_no_wildcard_if_fewer_than_2_picks`.
- `it_should_never_pick_the_wildcard_from_a_never_watched_source`.
- `it_should_rotate_the_wildcard_with_the_latest_visit` — visits 4 then 5 over 3 candidates → 2nd then 3rd.
- `it_should_never_pick_a_fatigued_out_wildcard`.

**Reasons** — `src/application/http/videos/tests.rs`
- `it_should_explain_a_pick_by_its_source_watched_share` — `{ kind: "high_affinity", watched_share: 0.8 }` in the response DTO.
- `it_should_explain_a_pick_as_fresh_from_a_followed_source`.
- `it_should_explain_the_wildcard`.

**New for you on the home page** — `web/src/components/Home.test.tsx`
- `shows new for you above every other section`.
- `shows the reason of each new for you card` — the three texts.
- `shows no reason on cards of other sections`.
- `hides new for you when it has no videos`.

**Fatigue and abandonment in the rows** — `src/application/http/videos/tests.rs`
- `it_should_sink_a_video_ignored_across_visits` — quick watches order flips after 4 ignored visits.
- `it_should_leave_a_fatigued_out_video_out_of_ranked_rows_but_in_latest`.
- `it_should_reset_fatigue_once_the_video_is_played`.
- `it_should_leave_an_abandoned_video_out_of_continue_watching_and_ranked_rows` — 3-hour video at 12 min, 4 days → only in Latest.

**Continue watching** — `src/application/http/videos/tests.rs`
- `it_should_cap_continue_watching_at_3`.
- `it_should_leave_videos_not_played_for_5_days_out_of_continue_watching`.
- `it_should_leave_fatigued_out_videos_out_of_continue_watching`.

**Ranked rows** — `src/application/http/videos/tests.rs`
- `it_should_order_quick_watches_by_score`.
- `it_should_order_quick_watches_with_equal_scores_by_sync_time`.
- `it_should_order_category_section_videos_by_score`.
- `it_should_not_count_fatigued_out_videos_when_ranking_categories`.
- `it_should_not_repeat_a_new_for_you_video_below`.
- `it_should_keep_latest_videos_chronological_whatever_their_score`.

**New for you preference** — `src/application/http/videos/tests.rs`, `src/application/http/preferences/tests.rs`, then web `PreferencesView.test.tsx`
- `it_should_leave_new_for_you_empty_if_turned_off` — its video shows under Quick watches.
- `it_should_read_home_show_new_for_you_as_true_by_default`.
- `it_should_save_home_show_new_for_you`.
- web: `turns new for you off` — PATCH body `{ home_show_new_for_you: false }`, switch first in "Home sections".

### 2. Real adapters

**`sqlite_home_visit_repository.rs`**
- `it_should_allocate_sequential_visit_ids`.
- `it_should_find_the_latest_visit`.
- `it_should_save_when_a_visit_was_last_seen`.
- `it_should_delete_visits_started_before_the_cutoff`.

**`sqlite_home_impression_repository.rs`**
- `it_should_keep_the_first_impression_per_visit_and_youtube_video`.
- `it_should_round_trip_a_category_impression`.
- `it_should_list_impressions_seen_since`.
- `it_should_delete_impressions_seen_before_the_cutoff`.

**`sqlite_video_play_repository.rs`**
- `it_should_round_trip_a_home_play`.
- `it_should_round_trip_a_channel_play`.
- `it_should_save_play_progress`.
- `it_should_delete_plays_started_before_the_cutoff`.

**`sqlite_video_repository.rs`**
- `it_should_round_trip_how_a_video_became_watched`.
- `it_should_read_an_old_watch_without_its_kind`.

### 3. Below the entry point

- `src/domain/recommendation/source_affinity.rs` (supports "Affinity follows real watches", "New for you picks"): `it_should_score_a_source_with_nothing_to_evaluate_at_0_2`, `it_should_score_a_kept_up_source_above_0_6`, `it_should_score_a_rarely_watched_source_below_0_2`, `it_should_ignore_fresh_unwatched_videos`, `it_should_fall_once_new_videos_go_unwatched`, `it_should_recover_once_watching_resumes`, `it_should_leave_videos_older_than_90_days_out`, `it_should_evaluate_only_the_20_most_recent_videos`, `it_should_credit_a_fast_watch_fully`, `it_should_credit_a_late_watch_0_8`, `it_should_raise_affinity_for_a_favorite`, `it_should_lower_affinity_for_a_discard`, `it_should_lower_affinity_for_an_abandoned_video`, `it_should_round_the_watched_share`, `it_should_count_a_source_without_real_watches_as_never_watched`.
- `src/domain/recommendation/legacy_bulk_marks.rs` (supports "Affinity follows real watches"): `it_should_flag_3_watches_within_5_seconds`, `it_should_not_flag_2_close_watches`, `it_should_count_copies_of_one_youtube_video_once`, `it_should_ignore_watches_with_a_known_kind`.
- `src/domain/recommendation/video_outcome.rs` (supports "Affinity follows real watches"): `it_should_count_playback_and_manual_watches_as_real`, `it_should_count_half_watched_as_real`, `it_should_not_count_bulk_or_plex_watches`, `it_should_count_an_abandoned_video`.
- `src/domain/recommendation/video_fatigue.rs` (supports "Fatigue and abandonment in the rows"): `it_should_count_ignored_visits_after_the_last_play`, `it_should_count_each_visit_once`, `it_should_forget_impressions_older_than_30_days`, `it_should_fatigue_out_at_8_ignored_visits`, `it_should_lower_the_factor_per_ignored_visit`.
- `src/domain/video/watch_state.rs` (supports "Fatigue and abandonment in the rows", "Continue watching"): `it_should_abandon_a_video_dropped_early_3_days_ago`, `it_should_not_abandon_a_recently_dropped_video`, `it_should_not_abandon_a_video_played_past_10_percent`, `it_should_not_abandon_a_never_played_video`, `it_should_not_abandon_a_video_of_unknown_duration`, `it_should_continue_only_within_5_days`.
- `src/domain/home_visit/home_row.rs`, `row_position.rs`, `src/domain/video_play/play_origin.rs` (support "Home impressions", "Plays"): every accepted and rejected input with its exact message.
- `web/src/lib/newForYouReason.test.ts` (supports "Reasons"): one test per reason kind.
- `web/src/lib/playOrigin.test.ts` (supports "Plays"): `home state wins`, `picked while another video was selected is the queue`, `otherwise the page`.

### 4. End to end

- `e2e-tests/tests/homeRecommendations.spec.js`: `shows a fresh video of a watched channel first in New for you and records its impression and play` — the "Home Recommendations Coverage" scenario; hits the three new routes for route coverage.
