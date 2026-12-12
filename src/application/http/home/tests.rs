use super::*;
use crate::domain::home_visit::{HomeImpression, HomeVisit};
use crate::domain::video::{Video, YoutubeVideoId};
use crate::domain::video_play::{NewVideoPlay, PlayOrigin, VideoPlayId};
use crate::infrastructure::repositories::sqlite_home_impression_repository::{
    HomeImpressionRepository, SqliteHomeImpressionRepository,
};
use crate::infrastructure::repositories::sqlite_home_visit_repository::{
    HomeVisitRepository, SqliteHomeVisitRepository,
};
use crate::infrastructure::repositories::sqlite_video_play_repository::{
    SqliteVideoPlayRepository, VideoPlayRepository,
};
use crate::infrastructure::repositories::sqlite_video_repository::{
    SqliteVideoRepository, VideoRepository,
};
use crate::infrastructure::shared::sqlite_connection::TestDatabase;
use crate::infrastructure::shared::system_clock::FixedClock;
use chrono::{DateTime, Duration, Utc};
use std::sync::Arc;

#[tokio::test]
async fn it_should_start_the_first_home_visit() {
    let db = TestDatabase::new();
    let visits = SqliteHomeVisitRepository::new(db.database());

    let response = start(recorder(&db)).await;

    assert_eq!(response, Ok(visit_response(1, now())));
    assert_eq!(visits.find_latest().unwrap(), Some(visit(1, now(), now())));
}

#[tokio::test]
async fn it_should_continue_a_visit_seen_within_30_minutes() {
    let db = TestDatabase::new();
    let visits = SqliteHomeVisitRepository::new(db.database());
    seed_visit(&visits, minutes_ago(10), minutes_ago(10));

    let response = start(recorder(&db)).await;

    assert_eq!(response, Ok(visit_response(1, minutes_ago(10))));
    assert_eq!(
        visits.find_latest().unwrap(),
        Some(visit(1, minutes_ago(10), now()))
    );
}

#[tokio::test]
async fn it_should_continue_a_visit_each_view_extends() {
    let db = TestDatabase::new();
    let visits = SqliteHomeVisitRepository::new(db.database());
    seed_visit(&visits, minutes_ago(50), minutes_ago(25));

    let response = start(recorder(&db)).await;

    assert_eq!(response, Ok(visit_response(1, minutes_ago(50))));
}

#[tokio::test]
async fn it_should_start_a_new_visit_after_30_minutes_away() {
    let db = TestDatabase::new();
    let visits = SqliteHomeVisitRepository::new(db.database());
    seed_visit(&visits, minutes_ago(30), minutes_ago(30));

    let response = start(recorder(&db)).await;

    assert_eq!(response, Ok(visit_response(2, now())));
}

#[tokio::test]
async fn it_should_prune_signals_older_than_180_days_if_a_visit_starts() {
    let db = TestDatabase::new();
    let visits = SqliteHomeVisitRepository::new(db.database());
    let impressions = SqliteHomeImpressionRepository::new(db.database());
    let plays = SqliteVideoPlayRepository::new(db.database());
    let old = seed_signals(&visits, &impressions, &plays, days_ago(181), "old");
    let recent = seed_signals(&visits, &impressions, &plays, days_ago(179), "recent");

    start(recorder(&db)).await.unwrap();

    assert_eq!(visits.find(&old.0).unwrap(), None);
    assert_eq!(
        visits.find(&recent.0).unwrap(),
        Some(visit(2, days_ago(179), days_ago(179)))
    );
    assert_eq!(
        impressions.list_seen_since(days_ago(1000)).unwrap(),
        vec![impression(recent.0, "recent", days_ago(179))]
    );
    assert_eq!(plays.find(&old.1).unwrap(), None);
    assert_eq!(
        plays.find(&recent.1).unwrap().map(|play| play.started_at),
        Some(days_ago(179))
    );
}

#[tokio::test]
async fn it_should_prune_nothing_if_a_visit_continues() {
    let db = TestDatabase::new();
    let visits = SqliteHomeVisitRepository::new(db.database());
    let impressions = SqliteHomeImpressionRepository::new(db.database());
    let plays = SqliteVideoPlayRepository::new(db.database());
    let old = seed_signals(&visits, &impressions, &plays, days_ago(181), "old");
    visits
        .save(&visit(1, days_ago(181), minutes_ago(5)))
        .unwrap();

    start(recorder(&db)).await.unwrap();

    assert_eq!(
        impressions.list_seen_since(days_ago(1000)).unwrap(),
        vec![impression(old.0, "old", days_ago(181))]
    );
    assert_eq!(
        plays.find(&old.1).unwrap().map(|play| play.started_at),
        Some(days_ago(181))
    );
}

async fn start(recorder: HomeVisitRecorder) -> Result<HomeVisitResponse, ApiError> {
    start_home_visit(State(recorder))
        .await
        .map(|Json(response)| response)
}

fn recorder(db: &TestDatabase) -> HomeVisitRecorder {
    HomeVisitRecorder::new(
        Arc::new(SqliteHomeVisitRepository::new(db.database())),
        Arc::new(SqliteHomeImpressionRepository::new(db.database())),
        Arc::new(SqliteVideoPlayRepository::new(db.database())),
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(FixedClock(now())),
    )
}

fn now() -> DateTime<Utc> {
    DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap()
}

fn minutes_ago(minutes: i64) -> DateTime<Utc> {
    now() - Duration::minutes(minutes)
}

fn days_ago(days: i64) -> DateTime<Utc> {
    now() - Duration::days(days)
}

fn visit(id: i64, started_at: DateTime<Utc>, last_seen_at: DateTime<Utc>) -> HomeVisit {
    HomeVisit {
        id: HomeVisitId::new(id).unwrap(),
        started_at,
        last_seen_at,
    }
}

fn visit_response(id: i64, started_at: DateTime<Utc>) -> HomeVisitResponse {
    HomeVisitResponse { id, started_at }
}

fn seed_visit(
    visits: &SqliteHomeVisitRepository,
    started_at: DateTime<Utc>,
    last_seen_at: DateTime<Utc>,
) -> HomeVisit {
    let stored = visits.insert(started_at).unwrap();
    let stored = stored.with_last_seen_at(last_seen_at);
    visits.save(&stored).unwrap();
    stored
}

fn impression(visit_id: HomeVisitId, youtube_id: &str, seen_at: DateTime<Utc>) -> HomeImpression {
    HomeImpression {
        spot: HomeSpot {
            visit_id,
            row: HomeRow::Latest,
            position: RowPosition::new(0).unwrap(),
        },
        youtube_id: YoutubeVideoId::new(youtube_id).unwrap(),
        video_id: VideoId::new(format!("rec-{youtube_id}")).unwrap(),
        seen_at,
    }
}

/// A visit, an impression and a play, all of `at`.
fn seed_signals(
    visits: &SqliteHomeVisitRepository,
    impressions: &SqliteHomeImpressionRepository,
    plays: &SqliteVideoPlayRepository,
    at: DateTime<Utc>,
    youtube_id: &str,
) -> (HomeVisitId, VideoPlayId) {
    let visit = seed_visit(visits, at, at);
    impressions
        .insert(&impression(visit.id, youtube_id, at))
        .unwrap();
    let video = video(youtube_id);
    let play = plays
        .insert(&NewVideoPlay {
            video_id: video.id,
            youtube_id: video.youtube_id,
            origin: PlayOrigin::Channel,
            started_at: at,
        })
        .unwrap();
    (visit.id, play.id)
}

fn video(youtube_id: &str) -> Video {
    Video {
        id: VideoId::new(format!("rec-{youtube_id}")).unwrap(),
        ..Video::create(YoutubeVideoId::new(youtube_id).unwrap(), youtube_id, now())
    }
}
