## Review

- A new per-video AI step tags each video's mood and up to 3 topics; the home gets "🎧 Just listen" and "🧠 Focus" rows and ranks by a topic-adjusted affinity. Example: with AI on, after GothamChess's World Championship recaps were watched, the home lists his new recap first in "🧠 Focus" reading "You often watch videos like this from GothamChess", and "Quick watches" and "More about…" are gone.
- Built on `main`'s ranking (#226 merged): mood rows use `home_ranking::ranked`, and `score_of` takes a video affinity (source affinity + most telling topic's share − source's tagged share), not a separate mood-row score.
- Topic adjustment uses the topic whose share differs most from the source's, not the max or mean of topics: a generic topic every video of a channel has (`chess`) moves nothing.
- Tagging is its own step, task (`tag_video`) and lane (`Tagging`), not part of categorization nor the `Summaries` lane: most videos never get categorized, and a backfill must not hold summaries back.
- Backfill is a `backfill_tags` Light-lane task that queues `tag_video` per eligible Pending video (scheduled on tagging becoming available and at start), not a migration nor a per-pass cap: the sync pass would tag the same set anyway; the task makes it start at once and logs counts.
- Source mood fallback lives in the home (dominant mood of ≥5 tagged, ≥70%), plus the counts in the prompt as a prior, not a stored "inferred" tag.
- New types: `Mood`, `Topic`, `TagAuthor`, `VideoTags`, `TopicVocabulary`, `SourceMoods`, `TaggingAnswer`, `TaggingQuestion`, `TaggingCall`, `TagBackfill`, `TaggingSettings`, `TaggingModel`, `TopicAffinity`, `VideoAffinity`, `MoodReason`, `MoodPick`, `MoodPicks`, `MoodVideoView`; services `VideoTagger`, `TagBackfiller`; port `VideoTagsRepository`. Changed: `Video`, `Preferences`, `AnthropicSettings`, `HomeSignals`, `HomeVideos`, `HomeLimits`, `HomeRow`, `Task`, `TaskLane`, `VideoSyncStep`, `VideoOwner`.
- Schema: migration `0037_video_tagging.sql` (3 `videos` columns, `video_tags`, `video_topics`). API: `GET /api/videos/home` gains `listen`/`focus`; preferences gain 6 fields; impressions/plays accept rows `listen`/`focus`; tasks `tag_video`, `backfill_tags`.
- Out of scope: outside context, manual correction, showing topics or moods on cards (beyond row and reason), metrics, changes to summaries or categorization, an editable tagging prompt.
- Assumptions (decided without asking, from the brief's suggested defaults): moods `listen`/`focus`/`light` + `unsure`; `tagging_enabled` global, default on; 150 topics offered; ≥5 evaluated videos per (source, topic); ≥3 own-mood candidates per row; mood rows of 6; one `home_show_moods` switch for both rows; tags per stored video row (a video in a channel and a playlist is tagged twice, rare); Ollama tagging runs at temperature 0 without thinking, context default 8192; tagging not shown in a video's steps.
- Risks: model drift in topic vocabulary despite normalization and reuse; Haiku cost of a big backfill (~1.5k input tokens per video, documented); `VideoSearcher::list_home` grows again.
- Check: the test names in ## Test Plan are the behaviour contract; review those and the verification report, not the prose below.
- Decided while building: a SQL trigger on `videos` deletes a video's tags and topics, not `ChannelDeleter`, `PlaylistDeleter` and the reconcilers, so no path that deletes a video can leave tags behind and `VideoTagsRepository` has no delete.
- Decided while building (asked, Q4: fix the failing contract test): the diagnostic probe asks `default,android,ios,web_safari` instead of `android,tv,ios,web_safari`: `tv` answers "The page needs to be reloaded." for playable videos, and without `default` the other clients offer no format.

## Diagrams

Colours: green = new, yellow = changed, red = removed, plain = unchanged.

```mermaid
---
title: Tagging and home types
---
classDiagram
  class VideoTagger {
    +tag(video) VideoStepOutcome
  }
  class TagBackfiller {
    +request_backfill(run_at)
    +backfill() TagBackfill
  }
  class VideoTagsRepository {
    <<port>>
  }
  class VideoTags {
    video_id
    mood
    topics
    decided_by
    model
    tagged_at
  }
  class TaggingQuestion
  class TopicVocabulary
  class HomeSignals
  class TopicAffinity
  class VideoAffinity
  class mood_rows {
    <<fn>>
  }
  class VideoSearcher
  class LlmServerRepository {
    <<port>>
  }
  VideoTagger --> TaggingQuestion
  VideoTagger --> VideoTagsRepository
  VideoTagger --> LlmServerRepository
  TaggingQuestion --> TopicVocabulary
  VideoTagsRepository --> VideoTags
  TagBackfiller --> VideoTagsRepository
  HomeSignals --> VideoTags
  HomeSignals --> TopicAffinity
  HomeSignals --> VideoAffinity
  VideoSearcher --> mood_rows
  mood_rows --> HomeSignals
  class VideoTagger:::new
  class TagBackfiller:::new
  class VideoTagsRepository:::new
  class VideoTags:::new
  class TaggingQuestion:::new
  class TopicVocabulary:::new
  class TopicAffinity:::new
  class VideoAffinity:::new
  class mood_rows:::new
  class HomeSignals:::changed
  class VideoSearcher:::changed
  classDef new fill:#d4f5d4,stroke:#2e7d32,color:#000
  classDef changed fill:#fff1c2,stroke:#b58900,color:#000
  classDef removed fill:#f8d4d4,stroke:#c62828,stroke-dasharray:4,color:#000
```

```mermaid
---
title: Tagging tables
---
erDiagram
  videos ||--o| video_tags : "tagged"
  video_tags ||--o{ video_topics : "has"
  videos {
    TEXT id PK
    TEXT tagging_status
    INTEGER tagging_failed_attempts
    TEXT tagging_last_failed_at
  }
  video_tags {
    TEXT video_id PK
    TEXT mood
    TEXT decided_by
    TEXT model
    TEXT tagged_at
  }
  video_topics {
    TEXT video_id PK
    TEXT topic PK
    INTEGER position
  }
  class videos changed
  class video_tags new
  class video_topics new
  classDef new fill:#d4f5d4,stroke:#2e7d32,color:#000
  classDef changed fill:#fff1c2,stroke:#b58900,color:#000
  classDef removed fill:#f8d4d4,stroke:#c62828,stroke-dasharray:4,color:#000
```

## Types & Signatures

```sql
-- migrations/0037_video_tagging.sql
ALTER TABLE videos ADD COLUMN tagging_status TEXT NOT NULL DEFAULT 'PENDING';
ALTER TABLE videos ADD COLUMN tagging_failed_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE videos ADD COLUMN tagging_last_failed_at TEXT;
-- A video's AI tags, at most one row per video; mood NULL when the model was unsure.
CREATE TABLE IF NOT EXISTS video_tags (
    video_id TEXT PRIMARY KEY,
    mood TEXT,
    decided_by TEXT NOT NULL,
    model TEXT NOT NULL,
    tagged_at TEXT NOT NULL
);
-- Its topics, in the model's order.
CREATE TABLE IF NOT EXISTS video_topics (
    video_id TEXT NOT NULL,
    topic TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (video_id, topic)
);
CREATE INDEX IF NOT EXISTS idx_video_topics_topic ON video_topics (topic);
```

```rust
// src/domain/video_tags/mood.rs
pub enum Mood { Listen, Focus, Light }
impl Mood {
    pub fn parse(value: &str) -> Result<Self, ValidationError>; // "listen" | "focus" | "light"
    pub fn as_str(&self) -> &'static str;
}

// src/domain/video_tags/topic.rs
/// Lowercase, letters and digits joined by single hyphens, 1..=40 chars.
pub struct Topic(String);
impl Topic {
    pub fn new(raw: impl Into<String>) -> Result<Self, ValidationError>; // normalizes
    pub fn as_str(&self) -> &str;
    /// Without hyphens and a final "s": equal keys are the same topic.
    pub fn reuse_key(&self) -> String;
}

// src/domain/video_tags/tag_author.rs
pub enum TagAuthor { Ai }

// src/domain/video_tags/video_tags.rs
pub struct VideoTags {
    pub video_id: VideoId,
    pub mood: Option<Mood>,
    pub topics: Vec<Topic>,
    pub decided_by: TagAuthor,
    pub model: String,
    pub tagged_at: DateTime<Utc>,
}
impl VideoTags {
    pub fn answered(video_id: VideoId, answer: TaggingAnswer, model: &str, now: DateTime<Utc>) -> Self;
}

// src/domain/video_tags/topic_vocabulary.rs
pub const OFFERED_TOPICS: usize = 150;
pub struct TopicVocabulary { topics: Vec<Topic> } // most used first, ties by name
impl TopicVocabulary {
    pub fn most_used(tags: &[VideoTags], limit: usize) -> Self;
    pub fn topics(&self) -> &[Topic];
    /// The topic in use with the same reuse key, else `topic`.
    pub fn reuse(&self, topic: Topic) -> Topic;
}

// src/domain/video_tags/source_moods.rs
pub struct SourceMoods { pub listen: usize, pub focus: usize, pub light: usize }
impl SourceMoods {
    pub fn of(tags: &[VideoTags]) -> Self;
    /// The mood of ≥70% of ≥5 videos with a mood.
    pub fn dominant(&self) -> Option<Mood>;
}

// src/domain/video_tags/tagging_answer.rs
pub struct TaggingAnswer { pub mood: Option<Mood>, pub topics: Vec<Topic> }
impl TaggingAnswer {
    /// The JSON object after the last `</think>`: a known mood or "unsure", topics
    /// normalized, reused, deduplicated, first 3; `None` when unusable.
    pub fn parse(content: &str, vocabulary: &TopicVocabulary) -> Option<Self>;
}

// src/domain/video_tags/tagging_call.rs
pub struct TaggingCall {
    pub model: String,
    pub context_length: ContextLength,
    pub effort: Effort,
    pub max_output_tokens: u32,
}
impl TaggingCall {
    pub fn ollama(settings: &TaggingSettings) -> Self;
    pub fn anthropic(settings: &AnthropicSettings) -> Self;
}

// src/domain/video_tags/tagging_question.rs
pub const DESCRIPTION_CHARS: usize = 1_500;
pub const YOUTUBE_TAGS: usize = 15;
pub struct TaggingQuestion { /* title, source_name, minutes, chapters, description, genre, tags, summary, source_moods, vocabulary */ }
impl TaggingQuestion {
    pub fn new(
        video: &Video,
        source_name: &str,
        metadata: Option<&VideoMetadata>,
        summary: Option<&SummaryText>,
        source_moods: SourceMoods,
        vocabulary: TopicVocabulary,
    ) -> Self;
    /// System prompt `prompts/tagging/v1.md`, temperature 0, no thinking, JSON schema format.
    pub fn chat(&self, call: &TaggingCall) -> LlmChat;
    pub fn answer(&self, content: &str) -> Option<TaggingAnswer>;
}

// src/domain/video_tags/tag_backfill.rs
pub struct TagBackfill { pub eligible: usize, pub queued: usize, pub already_tagged: usize, pub skipped: usize }

// src/domain/preferences/tagging_model.rs
pub struct TaggingModel(String);
impl TaggingModel {
    pub fn new(value: impl Into<String>) -> Result<Self, ValidationError>; // "Tagging model must be named (got \"..\")"
    pub fn anthropic_default() -> Self; // claude-haiku-5-5
}
impl Default for TaggingModel { fn default() -> Self; } // qwen3:4b

// src/domain/preferences/tagging_settings.rs
pub struct TaggingSettings { pub enabled: bool, pub model: TaggingModel, pub context_length: ContextLength } // true, qwen3:4b, 8192

// src/domain/preferences/anthropic_settings.rs (changed)
pub struct AnthropicSettings { /* …, */ pub tagging_model: TaggingModel, pub tagging_effort: Effort }

// src/domain/preferences/preferences.rs (changed)
pub struct Preferences { /* …, */ pub home_show_moods: bool, pub tagging: TaggingSettings }
impl Preferences {
    pub fn tagging_available(&self) -> bool; // ai_enabled && tagging.enabled
    pub fn shows_home_moods(&self) -> bool;  // tagging_available && home_show_moods
    pub fn changes_tagging(&self, other: &Self) -> bool; // provider, URL, model, context, Anthropic model/effort
}
// src/domain/preferences/preferences_change.rs (changed): tagging_enabled, tagging_model,
// tagging_context_length, anthropic_tagging_model, anthropic_tagging_effort, home_show_moods

// src/domain/video/video.rs (changed)
pub struct Video { /* …, */ pub tagging: StepState }
impl Video {
    /// Downloaded, not skipped, and unwatched or published (else synced) within 90 days.
    pub fn needs_tagging(&self, published_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool;
    pub fn mark_tagged(self, now: DateTime<Utc>) -> Self;
    pub fn record_tagging_failure(self, now: DateTime<Utc>) -> Self;
    // retry() also retries tagging
}

// src/domain/video/video_owner.rs (changed)
pub struct VideoOwner { /* …, */ pub shown_on_home: bool } // channel, or playlist not excluded

// src/domain/video/video_sync_step.rs (changed)
pub enum VideoSyncStep { /* …, */ Tag } // Task::TagVideo
// src/domain/video/video_sync_plan.rs (changed)
impl VideoSyncPlan {
    pub fn for_video(video: &Video, summaries_wanted: bool, categorization_wanted: bool, tagging_wanted: bool, now: DateTime<Utc>) -> Self;
}

// src/domain/task/task.rs (changed)
pub enum Task { /* …, */ TagVideo { video_id: String }, BackfillTags }
// lane: TagVideo → TaskLane::Tagging; BackfillTags → TaskLane::Light; TagVideo keyed by its video
// src/domain/task/task_lane.rs (changed)
pub enum TaskLane { /* …, */ Tagging } // concurrency 1

// src/domain/video/home_limits.rs (changed)
pub struct HomeLimits { /* …, */ pub moods: usize } // 6; 0 unless preferences.shows_home_moods()
// src/domain/video/mood_video_view.rs
pub struct MoodVideoView { pub video: HomeVideoView, pub reason: MoodReason }
// src/domain/video/home_videos.rs (changed)
pub struct HomeVideos { /* …, */ pub listen: Vec<MoodVideoView>, pub focus: Vec<MoodVideoView> }

// src/domain/home_visit/home_row.rs (changed)
pub enum HomeRow { /* …, */ Listen, Focus }

// src/domain/recommendation/topic_affinity.rs
/// Weighted watched share of evaluated videos (90 days, 48 h grace, 20 newest, half-life 30 days).
pub struct TopicAffinity { pub share_per_mille: u32, pub evaluated: usize }
impl TopicAffinity {
    pub fn of(evidence: &[AffinityEvidence], now: DateTime<Utc>) -> Self;
    pub fn counts(&self) -> bool; // evaluated >= 5
    pub fn share(&self) -> f64;
}

// src/domain/recommendation/video_affinity.rs
pub struct VideoAffinity { pub score_per_mille: u32, pub topic_lift_per_mille: i32 }
impl VideoAffinity {
    pub fn of(source: SourceAffinity, tagged_share: TopicAffinity, topics: &[TopicAffinity]) -> Self;
    pub fn of_source(source: SourceAffinity) -> Self;
    pub fn score(&self) -> f64;
    pub fn is_topic_driven(&self) -> bool; // lift >= 200
}

// src/domain/recommendation/home_signals.rs (changed)
pub struct HomeSignals {
    /* …, */
    pub tags: HashMap<VideoId, VideoTags>,                 // empty unless tagging available
    pub topic_affinities: HashMap<(ShowKey, Topic), TopicAffinity>,
    pub tagged_shares: HashMap<ShowKey, TopicAffinity>,
    pub source_moods: HashMap<ShowKey, SourceMoods>,
}
impl HomeSignals {
    pub fn video_affinity_of(&self, video: &SourcedVideo) -> VideoAffinity;
    pub fn own_mood_of(&self, video: &Video) -> Option<Mood>;
    pub fn mood_of(&self, video: &SourcedVideo) -> Option<Mood>; // own, else source's dominant
}
// src/domain/recommendation/home_ranking.rs (changed): score_of uses video_affinity_of(video).score()

// src/domain/recommendation/mood_reason.rs
pub enum MoodReason { TopicAffinity, HighAffinity { watched_share_percent: u32 }, Mood }
// src/domain/recommendation/mood_pick.rs
pub struct MoodPick { pub video: SourcedVideo, pub reason: MoodReason }
// src/domain/recommendation/mood_picks.rs
pub struct MoodPicks { pub listen: Vec<MoodPick>, pub focus: Vec<MoodPick> }
impl MoodPicks { pub fn is_empty(&self) -> bool; }
// src/domain/recommendation/mood_rows.rs
pub const MIN_OWN_MOODS: usize = 3;
/// `candidates` by mood, ranked, up to `limit` each; a row with < 3 own moods is empty.
pub fn mood_rows(candidates: &[SourcedVideo], signals: &HomeSignals, now: DateTime<Utc>, limit: usize) -> MoodPicks;

// src/domain/services/video_tagger.rs
pub struct VideoTagger {
    video_repository: Arc<dyn VideoRepository>,
    video_owner_finder: Arc<VideoOwnerFinder>,
    preferences_repository: Arc<dyn PreferencesRepository>,
    video_metadata_repository: Arc<dyn VideoMetadataRepository>,
    video_summary_repository: Arc<dyn VideoSummaryRepository>,
    video_tags_repository: Arc<dyn VideoTagsRepository>,
    llm_server_repository: Arc<dyn LlmServerRepository>,
    clock: Arc<dyn Clock>,
    video_updater: VideoUpdater,
}
pub trait VideoTaggerApi: Send + Sync {
    /// See `video-tagging`. Unusable answer, refusal, limit stop, server fault or failed
    /// check: a failed attempt. Unavailable provider: re-queued in 6 h, video untouched.
    fn tag(&self, video: &Video) -> anyhow::Result<VideoStepOutcome>;
}

// src/domain/services/tag_backfiller.rs
pub struct TagBackfiller {
    preferences_repository: Arc<dyn PreferencesRepository>,
    channel_repository: Arc<dyn ChannelRepository>,
    channel_video_repository: Arc<dyn ChannelVideoRepository>,
    playlist_repository: Arc<dyn PlaylistRepository>,
    playlist_video_repository: Arc<dyn PlaylistVideoRepository>,
    video_repository: Arc<dyn VideoRepository>,
    video_metadata_repository: Arc<dyn VideoMetadataRepository>,
    task_repository: Arc<dyn TaskRepository>,
    clock: Arc<dyn Clock>,
}
pub trait TagBackfillerApi: Send + Sync {
    /// Schedules `backfill_tags` at `run_at` while tagging is available.
    fn request_backfill(&self, run_at: DateTime<Utc>) -> anyhow::Result<()>;
    /// Queues `tag_video` for every eligible Pending video of the home sources; logs the counts.
    fn backfill(&self) -> anyhow::Result<TagBackfill>;
}
// Changed services: VideoReconciler (tagging_wanted; + metadata lookup), HomeSignalsReader
// (+ video_tags_repository, preferences_repository), VideoSearcher::list_home (mood rows),
// PreferencesUpdater (+ tag_backfiller; reset failed taggings; request backfill),
// VideoOwnerFinder (shown_on_home), TaskViewSearcher (tag_video names), ChannelDeleter,
// PlaylistDeleter, ChannelVideoReconciler, PlaylistVideoReconciler (delete tags with summaries).

// src/infrastructure/repositories/sqlite_video_tags_repository.rs
pub trait VideoTagsRepository: Send + Sync {
    /// Replaces the video's tags and topics.
    fn save(&self, tags: &VideoTags) -> anyhow::Result<()>;
    fn find_many(&self, video_ids: &[VideoId]) -> anyhow::Result<Vec<VideoTags>>;
    fn list(&self) -> anyhow::Result<Vec<VideoTags>>;
    fn list_for_source(&self, source: &CategoryMember) -> anyhow::Result<Vec<VideoTags>>;
    fn delete(&self, video_id: &VideoId) -> anyhow::Result<()>;
}
// src/infrastructure/repositories/sqlite_video_repository.rs (changed)
// VideoRepository::reset_failed_taggings(&self, now: DateTime<Utc>) -> anyhow::Result<()>;
```

```ts
// web/src/api/types.ts (changed)
export type Mood = 'listen' | 'focus'
export type MoodReason =
  | { kind: 'topic_affinity' }
  | { kind: 'high_affinity'; watched_share: number }
  | { kind: 'mood' }
export interface MoodVideo extends HomeVideo { reason: MoodReason }
// HomeVideos: + listen: MoodVideo[]; focus: MoodVideo[]
// HomeRow: + 'listen' | 'focus'
// Preferences: + tagging_enabled, tagging_model, tagging_context_length,
//   anthropic_tagging_model, anthropic_tagging_effort, home_show_moods

// web/src/lib/moodReason.ts
export function moodReasonText(reason: MoodReason, mood: Mood, sourceName: string): string
```

## Call Stack

Tagging on sync:
```
SyncVideoTask.handle(Task::SyncVideo{video_id})
  VideoReconciler.reconcile(video_id)
    video_owner_finder.find(&video) → owner (shown_on_home)
    video_metadata_repository.find(&video.id) → published_at
    tagging_wanted = preferences.tagging_available() && owner.shown_on_home && video.needs_tagging(published_at, now)
    VideoSyncPlan::for_video(&video, summaries_wanted, categorization_wanted, tagging_wanted, now)  // + Tag when video.tagging.is_due(now)
    task_repository.schedule(&Task::TagVideo{video_id}, now)
```

Tagging a video:
```
TagVideoTask.handle(Task::TagVideo{video_id})
  video_repository.find(&id)
  VideoTagger.tag(&video)
    prepare: preferences.tagging_available(), owner.shown_on_home, video.needs_tagging(..), tagging Pending/Retrying,
             preferences.connection(), llm_server_repository.find(&connection).model(name)  // Unavailable → RetryAt(now+6h)
    TaggingCall::ollama(&preferences.tagging) | TaggingCall::anthropic(&preferences.anthropic)
    video_tags_repository.list_for_source(&owner.source) → SourceMoods::of
    video_tags_repository.list() → TopicVocabulary::most_used(&tags, OFFERED_TOPICS)
    video_metadata_repository.find, video_summary_repository.find
    TaggingQuestion::new(&video, &owner.source_name, metadata, summary, moods, vocabulary)
    llm_server_repository.chat(&connection, &question.chat(&call)) → LlmReply
    refusal | stopped_at_limit | question.answer(&reply.content) == None → record_failure
    video_tags_repository.save(&VideoTags::answered(id, answer, &call.model, now))
    video_updater.update(&id, |v| Some(v.mark_tagged(now)))
    record_failure: video_updater.update(&id, |v| Some(v.record_tagging_failure(now))) → VideoStepOutcome::retry_at_or_settled
```

Backfill:
```
PreferencesUpdater.update(change)
  repository.save(&updated)
  stored.changes_tagging(&updated) → video_repository.reset_failed_taggings(now)
  !stored.tagging_available() && updated.tagging_available() → tag_backfiller.request_backfill(now)
serve::prepare_task_queue → tag_backfiller.request_backfill(now)
BackfillTagsTask.handle(Task::BackfillTags)
  TagBackfiller.backfill()
    home sources' downloaded videos → needs_tagging(published_at, now) → Pending → task_repository.schedule(TagVideo)
    info!(eligible, queued, already_tagged, skipped, "tag backfill")
```

Home:
```
GET /api/videos/home → list_home_videos → VideoSearcher.list_home(HOME_LIMITS)
  limits.following(&preferences)                     // moods = 0 unless shows_home_moods()
  downloaded_across_sources()
  HomeSignalsReader.read(&videos)                     // + tags (find_many), topic_affinities, tagged_shares, source_moods when tagging available
  new_for_you(..), continue_watching_in(..)          // ranked() now uses video_affinity_of
  mood_rows(&not_held_back(not_continue_watching), &signals, now, limits.moods) → MoodPicks
  picks non-empty → category sections and quick watches skipped
  category_sections_in / quick_watches_in on videos not in picks; latest_in on the rest
  HomeVideos { listen, focus, .. } → HomeResponse { listen: Vec<MoodVideoResponse>, focus, .. }
```

## Test Plan

### 1. Through the entry point

Tagging call inputs (`application/tasks/tag_video_task/tests.rs`)
- `it_should_send_the_videos_details_and_summary` — chat user message holds title, channel, minutes, chapters, description (1,500 chars), genre, 15 tags, summary.
- `it_should_tag_a_video_without_a_summary` — no summary line; tags stored.
- `it_should_send_the_sources_moods_and_the_topics_in_use` — mood counts of the channel; topics most used first; reuse instruction.
- `it_should_send_only_the_150_most_used_topics` — 400 in use → 150 listed.
- `it_should_send_the_saved_ollama_tagging_settings` — model, context 8192, temperature 0, no thinking, JSON schema.
- `it_should_send_the_saved_anthropic_tagging_settings` — model, effort.

Tagging answer
- `it_should_tag_a_video_with_its_mood_and_topics` — stored `VideoTags` (normalized topics, model, `Ai`, time); tagging Done.
- `it_should_tag_no_mood_if_the_model_is_unsure` — mood `None`, Done.
- `it_should_keep_the_first_3_distinct_topics`
- `it_should_reuse_a_topic_in_use` — `Chess tournaments` → `chess-tournament`.
- `it_should_use_the_answer_after_the_reasoning`
- `it_should_fail_the_attempt_if_the_answer_is_unusable` — unknown mood and not-JSON cases; Retrying, 1 attempt, nothing stored.

Tagging gating and failures
- `it_should_skip_if_tagging_is_off` — no chat; Pending.
- `it_should_skip_if_ai_is_off`
- `it_should_wait_if_ollama_is_unreachable` — RetryAt +6 h; Pending, 0 attempts.
- `it_should_count_a_server_fault_as_a_failed_attempt` — Retrying, due +10 min.
- `it_should_fail_the_tagging_after_the_eleventh_failed_attempt`
- `it_should_ignore_a_missing_video`

Sync schedules tagging (`application/tasks/sync_video_task/tests.rs`)
- `it_should_schedule_the_tagging_of_a_downloaded_video`
- `it_should_schedule_the_tagging_of_an_old_unwatched_video`
- `it_should_schedule_the_tagging_of_a_recently_published_watched_video`

Sync skips tagging
- `it_should_not_schedule_tagging_before_the_download`
- `it_should_not_schedule_tagging_for_a_playlist_excluded_from_home`
- `it_should_not_schedule_tagging_of_a_watched_video_published_over_90_days_ago`
- `it_should_not_schedule_tagging_while_tagging_is_unavailable`
- `it_should_not_schedule_a_done_tagging`

Tag backfill (`application/tasks/backfill_tags_task/tests.rs`)
- `it_should_queue_the_tagging_of_every_eligible_untagged_video` — 50 queued; returns counts 50/50/0/25.
- `it_should_queue_nothing_if_every_eligible_video_is_tagged`
- `it_should_not_queue_a_tagging_twice`
- `it_should_skip_if_tagging_is_unavailable`

Tagging preferences (`application/http/preferences/tests.rs`)
- `it_should_read_the_tagging_defaults`
- `it_should_save_the_tagging_settings` — summary and categorization unchanged.
- `it_should_fail_to_save_if_the_tagging_model_is_blank`
- `it_should_fail_to_save_if_the_tagging_context_length_is_out_of_range`
- `it_should_fail_to_save_if_the_tagging_effort_is_unknown`
- `it_should_turn_mood_rows_off`

Preference changes retry and backfill
- `it_should_retry_failed_taggings_if_a_tagging_setting_changes`
- `it_should_keep_failed_taggings_if_tagging_is_only_turned_on`
- `it_should_request_a_tag_backfill_if_tagging_becomes_available` — `backfill_tags` scheduled.
- `it_should_not_request_a_tag_backfill_if_tagging_was_available`

Retry a video (`application/http/videos/tests.rs`)
- `it_should_retry_a_failed_tagging`

Topic-adjusted ranking (`application/http/videos/tests.rs`)
- `it_should_rank_a_followed_topic_above_the_rest_of_its_channel_on_home` — GothamChess: recap before openings video in `focus`.
- `it_should_rank_by_source_affinity_if_ai_is_off_on_home` — same data, AI off: tie by sync.

Mood rows (`application/http/videos/tests.rs`)
- `it_should_list_tagged_videos_under_their_mood_rows_on_home`
- `it_should_leave_light_and_watched_videos_out_of_mood_rows_on_home`
- `it_should_not_repeat_a_continue_watching_video_in_a_mood_row_on_home`
- `it_should_cap_a_mood_row_at_6_on_home`
- `it_should_give_an_untagged_video_its_channels_dominant_mood_on_home`
- `it_should_leave_a_mood_row_empty_with_fewer_than_3_own_moods_on_home`

Mood rows replace sections
- `it_should_drop_categories_and_quick_watches_while_a_mood_row_shows_on_home`
- `it_should_keep_categories_and_quick_watches_while_no_mood_row_shows_on_home`
- `it_should_list_no_mood_rows_if_ai_is_off_on_home` — whole response equal to the untagged one.
- `it_should_list_no_mood_rows_if_moods_are_turned_off_on_home`
- `it_should_keep_latest_videos_newest_first_while_mood_rows_show_on_home`

Mood card reasons
- `it_should_explain_a_mood_card_by_its_topic_on_home`
- `it_should_explain_a_mood_card_by_its_sources_watched_share_on_home`
- `it_should_explain_a_mood_card_by_its_mood_on_home`

Mood row signals (`application/http/home/tests.rs`)
- `it_should_record_an_impression_in_a_mood_row`
- `it_should_fail_to_record_an_impression_if_row_unknown` (existing test, new message)

Home mood rows in the web (`web/src/components/Home.test.tsx`)
- `shows the mood rows right after "New for you"`
- `shows "Focus" first when "New for you" is empty`
- `hides an empty mood row`
- `explains a mood card with its reason`
- `records a mood card impression with its row`

Mood rows switch (`web/src/components/PreferencesView.test.tsx`)
- `turns mood rows off`
- `explains the mood rows switch`

Tagging settings (`web/src/components/AiSettingsView.test.tsx`)
- `shows the tagging defaults for Ollama`
- `shows the Anthropic tagging settings`
- `saves the Anthropic tagging model`
- `saves the tagging context length`
- `turns tagging off`
- `disables the tagging card while AI is off`

Tasks view describes tagging (`web/src/components/TasksView.test.tsx`)
- `describes a tagging and a tag backfill in the AI family` — a pending `tag_video` reads "Tag <video> in <source>", a running `backfill_tags` "Queuing the tagging of untagged videos", both under the AI chip.

### 2. Real adapters

`infrastructure/repositories/sqlite_video_tags_repository.rs`
- `it_should_save_and_find_tags_with_their_topics_in_order`
- `it_should_replace_a_videos_tags`
- `it_should_store_tags_without_a_mood`
- `it_should_list_the_tags_of_a_channels_videos`
- `it_should_list_the_tags_of_a_playlists_videos`
- `it_should_delete_a_videos_tags`

`infrastructure/repositories/sqlite_video_repository.rs`
- `it_should_read_a_video_stored_before_tagging_as_pending`
- `it_should_round_trip_the_tagging_step`
- `it_should_reset_failed_taggings`

`infrastructure/repositories/sqlite_preferences_repository.rs`
- `it_should_read_tagging_defaults_from_preferences_saved_before_tagging`

### 3. Below the entry point

- `domain/video_tags/topic.rs`: `it_should_lowercase_and_hyphenate_a_topic`, `it_should_trim_hyphens`, `it_should_keep_letters_of_any_script`, `it_should_fail_if_a_topic_has_no_letter_or_digit`, `it_should_fail_if_a_topic_is_over_40_characters`, `it_should_share_a_reuse_key_with_its_plural_and_joined_forms` — supports "Tagging answer".
- `domain/video_tags/topic_vocabulary.rs`: `it_should_list_the_most_used_topics_first`, `it_should_order_equal_uses_by_name`, `it_should_reuse_a_topic_in_use`, `it_should_keep_a_new_topic` — supports "Tagging call inputs" and "Tagging answer".
- `domain/video_tags/source_moods.rs`: `it_should_find_the_mood_of_70_percent`, `it_should_find_no_mood_if_mixed`, `it_should_find_no_mood_with_fewer_than_5` — supports "Mood rows".
- `domain/video_tags/mood.rs`: `it_should_round_trip_every_mood`, `it_should_fail_to_parse_an_unknown_mood`.
- `domain/recommendation/topic_affinity.rs`: `it_should_share_the_watched_videos_of_a_pair`, `it_should_not_count_a_pair_with_fewer_than_5_videos`, `it_should_count_newer_videos_more`, `it_should_leave_fresh_unwatched_videos_out` — supports "Topic-adjusted ranking".
- `domain/recommendation/video_affinity.rs`: `it_should_keep_the_source_affinity_for_a_generic_topic`, `it_should_raise_affinity_by_a_topic_watched_more`, `it_should_lower_affinity_by_the_most_telling_topic`, `it_should_keep_the_source_affinity_without_a_counting_topic`, `it_should_clamp_affinity_to_0_and_1` — supports "Topic-adjusted ranking".
- `domain/home_visit/home_row.rs`: `it_should_accept_every_row_without_a_category` (existing, + `listen`, `focus`), `it_should_fail_if_the_row_is_unknown` (new message).
- `domain/task/task.rs`: existing lane and key tests extended with `TagVideo` (Tagging, keyed) and `BackfillTags` (Light).
- `web/src/lib/moodReason.test.ts`: `reads a topic reason`, `reads a high affinity reason`, `reads a listening mood reason`, `reads a focusing mood reason` — supports "Home mood rows in the web".
- `web/src/lib/tasks.test.ts`: `describes a pending tagging`, `describes a running tag backfill` — supports "Tasks view describes tagging".

### 4. End to end

- `e2e-tests/tests/homeMoods.spec.js`: `home moods: lists a tagged channel under "Just listen" instead of "Quick watches"`.
- `e2e-tests/tests/aiSettings.spec.js`: new step saving the Tagging effort on Anthropic.
- `e2e-tests/tests/preferences.spec.js`: new step turning "Just listen and Focus" off.
