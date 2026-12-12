use super::*;
use crate::domain::channel::{Channel, ChannelHandle, VideoLimit};
use crate::domain::channel_video::ChannelVideo;
use crate::domain::llm_server::{Effort, LlmChat, LlmModel, LlmReply, LlmServer, OllamaUrl};
use crate::domain::playlist::PlaylistPath;
use crate::domain::preferences::{
    AiProvider, AnthropicSettings, ContextLength, Preferences, SummaryModel, TaggingModel,
    TaggingSettings,
};
use crate::domain::services::VideoOwnerFinder;
use crate::domain::shared::{Quality, ReconcileInterval};
use crate::domain::task::TaskOutcome;
use crate::domain::video::{
    RetryAttempts, StepState, StepStatus, Video, VideoChapter, VideoId, YoutubeVideoId,
};
use crate::domain::video_metadata::VideoMetadata;
use crate::domain::video_summary::{SummaryText, VideoSummary};
use crate::domain::video_tags::{Mood, OFFERED_TOPICS, TagAuthor, Topic, VideoTags};
use crate::infrastructure::repositories::llm_server_repository::FakeLlmServerRepository;
use crate::infrastructure::repositories::sqlite_channel_repository::{
    ChannelRepository, SqliteChannelRepository,
};
use crate::infrastructure::repositories::sqlite_channel_video_repository::{
    ChannelVideoRepository, SqliteChannelVideoRepository,
};
use crate::infrastructure::repositories::sqlite_playlist_repository::SqlitePlaylistRepository;
use crate::infrastructure::repositories::sqlite_playlist_video_repository::SqlitePlaylistVideoRepository;
use crate::infrastructure::repositories::sqlite_preferences_repository::{
    PreferencesRepository, SqlitePreferencesRepository,
};
use crate::infrastructure::repositories::sqlite_video_metadata_repository::{
    SqliteVideoMetadataRepository, VideoMetadataRepository,
};
use crate::infrastructure::repositories::sqlite_video_repository::{
    SqliteVideoRepository, VideoRepository,
};
use crate::infrastructure::repositories::sqlite_video_summary_repository::{
    SqliteVideoSummaryRepository, VideoSummaryRepository,
};
use crate::infrastructure::repositories::sqlite_video_tags_repository::{
    SqliteVideoTagsRepository, VideoTagsRepository,
};
use crate::infrastructure::shared::sqlite_connection::TestDatabase;
use crate::infrastructure::shared::system_clock::FixedClock;
use chrono::{DateTime, Duration, Utc};

const CHESS: &str = r#"{"mood": "listen", "topics": ["Chess", "world championship"]}"#;

#[test]
fn it_should_send_the_videos_details_and_summary() {
    let db = TestDatabase::new();
    let video = Video {
        chapters: crate::domain::video::Chapters {
            found: Some(vec![VideoChapter {
                start_seconds: 0,
                end_seconds: 60,
                title: "Intro".to_string(),
            }]),
            ..video().chapters
        },
        ..video()
    };
    seed(&db, &video);
    seed_metadata(&db, &video);
    SqliteVideoSummaryRepository::new(db.database())
        .save(&VideoSummary::create(
            video.id.clone(),
            SummaryText::new("Magnus wins."),
            &SummaryModel::default(),
            now(),
        ))
        .unwrap();
    let llm = llm(vec![reply(CHESS)]);

    run(&task(&db, llm.clone()), &video).unwrap();

    let user = sent(&llm).user;
    let expected = [
        "Title: Carlsen wins".to_string(),
        "Channel: GothamChess".to_string(),
        "Duration: 30 minutes".to_string(),
        "Chapters: Intro".to_string(),
        format!("Description: {}\n", "d".repeat(1_500)),
        "Genre: Sports".to_string(),
        format!(
            "YouTube tags: {}\n",
            (0..15)
                .map(|i| format!("tag{i}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        "Summary: Magnus wins.".to_string(),
    ];
    assert!(expected.iter().all(|part| user.contains(part)), "{user}");
}

#[test]
fn it_should_tag_a_video_without_a_summary() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    let llm = llm(vec![reply(CHESS)]);

    run(&task(&db, llm.clone()), &video).unwrap();

    assert!(!sent(&llm).user.contains("Summary:"));
    assert_eq!(
        tags(&db),
        vec![VideoTags {
            video_id: video.id.clone(),
            mood: Some(Mood::Listen),
            topics: topics(&["chess", "world-championship"]),
            decided_by: TagAuthor::Ai,
            model: "qwen3:4b".to_string(),
            tagged_at: now(),
        }]
    );
}

#[test]
fn it_should_send_the_sources_moods_and_the_topics_in_use() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    [
        ("a", Some(Mood::Listen), vec!["chess"]),
        ("b", Some(Mood::Listen), vec!["chess"]),
        ("c", Some(Mood::Focus), vec!["cooking"]),
    ]
    .into_iter()
    .for_each(|(id, mood, topics)| seed_tagged(&db, id, mood, &topics));
    let llm = llm(vec![reply(CHESS)]);

    run(&task(&db, llm.clone()), &video).unwrap();

    let user = sent(&llm).user;
    assert!(user.contains("listen 2, focus 1, light 0"), "{user}");
    assert!(
        user.contains("Topics already in use (reuse one when it fits): chess, cooking"),
        "{user}"
    );
}

#[test]
fn it_should_send_only_the_150_most_used_topics() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    (0..400).for_each(|i| seed_tagged(&db, &format!("v{i}"), None, &[&format!("t{i:03}")]));
    let llm = llm(vec![reply(CHESS)]);

    run(&task(&db, llm.clone()), &video).unwrap();

    let user = sent(&llm).user;
    let listed = user.split("when it fits): ").nth(1).unwrap();
    assert_eq!(
        listed.split(", ").map(str::to_string).collect::<Vec<_>>(),
        (0..150).map(|i| format!("t{i:03}")).collect::<Vec<_>>()
    );
}

#[test]
fn it_should_send_the_saved_ollama_tagging_settings() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    save(
        &db,
        Preferences {
            tagging: TaggingSettings {
                model: TaggingModel::new("gemma3:4b").unwrap(),
                context_length: ContextLength::new(4096).unwrap(),
                enabled: true,
            },
            ..ai_on()
        },
    );
    let llm = llm(vec![reply(CHESS)]);

    run(&task(&db, llm.clone()), &video).unwrap();

    let chat = sent(&llm);
    assert_eq!(
        (
            chat.model.as_str(),
            chat.context_length,
            chat.temperature,
            chat.thinking,
            chat.format.is_some()
        ),
        ("gemma3:4b", 4096, 0.0, false, true)
    );
}

#[test]
fn it_should_send_the_saved_anthropic_tagging_settings() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    save(
        &db,
        Preferences {
            ai_provider: AiProvider::Anthropic,
            anthropic: AnthropicSettings {
                tagging_model: TaggingModel::new("claude-sonnet-5-5").unwrap(),
                tagging_effort: Effort::Medium,
                ..AnthropicSettings::default()
            },
            ..ai_on()
        },
    );
    let llm = llm(vec![reply(CHESS)]);

    run(&task(&db, llm.clone()), &video).unwrap();

    let chat = sent(&llm);
    assert_eq!(
        (chat.model.as_str(), chat.effort),
        ("claude-sonnet-5-5", Effort::Medium)
    );
}

#[test]
fn it_should_send_an_answer_schema_without_array_bounds() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    let llm = llm(vec![reply(CHESS)]);

    run(&task(&db, llm.clone()), &video).unwrap();

    assert_eq!(
        sent(&llm).format,
        Some(serde_json::json!({
            "type": "object",
            "properties": {
                "mood": {"type": "string", "enum": ["listen", "focus", "light", "unsure"]},
                "topics": {"type": "array", "items": {"type": "string"}},
            },
            "required": ["mood", "topics"],
        }))
    );
}

#[test]
fn it_should_tag_a_video_with_its_mood_and_topics() {
    let db = TestDatabase::new();
    let video = Video {
        updated_at: now() - Duration::days(1),
        ..video()
    };
    seed(&db, &video);

    let result = run(&task(&db, llm(vec![reply(CHESS)])), &video);

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        tags(&db),
        vec![VideoTags {
            video_id: video.id.clone(),
            mood: Some(Mood::Listen),
            topics: topics(&["chess", "world-championship"]),
            decided_by: TagAuthor::Ai,
            model: "qwen3:4b".to_string(),
            tagged_at: now(),
        }]
    );
    assert_eq!(
        SqliteVideoRepository::new(db.database())
            .find(&video.id)
            .unwrap(),
        Some(Video {
            version: 1,
            tagging: StepState {
                status: StepStatus::Done,
                attempts: RetryAttempts::default(),
            },
            updated_at: now(),
            ..video
        })
    );
}

#[test]
fn it_should_tag_no_mood_if_the_model_is_unsure() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);

    run(
        &task(
            &db,
            llm(vec![reply(r#"{"mood": "unsure", "topics": ["chess"]}"#)]),
        ),
        &video,
    )
    .unwrap();

    assert_eq!(tags(&db)[0].mood, None);
    assert_eq!(tagging(&db, &video).status, StepStatus::Done);
}

#[test]
fn it_should_keep_the_first_3_distinct_topics() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    let answer = r#"{"mood": "focus", "topics": ["a", "A", "b", "c", "d"]}"#;

    run(&task(&db, llm(vec![reply(answer)])), &video).unwrap();

    assert_eq!(tags(&db)[0].topics, topics(&["a", "b", "c"]));
}

#[test]
fn it_should_reuse_a_topic_in_use() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    seed_tagged(&db, "other", None, &["chess-tournament"]);
    let answer = r#"{"mood": "focus", "topics": ["Chess tournaments"]}"#;

    run(&task(&db, llm(vec![reply(answer)])), &video).unwrap();

    assert_eq!(
        SqliteVideoTagsRepository::new(db.database())
            .find_many(std::slice::from_ref(&video.id))
            .unwrap()[0]
            .topics,
        topics(&["chess-tournament"])
    );
}

#[test]
fn it_should_reuse_a_topic_in_use_beyond_the_offered_ones() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    let popular: Vec<String> = (0..OFFERED_TOPICS)
        .map(|i| format!("popular-{i}"))
        .collect();
    popular.chunks(3).enumerate().for_each(|(i, names)| {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        seed_tagged(&db, &format!("first{i}"), None, &names);
        seed_tagged(&db, &format!("second{i}"), None, &names);
    });
    seed_tagged(&db, "other", None, &["chess-tournament"]);
    let answer = r#"{"mood": "focus", "topics": ["Chess tournaments"]}"#;

    run(&task(&db, llm(vec![reply(answer)])), &video).unwrap();

    assert_eq!(
        SqliteVideoTagsRepository::new(db.database())
            .find_many(std::slice::from_ref(&video.id))
            .unwrap()[0]
            .topics,
        topics(&["chess-tournament"])
    );
}

#[test]
fn it_should_use_the_answer_after_the_reasoning() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    let answer = format!(r#"Maybe {{"mood": "light"}}</think>{CHESS}"#);

    run(&task(&db, llm(vec![reply(&answer)])), &video).unwrap();

    assert_eq!(tags(&db)[0].mood, Some(Mood::Listen));
}

#[test]
fn it_should_fail_the_attempt_if_the_answer_is_unusable() {
    [
        r#"{"mood": "sleepy", "topics": ["chess"]}"#,
        "It is a chess video.",
    ]
    .into_iter()
    .for_each(|answer| {
        let db = TestDatabase::new();
        let video = video();
        seed(&db, &video);

        run(&task(&db, llm(vec![reply(answer)])), &video).unwrap();

        let tagging = tagging(&db, &video);
        assert_eq!(
            (tagging.status, tagging.attempts.failed),
            (StepStatus::Retrying, 1)
        );
        assert_eq!(tags(&db), vec![]);
    });
}

#[test]
fn it_should_skip_if_tagging_is_off() {
    assert_skipped(Preferences {
        tagging: TaggingSettings {
            enabled: false,
            ..TaggingSettings::default()
        },
        ..ai_on()
    });
}

#[test]
fn it_should_skip_if_ai_is_off() {
    assert_skipped(Preferences {
        ai_enabled: false,
        ..ai_on()
    });
}

#[test]
fn it_should_skip_if_the_video_is_already_tagged() {
    let db = TestDatabase::new();
    let video = video().mark_tagged(now());
    seed(&db, &video);
    let llm = llm(vec![]);

    let result = run(&task(&db, llm.clone()), &video);

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(llm.chats(), vec![]);
    assert_eq!(tags(&db), vec![]);
}

#[test]
fn it_should_wait_if_ollama_is_unreachable() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);

    let result = run(
        &task(&db, Arc::new(FakeLlmServerRepository::unreachable())),
        &video,
    );

    assert!(
        matches!(result, Ok(TaskOutcome::RunAgainAt { run_at, .. }) if run_at == now() + Duration::hours(6)),
        "{result:?}"
    );
    assert_eq!(tagging(&db, &video), StepState::pending());
}

#[test]
fn it_should_count_a_server_fault_as_a_failed_attempt() {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    let llm = llm(vec![Err(anyhow::anyhow!("500"))]);

    let result = run(&task(&db, llm), &video);

    assert!(
        matches!(result, Ok(TaskOutcome::RunAgainAt { run_at, .. }) if run_at == now() + Duration::minutes(10)),
        "{result:?}"
    );
    assert_eq!(tagging(&db, &video).status, StepStatus::Retrying);
}

#[test]
fn it_should_fail_the_tagging_after_the_eleventh_failed_attempt() {
    let db = TestDatabase::new();
    let failed = (0..10).fold(video(), |video, _| {
        video.record_tagging_failure(now() - Duration::days(2))
    });
    seed(&db, &failed);

    let result = run(&task(&db, llm(vec![reply("nope")])), &failed);

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(tagging(&db, &failed).status, StepStatus::Failed);
}

#[test]
fn it_should_ignore_a_missing_video() {
    let db = TestDatabase::new();
    let llm = llm(vec![]);

    let result = run(&task(&db, llm.clone()), &video());

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(llm.chats(), vec![]);
}

fn assert_skipped(preferences: Preferences) {
    let db = TestDatabase::new();
    let video = video();
    seed(&db, &video);
    save(&db, preferences);
    let llm = llm(vec![]);

    let result = run(&task(&db, llm.clone()), &video);

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(llm.chats(), vec![]);
    assert_eq!(tagging(&db, &video), StepState::pending());
}

fn task(db: &TestDatabase, llm: Arc<FakeLlmServerRepository>) -> TagVideoTask {
    TagVideoTask::new(
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(VideoTagger::new(
            Arc::new(SqliteVideoRepository::new(db.database())),
            Arc::new(VideoOwnerFinder::new(
                Arc::new(SqliteChannelVideoRepository::new(db.database())),
                Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
                Arc::new(SqliteChannelRepository::new(db.database())),
                Arc::new(SqlitePlaylistRepository::new(db.database())),
                "/videos",
            )),
            Arc::new(SqlitePreferencesRepository::new(db.database())),
            Arc::new(SqliteVideoMetadataRepository::new(db.database())),
            Arc::new(SqliteVideoSummaryRepository::new(db.database())),
            Arc::new(SqliteVideoTagsRepository::new(db.database())),
            llm,
            Arc::new(FixedClock(now())),
        )),
    )
}

fn run(task: &TagVideoTask, video: &Video) -> Result<TaskOutcome, String> {
    task.handle(&Task::TagVideo {
        video_id: video.id.as_str().to_string(),
    })
    .map_err(|error| error.to_string())
}

fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

fn ai_on() -> Preferences {
    Preferences {
        ai_enabled: true,
        ollama_url: Some(OllamaUrl::new("http://mac.local:11434").unwrap()),
        ..Preferences::default()
    }
}

fn save(db: &TestDatabase, preferences: Preferences) {
    SqlitePreferencesRepository::new(db.database())
        .save(&preferences)
        .unwrap();
}

fn video() -> Video {
    Video {
        id: VideoId::new("v").unwrap(),
        ..Video::create(YoutubeVideoId::new("yt").unwrap(), "Carlsen wins", now())
    }
    .mark_downloaded(Quality::High, "Carlsen wins.mp4", None, Some(1800), now())
}

/// Saves `video` in the channel GothamChess, with AI on.
fn seed(db: &TestDatabase, video: &Video) {
    SqliteChannelRepository::new(db.database())
        .insert(&Channel::create(
            ChannelHandle::new("@gotham").unwrap(),
            "GothamChess",
            "UC1",
            Quality::High,
            VideoLimit::new(10).unwrap(),
            ReconcileInterval::default_interval(),
            PlaylistPath::new("creators/gotham").unwrap(),
            None,
            now(),
        ))
        .unwrap();
    SqliteVideoRepository::new(db.database())
        .insert(video)
        .unwrap();
    link(db, &video.id);
    save(db, ai_on());
}

fn link(db: &TestDatabase, video_id: &VideoId) {
    SqliteChannelVideoRepository::new(db.database())
        .save(&ChannelVideo::create(
            ChannelHandle::new("@gotham").unwrap(),
            video_id.clone(),
            0,
            now(),
        ))
        .unwrap();
}

fn seed_tagged(db: &TestDatabase, id: &str, mood: Option<Mood>, names: &[&str]) {
    let video_id = VideoId::new(id).unwrap();
    link(db, &video_id);
    SqliteVideoTagsRepository::new(db.database())
        .save(&VideoTags {
            video_id,
            mood,
            topics: topics(names),
            decided_by: TagAuthor::Ai,
            model: "qwen3:4b".to_string(),
            tagged_at: now(),
        })
        .unwrap();
}

fn seed_metadata(db: &TestDatabase, video: &Video) {
    let directory = tempfile::tempdir().unwrap();
    SqliteVideoMetadataRepository::new(db.database())
        .save(
            &video.id,
            &VideoMetadata::new(
                "Carlsen wins",
                "d".repeat(1_600),
                "GothamChess",
                "GothamChess",
                now(),
                Some("Sports".to_string()),
                (0..20).map(|i| format!("tag{i}")).collect(),
                "yt",
                None,
                "Carlsen wins",
                now(),
            ),
            &crate::domain::video::EpisodeNumber::from_columns(2027, 10101).unwrap(),
            &directory.path().join("video.nfo"),
        )
        .unwrap();
}

fn topics(names: &[&str]) -> Vec<Topic> {
    names
        .iter()
        .map(|name| Topic::new(*name).unwrap())
        .collect()
}

/// Every stored tags but the seeded ones.
fn tags(db: &TestDatabase) -> Vec<VideoTags> {
    SqliteVideoTagsRepository::new(db.database())
        .list()
        .unwrap()
}

fn tagging(db: &TestDatabase, video: &Video) -> StepState {
    let stored = SqliteVideoRepository::new(db.database())
        .find(&video.id)
        .unwrap()
        .unwrap()
        .tagging;
    StepState {
        status: stored.status,
        attempts: stored.attempts,
    }
}

fn llm(replies: Vec<anyhow::Result<LlmReply>>) -> Arc<FakeLlmServerRepository> {
    let model = |name: &str| LlmModel {
        name: name.to_string(),
        display_name: None,
        size_bytes: None,
        thinking: false,
        context_window: None,
    };
    let server = LlmServer {
        version: None,
        models: ["qwen3:4b", "gemma3:4b", "claude-sonnet-5-5"]
            .map(model)
            .to_vec(),
    };
    Arc::new(FakeLlmServerRepository::new(server).with_replies(replies))
}

fn reply(content: &str) -> anyhow::Result<LlmReply> {
    Ok(LlmReply {
        content: content.to_string(),
        thinking: String::new(),
        input_tokens: 100,
        output_tokens: 20,
        stopped_at_limit: false,
        refusal: None,
        exceeded_context: false,
    })
}

fn sent(llm: &FakeLlmServerRepository) -> LlmChat {
    llm.chats().pop().unwrap()
}
