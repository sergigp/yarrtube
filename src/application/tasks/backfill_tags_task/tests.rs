use super::*;
use crate::application::http::test_support::tag_backfiller;
use crate::domain::channel::{Channel, ChannelHandle, VideoLimit};
use crate::domain::channel_video::ChannelVideo;
use crate::domain::llm_server::OllamaUrl;
use crate::domain::playlist::PlaylistPath;
use crate::domain::preferences::Preferences;
use crate::domain::services::TagBackfillerApi;
use crate::domain::shared::{Quality, ReconcileInterval};
use crate::domain::video::{Video, WatchedVia, YoutubeVideoId};
use crate::domain::video_tags::TagBackfill;
use crate::infrastructure::repositories::sqlite_channel_repository::{
    ChannelRepository, SqliteChannelRepository,
};
use crate::infrastructure::repositories::sqlite_channel_video_repository::{
    ChannelVideoRepository, SqliteChannelVideoRepository,
};
use crate::infrastructure::repositories::sqlite_preferences_repository::{
    PreferencesRepository, SqlitePreferencesRepository,
};
use crate::infrastructure::repositories::sqlite_task_repository::{
    SqliteTaskRepository, TaskRepository,
};
use crate::infrastructure::repositories::sqlite_video_repository::{
    SqliteVideoRepository, VideoRepository,
};
use crate::infrastructure::shared::sqlite_connection::TestDatabase;
use crate::infrastructure::shared::system_clock::FixedClock;
use chrono::{DateTime, Duration, Utc};
use std::sync::Arc;

#[test]
fn it_should_queue_the_tagging_of_every_eligible_untagged_video() {
    let db = TestDatabase::new();
    seed_channel(&db);
    save_ai(&db, true);
    (0..40).for_each(|i| seed_video(&db, &format!("new{i}"), None));
    (0..10).for_each(|i| seed_video(&db, &format!("recent{i}"), Some(10)));
    (0..25).for_each(|i| seed_video(&db, &format!("old{i}"), Some(120)));
    (0..5).for_each(|i| insert(&db, video(&format!("done{i}"), None).mark_tagged(now())));

    let counts = tag_backfiller(db.database(), now()).backfill().unwrap();

    assert_eq!(
        counts,
        TagBackfill {
            eligible: 55,
            queued: 50,
            already_tagged: 5,
            skipped: 25,
        }
    );
    assert_eq!(queued(&db), 50);
}

#[test]
fn it_should_queue_nothing_if_every_eligible_video_is_tagged() {
    let db = TestDatabase::new();
    seed_channel(&db);
    save_ai(&db, true);
    insert(&db, video("done", None).mark_tagged(now()));

    let result = run(&db);

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(queued(&db), 0);
}

#[test]
fn it_should_not_queue_a_tagging_twice() {
    let db = TestDatabase::new();
    seed_channel(&db);
    save_ai(&db, true);
    seed_video(&db, "new", None);

    run(&db).unwrap();
    run(&db).unwrap();

    assert_eq!(queued(&db), 1);
}

#[test]
fn it_should_skip_if_tagging_is_unavailable() {
    let db = TestDatabase::new();
    seed_channel(&db);
    save_ai(&db, false);
    seed_video(&db, "new", None);

    let result = run(&db);

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(queued(&db), 0);
}

fn run(db: &TestDatabase) -> Result<TaskOutcome, String> {
    BackfillTagsTask::new(tag_backfiller(db.database(), now()))
        .handle(&Task::BackfillTags)
        .map_err(|error| error.to_string())
}

fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

fn queued(db: &TestDatabase) -> usize {
    SqliteTaskRepository::new(db.database(), Arc::new(FixedClock(now())))
        .list_non_completed()
        .unwrap()
        .iter()
        .filter(|task| matches!(task.task, Task::TagVideo { .. }))
        .count()
}

fn save_ai(db: &TestDatabase, ai_enabled: bool) {
    SqlitePreferencesRepository::new(db.database())
        .save(&Preferences {
            ai_enabled,
            ollama_url: Some(OllamaUrl::new("http://mac.local:11434").unwrap()),
            ..Preferences::default()
        })
        .unwrap();
}

fn seed_channel(db: &TestDatabase) {
    SqliteChannelRepository::new(db.database())
        .insert(&Channel::create(
            ChannelHandle::new("@gotham").unwrap(),
            "GothamChess",
            "UC1",
            Quality::High,
            VideoLimit::new(100).unwrap(),
            ReconcileInterval::default_interval(),
            PlaylistPath::new("creators/gotham").unwrap(),
            None,
            now(),
        ))
        .unwrap();
}

/// A downloaded video, watched and synced `watched_days_ago` when given.
fn video(id: &str, watched_days_ago: Option<i64>) -> Video {
    let synced_at = now() - Duration::days(watched_days_ago.unwrap_or(1));
    let video = Video::create(YoutubeVideoId::new(id).unwrap(), id, synced_at).mark_downloaded(
        Quality::High,
        format!("{id}.mp4"),
        None,
        None,
        synced_at,
    );
    match watched_days_ago {
        Some(_) => video.mark_watched(synced_at, WatchedVia::Manual),
        None => video,
    }
}

fn seed_video(db: &TestDatabase, id: &str, watched_days_ago: Option<i64>) {
    insert(db, video(id, watched_days_ago));
}

fn insert(db: &TestDatabase, video: Video) {
    SqliteVideoRepository::new(db.database())
        .insert(&video)
        .unwrap();
    SqliteChannelVideoRepository::new(db.database())
        .save(&ChannelVideo::create(
            ChannelHandle::new("@gotham").unwrap(),
            video.id,
            0,
            now(),
        ))
        .unwrap();
}
