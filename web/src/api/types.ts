// Response shapes of the Rust HTTP API, mirroring the serde DTOs under
// `src/application/http/*/dto.rs`. Timestamps are ISO 8601 strings.

export type VideoStatus =
  | 'PENDING'
  | 'IN_PROGRESS'
  | 'DOWNLOADED'
  | 'RETRYING'
  | 'FAILED'
  | 'UNAVAILABLE'
  | 'DISCARDED'

/** A video step's status; only the download is ever `IN_PROGRESS`. */
export type StepStatus =
  | 'PENDING'
  | 'IN_PROGRESS'
  | 'RETRYING'
  | 'DONE'
  | 'UNAVAILABLE'
  | 'FAILED'
  | 'DISCARDED'

export type VideoStepName =
  | 'download'
  | 'thumbnail'
  | 'subtitles'
  | 'chapters'
  | 'quality'
  | 'summary'
  | 'categorization'

/** Where one of a video's steps stands. */
export interface Step {
  status: StepStatus
  failed_attempts: number
  /** When the next attempt is due, only while retrying. */
  next_attempt_at: string | null
  /** Why the step last failed, while retrying or failed (download only). */
  failure: string | null
}

export type VideoSteps = Record<VideoStepName, Step>

export type VideoQuality = 'high' | 'mid' | 'low'

/** An entry of `GET /api/channels`. */
export interface ChannelListItem {
  id: string
  name: string
  /** The channel's YouTube id (`UC…`), stable across handle and name changes. */
  youtube_channel_id: string
  path: string
  quality: VideoQuality
  video_limit: number
  reconcile_interval_minutes: number
  avatar_filename: string | null
  /** Whether the channel's videos get an AI summary. */
  summaries_enabled: boolean
  /** Whether AI sorts the channel's videos into categories. */
  categorization_enabled: boolean
  unwatched_count: number
  /** Still downloading or fetching something: it can't be moved yet. */
  work_in_progress: boolean
  /** When its videos were last synced from YouTube; null until the first sync. */
  last_synced_at: string | null
  /** Its favorite videos, Unavailable and Discarded ones not counted. */
  favorite_count: number
}

/** An entry of `GET /api/playlists`. */
export interface PlaylistListItem {
  id: string
  name: string
  path: string
  quality: string
  kind: string
  exclude_from_home: boolean
  hide_unwatched_count: boolean
  reconcile_interval_minutes: number
  /** Whether the playlist's videos get an AI summary. */
  summaries_enabled: boolean
  /** Whether AI sorts the playlist's videos into categories. */
  categorization_enabled: boolean
  /** Whether a downloaded video that leaves the YouTube playlist stays, as Kept. */
  keep_removed_videos: boolean
  created_at: string
  unwatched_count: number
  /** Still downloading or fetching something: it can't be moved yet. */
  work_in_progress: boolean
  /** When its videos were last synced from YouTube; null until the first sync. */
  last_synced_at: string | null
  /** Its favorite videos, Unavailable and Discarded ones not counted. */
  favorite_count: number
}

/** A sidebar/detail library entry: what channels and playlists share. */
export interface LibraryItem {
  id: string
  name: string
  path: string
  avatar_filename?: string | null
  unwatched_count?: number
  exclude_from_home?: boolean
  hide_unwatched_count?: boolean
  /** Its favorite videos, which deleting it deletes too. */
  favorite_count?: number
}

/** An entry of `GET /api/playlists/:id/videos` and `/api/channels/:handle/videos`. */
export interface Video {
  /** This stored video's own id, one per channel or playlist holding it. */
  id: string
  /** The YouTube video's id, shared by every stored copy of it. */
  youtube_id: string
  title: string
  status: VideoStatus
  steps: VideoSteps
  quality: string | null
  filename: string | null
  thumbnail_filename: string | null
  duration_seconds: number | null
  created_at: string
  updated_at: string
  watched: boolean
  position_seconds: number
  /** Unwatched with a saved position past the started threshold (see `watch-state`). */
  in_progress: boolean
  synced_at: string | null
  published_at: string | null
  channel_name: string | null
  /** The fetched subtitles' language code (e.g. `en`), null until fetched. */
  subtitle_language: string | null
  /** YouTube chapters in playback order; empty when none or not checked yet. */
  chapters: Chapter[]
  /** The AI summary; null when the video has none or it is hidden. */
  summary: string | null
  /** Its episode number on disk (a playlist's S01E<n>); null until assigned. */
  episode: number | null
  /** Whether its YouTube video is a favorite (see `video-favorites`). */
  favorite: boolean
  /** A favorite its channel or playlist keeps though it no longer lists it. */
  kept: boolean
}

/** One of a video's chapters, in whole seconds from the start of the video. */
export interface Chapter {
  start_seconds: number
  end_seconds: number
  title: string
}

export interface HomeVideoSource {
  kind: 'playlist' | 'channel'
  id: string
  name: string
  path: string
  avatar_filename: string | null
}

export interface HomeVideo {
  /** This stored video's own id, one per channel or playlist holding it. */
  id: string
  /** The YouTube video's id, shared by every stored copy of it. */
  youtube_id: string
  title: string
  thumbnail_filename: string | null
  duration_seconds: number | null
  watched: boolean
  position_seconds: number
  /** Unwatched with a saved position past the started threshold (see `watch-state`). */
  in_progress: boolean
  /** When YouTube published the video (RFC 3339), `null` when unknown. */
  published_at: string | null
  source: HomeVideoSource
  /** Categories having the YouTube video, in category-name order. */
  category_ids: string[]
  /** Whether its YouTube video is a favorite (see `video-favorites`). */
  favorite: boolean
}

/** Response of `GET /api/videos/search`. */
export interface VideoSearchResults {
  videos: HomeVideo[]
}

/** An entry of `GET /api/categories/:id/videos`: a source's video, with where it's listed from. */
export interface CategoryVideo extends Video {
  source: HomeVideoSource
  /** Categories having the YouTube video, in category-name order. */
  category_ids: string[]
}

/** A "More about <name>" home section: a category and its pending videos. */
export interface HomeCategorySection {
  id: string
  name: string
  color: string
  videos: HomeVideo[]
}

/** Why a "New for you" card is there. `watched_share` is 0..1. */
export type NewForYouReason =
  | { kind: 'high_affinity'; watched_share: number }
  | { kind: 'fresh_from_followed' }
  | { kind: 'wildcard' }

export type Mood = 'listen' | 'focus'

/** Why a mood row card is there. `watched_share` is 0..1. */
export type MoodReason =
  | { kind: 'topic_affinity' }
  | { kind: 'high_affinity'; watched_share: number }
  | { kind: 'mood' }

export interface MoodVideo extends HomeVideo {
  reason: MoodReason
}

export interface NewForYouVideo extends HomeVideo {
  reason: NewForYouReason
}

export type HomeRow =
  | 'new_for_you'
  | 'wildcard'
  | Mood
  | 'continue_watching'
  | 'category'
  | 'quick_watches'
  | 'latest'

/** Where a card sat in a home visit; `category_id` only on the `category` row. */
export interface HomeSpot {
  visit_id: number
  row: HomeRow
  position: number
  category_id?: string
}

/** Where a play started from. */
export type PlayOrigin =
  | ({ origin: 'home' } & HomeSpot)
  | { origin: 'channel' | 'playlist' | 'category' | 'search' | 'favorites' | 'queue' }

/** Response of `POST /api/home/visits`. */
export interface HomeVisit {
  id: number
  started_at: string
}

/** Response of `GET /api/videos/home`. */
export interface HomeVideos {
  new_for_you: NewForYouVideo[]
  continue_watching: HomeVideo[]
  categories: HomeCategorySection[]
  quick_watches: HomeVideo[]
  latest: HomeVideo[]
  listen: MoodVideo[]
  focus: MoodVideo[]
}

/** An entry of `GET /api/tasks`. `status` is `pending` or `running`. */
export interface Task {
  id: number
  task_type: string
  status: string
  retries: number
  run_at: string
  created_at: string
  /** When the running attempt started; null while pending. */
  started_at: string | null
  last_error: string | null
  payload: Record<string, string>
}

/** Response of `GET /api/directories`. `root` is the absolute videos root. */
export interface DirectoryListing {
  root: string
  path: string
  entries: { name: string }[]
}

/** Response of `POST /api/channels`. */
export interface CreatedChannel {
  id: string
  name: string
  youtube_channel_id: string
  quality: string
  video_limit: number
  reconcile_interval_minutes: number
  path: string
  avatar_filename: string | null
  summaries_enabled: boolean
  categorization_enabled: boolean
  created_at: string
}

/** Response of `GET /api/playlists/preview`. */
export interface PlaylistPreview {
  id: string
  title: string
  video_count: number
}

/** Response of `GET /api/channels/preview`. */
export interface ChannelPreview {
  id: string
  title: string
  avatar_url: string | null
}

export interface VideoProgress {
  position_seconds: number
  duration_seconds?: number
  /** Whether the video was watched when the current playback session began. */
  was_watched: boolean
  /** The play this report belongs to, once recorded. */
  play_id?: number
  /** Seconds actually played during that play, seeks excluded. */
  played_seconds?: number
}

/** Response of `POST /api/videos/:id/progress`. */
export interface RecordProgressResponse {
  watched: boolean
}

/** An entry of the repository's `announcements/announcements.json`. */
export interface Announcement {
  id: string
  text: string
}

/** Which kind of build the daemon runs: a stable release, an unreleased `main` build, or a local one. */
export type BuildChannel = 'release' | 'edge' | 'dev'

/** The commit a build was made from. `date` is an RFC 3339 commit date. */
export interface BuildCommit {
  sha: string
  subject: string
  date: string
}

/** Response of `GET /api/version`. */
export interface AppVersion {
  version: string
  channel: BuildChannel
  /** Null for local builds. */
  commit: BuildCommit | null
}

/** An entry of `GET /api/categories`. Members are channel handles and playlist IDs. */
export interface Category {
  id: string
  name: string
  /** Lowercase `#rrggbb`. */
  color: string
  /** What the user wrote to describe the videos it should hold. */
  ai_prompt: string | null
  unwatched_count: number
  /** Stored videos with an AI verdict for it. */
  ai_verdict_count: number
  channels: string[]
  playlists: string[]
}

/** Response of `GET /api/categories`. */
export interface CategoryList {
  categories: Category[]
  /** Distinct unwatched videos across every category. */
  unwatched_total: number
}

/** Body of `PUT /api/categories/:id/members`: the category's members, exactly. */
export interface CategoryMembers {
  channels: string[]
  playlists: string[]
}

/** Body of `POST /api/categories`. */
export interface NewCategory extends CategoryMembers {
  name: string
  color: string
  ai_prompt?: string
}

/** Response of `POST /api/categories`. */
export interface CreatedCategory {
  id: string
  name: string
  color: string
  ai_prompt: string | null
  channels: string[]
  playlists: string[]
}

/** The provider every AI feature runs on. */
export type AiProvider = 'ollama' | 'anthropic'

/** How much an Anthropic model reasons before answering. */
export type Effort = 'low' | 'medium' | 'high'

/** Response of `GET`/`PATCH /api/preferences`: every preference. */
export interface Preferences {
  categories_enabled: boolean
  home_show_continue_watching: boolean
  home_show_categories: boolean
  home_show_quick_watches: boolean
  home_show_latest: boolean
  home_show_new_for_you: boolean
  home_show_moods: boolean
  theme: 'light' | 'dark'
  ai_enabled: boolean
  ollama_url: string | null
  summaries_enabled: boolean
  summaries_model: string
  summaries_context_length: number
  summaries_temperature: number
  summaries_thinking: boolean
  /** The saved prompt, or the shipped one when none is saved. */
  summaries_prompt: string
  summaries_prompt_is_default: boolean
  tagging_enabled: boolean
  tagging_model: string
  tagging_context_length: number
  anthropic_tagging_model: string
  anthropic_tagging_effort: Effort
  categorization_enabled: boolean
  categorization_model: string
  /** The saved length, or what Auto sizes it to now. */
  categorization_context_length: number
  /** Whether it is Auto: sized from the categories with an AI prompt. */
  categorization_context_length_is_auto: boolean
  categorization_temperature: number
  categorization_thinking: boolean
  /** The saved prompt, or the shipped one when none is saved. */
  categorization_prompt: string
  categorization_prompt_is_default: boolean
  ai_provider: AiProvider
  /** Read-only: whether the daemon has an Anthropic key. */
  anthropic_available: boolean
  anthropic_summaries_model: string
  anthropic_summaries_effort: Effort
  anthropic_categorization_model: string
  anthropic_categorization_effort: Effort
  plex_playlist_watched: PlexPlaylistWatched
  plex_playlist_order: PlexPlaylistOrder
}

/** Whether a category's Plex playlist keeps watched episodes or drops them. */
export type PlexPlaylistWatched = 'keep' | 'drop'

/** The order a category's Plex playlist lists its episodes in. */
export type PlexPlaylistOrder = 'newest_first' | 'oldest_first'

/** Response of `GET /api/plex`: the Plex integration as its syncs last saw it. */
export interface PlexStatus {
  configured: boolean
  connection: PlexConnection | null
  syncs: PlexSync[]
}

/** The Plex server as the latest sync of any kind saw it. */
export interface PlexConnection {
  checked_at: string
  reachable: boolean
  error: string | null
  version: string | null
  libraries: string[]
}

export type PlexSyncKind = 'watch_state' | 'labels'

/** Where one Plex sync stands. */
export interface PlexSync {
  kind: PlexSyncKind
  last_run_at: string | null
  last_error: string | null
  next_run_at: string | null
  running: boolean
}

/**
 * Body of `PATCH /api/preferences`: only the preferences to change.
 * `ollama_url: ""` unsets the URL; `summaries_prompt: null` and
 * `categorization_prompt: null` go back to the shipped prompt;
 * `categorization_context_length: null` goes back to Auto.
 */
export type PreferencesPatch = Partial<
  Omit<
    Preferences,
    | 'ollama_url'
    | 'summaries_prompt'
    | 'summaries_prompt_is_default'
    | 'categorization_context_length'
    | 'categorization_context_length_is_auto'
    | 'categorization_prompt'
    | 'categorization_prompt_is_default'
    | 'anthropic_available'
  >
> & {
  ollama_url?: string
  categorization_context_length?: number | null
  summaries_prompt?: string | null
  categorization_prompt?: string | null
}

/** Response of `GET /api/llm/ollama?url=`: an Ollama server and its models. */
export interface OllamaServer {
  version: string
  models: OllamaModel[]
}

export interface OllamaModel {
  name: string
  size_bytes: number
  /** Whether the model can think before answering. */
  thinking: boolean
}

/** Response of `GET /api/llm/anthropic`: the models the key can use. */
export interface AnthropicServer {
  /** Newest first, as Anthropic lists them. */
  models: AnthropicModel[]
}

export interface AnthropicModel {
  /** The model id, e.g. `claude-haiku-5-5`. */
  name: string
  display_name: string
  /** The most input tokens it takes. */
  context_window: number
}

/** Where a video's membership of a category comes from. */
export type CategoryOrigin = 'source' | 'ai' | 'user'

export type Verdict = 'yes' | 'no' | 'failed'

/** One category as offered for one video copy. */
export interface VideoCategoryChoice {
  id: string
  name: string
  color: string
  belongs: boolean
  /** `source` whenever the video's channel or playlist is a member. */
  from: CategoryOrigin | null
  verdict: Verdict | null
}

/** Response of `GET /api/videos/:id/categories`, in name order. */
export interface VideoCategories {
  /** Whether the video's channel or playlist has AI categorization on. */
  categorization_enabled: boolean
  categories: VideoCategoryChoice[]
}

/** The home visits of one 7-day period and how many of them are hits. */
export interface MetricsWeek {
  starts_at: string
  ends_at: string
  visits: number
  hits: number
}

export interface RowHits {
  row: HomeRow
  cards_seen: number
  plays: number
  hits: number
}

/** `position` is 0-based in the row. */
export interface ClickedPosition {
  row: HomeRow
  position: number
  plays: number
}

export interface SourceCatchUp {
  source_name: string
  watched: number
  median_delay_minutes: number
}

/** Response of `GET /api/home/metrics`; `weeks` newest first. */
export interface HomeMetrics {
  weeks: MetricsWeek[]
  rows: RowHits[]
  positions: ClickedPosition[]
  top_row: { seen: number; ignored: number }
  catch_up: SourceCatchUp[]
}
