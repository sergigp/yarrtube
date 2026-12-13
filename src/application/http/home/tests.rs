use super::dto::{
    ClickedPositionResponse, HomeMetricsQuery, HomeMetricsResponse, MetricsWeekResponse,
    RowHitsResponse, SourceCatchUpResponse, TopRowResponse,
};
use super::*;
use crate::application::http::test_support::home_signals_reader;
use crate::domain::category::CategoryId;
use crate::domain::channel::{Channel, ChannelHandle, VideoLimit};
use crate::domain::channel_video::ChannelVideo;
use crate::domain::home_visit::{HomeImpression, HomeRow, HomeSpot, HomeVisit, RowPosition};
use crate::domain::playlist::PlaylistPath;
use crate::domain::services::HomeMetricsReader;
use crate::domain::services::{CategoryVideoCollector, VideoSearcher};
use crate::domain::shared::{Quality, ReconcileInterval};

use crate::domain::video::{EpisodeNumber, Video, WatchedVia, YoutubeVideoId};
use crate::domain::video_metadata::VideoMetadata;
use crate::domain::video_play::{NewVideoPlay, PlayOrigin, VideoPlay, VideoPlayId};
use crate::infrastructure::repositories::sqlite_category_repository::SqliteCategoryRepository;
use crate::infrastructure::repositories::sqlite_channel_repository::ChannelRepository;
use crate::infrastructure::repositories::sqlite_channel_repository::SqliteChannelRepository;
use crate::infrastructure::repositories::sqlite_channel_video_repository::ChannelVideoRepository;
use crate::infrastructure::repositories::sqlite_channel_video_repository::SqliteChannelVideoRepository;
use crate::infrastructure::repositories::sqlite_home_impression_repository::{
    HomeImpressionRepository, SqliteHomeImpressionRepository,
};
use crate::infrastructure::repositories::sqlite_home_visit_repository::{
    HomeVisitRepository, SqliteHomeVisitRepository,
};
use crate::infrastructure::repositories::sqlite_playlist_repository::SqlitePlaylistRepository;
use crate::infrastructure::repositories::sqlite_playlist_video_repository::SqlitePlaylistVideoRepository;
use crate::infrastructure::repositories::sqlite_preferences_repository::SqlitePreferencesRepository;
use crate::infrastructure::repositories::sqlite_video_categories_repository::SqliteVideoCategoriesRepository;
use crate::infrastructure::repositories::sqlite_video_metadata_repository::SqliteVideoMetadataRepository;
use crate::infrastructure::repositories::sqlite_video_metadata_repository::VideoMetadataRepository;
use crate::infrastructure::repositories::sqlite_video_play_repository::{
    SqliteVideoPlayRepository, VideoPlayRepository,
};
use crate::infrastructure::repositories::sqlite_video_repository::{
    SqliteVideoRepository, VideoRepository,
};
use crate::infrastructure::repositories::sqlite_video_summary_repository::SqliteVideoSummaryRepository;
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

#[tokio::test]
async fn it_should_record_an_impression() {
    let db = TestDatabase::new();
    let impressions = SqliteHomeImpressionRepository::new(db.database());
    seed_visit(&SqliteHomeVisitRepository::new(db.database()), now(), now());
    seed_video(&db, "v1", "v1");

    let response = record(recorder(&db), 1, request("rec-v1", "new_for_you", 0)).await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        impressions.list_seen_since(days_ago(1)).unwrap(),
        vec![seen(1, "v1", "rec-v1", HomeRow::NewForYou, 0)]
    );
}

#[tokio::test]
async fn it_should_record_a_wildcard_impression() {
    let db = TestDatabase::new();
    let impressions = SqliteHomeImpressionRepository::new(db.database());
    seed_visit(&SqliteHomeVisitRepository::new(db.database()), now(), now());
    seed_video(&db, "v1", "v1");

    let response = record(recorder(&db), 1, request("rec-v1", "wildcard", 2)).await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        impressions.list_seen_since(days_ago(1)).unwrap(),
        vec![seen(1, "v1", "rec-v1", HomeRow::Wildcard, 2)]
    );
}

#[tokio::test]
async fn it_should_record_an_impression_in_a_mood_row() {
    let db = TestDatabase::new();
    let impressions = SqliteHomeImpressionRepository::new(db.database());
    seed_visit(&SqliteHomeVisitRepository::new(db.database()), now(), now());
    seed_video(&db, "v1", "v1");

    let response = record(recorder(&db), 1, request("rec-v1", "listen", 0)).await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        impressions.list_seen_since(days_ago(1)).unwrap(),
        vec![seen(1, "v1", "rec-v1", HomeRow::Listen, 0)]
    );
}

#[tokio::test]
async fn it_should_keep_the_first_impression_of_a_youtube_video_in_a_visit() {
    let db = TestDatabase::new();
    let visits = SqliteHomeVisitRepository::new(db.database());
    let impressions = SqliteHomeImpressionRepository::new(db.database());
    seed_visit(&visits, now(), now());
    seed_visit(&visits, now(), now());
    seed_video(&db, "v1", "v1");
    seed_video(&db, "copy", "v1");

    record(recorder(&db), 1, request("rec-v1", "latest", 4))
        .await
        .unwrap();
    record(recorder(&db), 1, request("rec-v1", "new_for_you", 0))
        .await
        .unwrap();
    record(recorder(&db), 1, request("rec-copy", "new_for_you", 1))
        .await
        .unwrap();
    record(recorder(&db), 2, request("rec-v1", "new_for_you", 0))
        .await
        .unwrap();

    assert_eq!(
        impressions.list_seen_since(days_ago(1)).unwrap(),
        vec![
            seen(1, "v1", "rec-v1", HomeRow::Latest, 4),
            seen(2, "v1", "rec-v1", HomeRow::NewForYou, 0),
        ]
    );
}

#[tokio::test]
async fn it_should_record_a_category_impression_with_its_category() {
    let db = TestDatabase::new();
    let impressions = SqliteHomeImpressionRepository::new(db.database());
    seed_visit(&SqliteHomeVisitRepository::new(db.database()), now(), now());
    seed_video(&db, "v1", "v1");
    let request = RecordImpressionRequest {
        category_id: Some("chess".to_string()),
        ..request("rec-v1", "category", 2)
    };

    let response = record(recorder(&db), 1, request).await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        impressions.list_seen_since(days_ago(1)).unwrap(),
        vec![seen(
            1,
            "v1",
            "rec-v1",
            HomeRow::Category(CategoryId::new("chess").unwrap()),
            2
        )]
    );
}

#[tokio::test]
async fn it_should_fail_to_record_an_impression_if_category_missing() {
    let response = record(any_recorder(), 1, request("rec-v1", "category", 0)).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "category_id is required for the category row"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_record_an_impression_if_row_unknown() {
    let response = record(any_recorder(), 1, request("rec-v1", "sidebar", 0)).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Row must be one of new_for_you, wildcard, listen, focus, continue_watching, category, quick_watches or latest (got \"sidebar\")"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_record_an_impression_if_visit_not_found() {
    let db = TestDatabase::new();
    let impressions = SqliteHomeImpressionRepository::new(db.database());
    seed_video(&db, "v1", "v1");

    let response = record(recorder(&db), 7, request("rec-v1", "latest", 0)).await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "home visit 7 not found"
        ))
    );
    assert_eq!(impressions.list_seen_since(days_ago(1)).unwrap(), vec![]);
}

#[tokio::test]
async fn it_should_fail_to_record_an_impression_if_video_not_found() {
    let db = TestDatabase::new();
    seed_visit(&SqliteHomeVisitRepository::new(db.database()), now(), now());

    let response = record(recorder(&db), 1, request("missing", "latest", 0)).await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "video missing not found"
        ))
    );
}

#[tokio::test]
async fn it_should_count_a_visit_as_a_hit_if_a_home_play_passed_half() {
    let db = TestDatabase::new();
    let visit = seed_visit(
        &SqliteHomeVisitRepository::new(db.database()),
        minutes_ago(60),
        minutes_ago(60),
    );
    let play = home_play(visit.id, HomeRow::NewForYou, 0, "v1", minutes_ago(60));
    seed_play(&db, play, Some(Duration::minutes(10)));

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.weeks.first(), Some(&week(0, 1, 1)));
}

#[tokio::test]
async fn it_should_not_count_a_hit_if_the_video_was_only_marked_watched() {
    let db = TestDatabase::new();
    let visit = seed_visit(
        &SqliteHomeVisitRepository::new(db.database()),
        minutes_ago(60),
        minutes_ago(60),
    );
    SqliteVideoRepository::new(db.database())
        .insert(&video("v1").mark_watched(minutes_ago(50), WatchedVia::Manual))
        .unwrap();
    let play = home_play(visit.id, HomeRow::NewForYou, 0, "v1", minutes_ago(60));
    seed_play(&db, play, None);

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.weeks.first(), Some(&week(0, 1, 0)));
}

#[tokio::test]
async fn it_should_count_a_hit_reached_after_the_visit_within_12_hours() {
    let db = TestDatabase::new();
    let visit = seed_visit(
        &SqliteHomeVisitRepository::new(db.database()),
        minutes_ago(360),
        minutes_ago(360),
    );
    let play = home_play(visit.id, HomeRow::Latest, 0, "v1", minutes_ago(360));
    seed_play(&db, play, Some(Duration::hours(5)));

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.weeks.first(), Some(&week(0, 1, 1)));
}

#[tokio::test]
async fn it_should_not_count_a_hit_reached_after_12_hours() {
    let db = TestDatabase::new();
    let visit = seed_visit(
        &SqliteHomeVisitRepository::new(db.database()),
        days_ago(1),
        days_ago(1),
    );
    let play = home_play(visit.id, HomeRow::Latest, 0, "v1", days_ago(1));
    seed_play(&db, play, Some(Duration::hours(13)));

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.weeks.first(), Some(&week(0, 1, 0)));
}

#[tokio::test]
async fn it_should_not_count_a_watched_through_play_never_engaged_as_a_hit() {
    let db = TestDatabase::new();
    let visit = seed_visit(
        &SqliteHomeVisitRepository::new(db.database()),
        minutes_ago(60),
        minutes_ago(60),
    );
    let plays = SqliteVideoPlayRepository::new(db.database());
    let play = plays
        .insert(&home_play(
            visit.id,
            HomeRow::NewForYou,
            0,
            "v1",
            minutes_ago(60),
        ))
        .unwrap();
    plays
        .save(&VideoPlay {
            became_watched: true,
            ..play
        })
        .unwrap();

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.weeks.first(), Some(&week(0, 1, 0)));
}

#[tokio::test]
async fn it_should_not_count_a_rewatch_as_a_hit() {
    let db = TestDatabase::new();
    let visit = seed_visit(
        &SqliteHomeVisitRepository::new(db.database()),
        minutes_ago(60),
        minutes_ago(60),
    );
    let play = NewVideoPlay {
        rewatch: true,
        ..home_play(visit.id, HomeRow::NewForYou, 0, "v1", minutes_ago(60))
    };
    seed_play(&db, play, Some(Duration::minutes(10)));

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.weeks.first(), Some(&week(0, 1, 0)));
}

#[tokio::test]
async fn it_should_not_count_a_play_from_elsewhere_as_a_hit() {
    let db = TestDatabase::new();
    let visit = seed_visit(
        &SqliteHomeVisitRepository::new(db.database()),
        minutes_ago(60),
        minutes_ago(60),
    );
    let play = NewVideoPlay {
        origin: PlayOrigin::Channel,
        ..home_play(visit.id, HomeRow::NewForYou, 0, "v1", minutes_ago(60))
    };
    seed_play(&db, play, Some(Duration::minutes(10)));

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.weeks.first(), Some(&week(0, 1, 0)));
}

#[tokio::test]
async fn it_should_list_8_empty_weeks_if_nothing_recorded() {
    let db = TestDatabase::new();

    let response = metrics(metrics_reader(&db), None).await;

    assert_eq!(
        response,
        Ok(HomeMetricsResponse {
            weeks: (0..8).map(|ago| week(ago, 0, 0)).collect(),
            rows: vec![],
            positions: vec![],
            top_row: TopRowResponse {
                seen: 0,
                ignored: 0
            },
            catch_up: vec![],
        })
    );
}

#[tokio::test]
async fn it_should_count_visits_and_hits_per_week_newest_first() {
    let db = TestDatabase::new();
    let visits = SqliteHomeVisitRepository::new(db.database());
    [9, 9, 2, 2, 2].into_iter().for_each(|days| {
        seed_visit(&visits, days_ago(days), days_ago(days));
    });
    [(1, "v1"), (2, "v2"), (3, "v3")]
        .into_iter()
        .for_each(|(visit_id, youtube_id)| {
            let at = days_ago(if visit_id <= 2 { 9 } else { 2 });
            let visit_id = HomeVisitId::new(visit_id).unwrap();
            let play = home_play(visit_id, HomeRow::Latest, 0, youtube_id, at);
            seed_play(&db, play, Some(Duration::minutes(10)));
        });

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(
        response.weeks.get(..2),
        Some([week(0, 3, 1), week(1, 2, 2)].as_slice())
    );
}

#[tokio::test]
async fn it_should_leave_visits_before_the_window_out() {
    let db = TestDatabase::new();
    seed_visit(
        &SqliteHomeVisitRepository::new(db.database()),
        days_ago(15),
        days_ago(15),
    );

    let response = metrics(metrics_reader(&db), Some("2")).await.unwrap();

    assert_eq!(response.weeks, vec![week(0, 0, 0), week(1, 0, 0)]);
}

#[tokio::test]
async fn it_should_fail_to_read_metrics_if_weeks_out_of_range() {
    let response = metrics(any_metrics_reader(), Some("26")).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Weeks must be between 1 and 25 (got 26)"
        ))
    );
}

#[tokio::test]
async fn it_should_count_a_visit_at_a_week_boundary_in_the_older_week() {
    let db = TestDatabase::new();
    seed_visit(
        &SqliteHomeVisitRepository::new(db.database()),
        days_ago(7),
        days_ago(7),
    );

    let response = metrics(metrics_reader(&db), Some("2")).await.unwrap();

    assert_eq!(response.weeks, vec![week(0, 0, 0), week(1, 1, 0)]);
}

#[tokio::test]
async fn it_should_fail_to_read_metrics_if_the_database_fails() {
    let response = metrics(any_metrics_reader(), None).await;

    assert_eq!(
        response,
        Err(ApiError::internal("failed to prepare list home visits"))
    );
}

#[tokio::test]
async fn it_should_count_seen_plays_and_hits_per_row() {
    let db = TestDatabase::new();
    let visit = seed_recent_visit(&db);
    ["v1", "v2", "v3", "v4"]
        .into_iter()
        .for_each(|youtube_id| seed_impression(&db, visit, youtube_id, HomeRow::NewForYou));
    seed_row_play(&db, visit, HomeRow::NewForYou, 0, "v1", true);
    seed_row_play(&db, visit, HomeRow::NewForYou, 1, "v2", false);

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.rows, vec![row("new_for_you", 4, 2, 1)]);
}

#[tokio::test]
async fn it_should_count_the_wildcard_as_its_own_row() {
    let db = TestDatabase::new();
    let visit = seed_recent_visit(&db);
    seed_impression(&db, visit, "v1", HomeRow::NewForYou);
    seed_impression(&db, visit, "v2", HomeRow::Wildcard);
    seed_row_play(&db, visit, HomeRow::Wildcard, 2, "v2", true);

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(
        response.rows,
        vec![row("new_for_you", 1, 0, 0), row("wildcard", 1, 1, 1)]
    );
}

#[tokio::test]
async fn it_should_merge_category_sections_into_one_row() {
    let db = TestDatabase::new();
    let visit = seed_recent_visit(&db);
    let category = |id: &str| HomeRow::Category(CategoryId::new(id).unwrap());
    seed_row_play(&db, visit, category("chess"), 0, "v1", false);
    seed_row_play(&db, visit, category("cooking"), 0, "v2", false);

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.rows, vec![row("category", 0, 2, 0)]);
}

#[tokio::test]
async fn it_should_list_mood_rows_only_if_used() {
    let db = TestDatabase::new();
    let visit = seed_recent_visit(&db);
    seed_impression(&db, visit, "v1", HomeRow::Listen);
    seed_row_play(&db, visit, HomeRow::Listen, 0, "v1", true);

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.rows, vec![row("listen", 1, 1, 1)]);
}

#[tokio::test]
async fn it_should_count_home_plays_per_row_and_position() {
    let db = TestDatabase::new();
    let visit = seed_recent_visit(&db);
    seed_row_play(&db, visit, HomeRow::Latest, 2, "v1", false);
    seed_row_play(&db, visit, HomeRow::NewForYou, 4, "v2", false);
    ["v3", "v4", "v5"]
        .into_iter()
        .for_each(|youtube_id| seed_row_play(&db, visit, HomeRow::NewForYou, 0, youtube_id, false));

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(
        response.positions,
        vec![
            clicked("new_for_you", 0, 3),
            clicked("new_for_you", 4, 1),
            clicked("latest", 2, 1),
        ]
    );
}

#[tokio::test]
async fn it_should_count_new_for_you_cards_seen_in_3_visits_and_never_played() {
    let db = TestDatabase::new();
    (0..3).for_each(|_| {
        let visit = seed_recent_visit(&db);
        seed_impression(&db, visit, "v1", HomeRow::NewForYou);
    });

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.top_row, top_row(1, 1));
}

#[tokio::test]
async fn it_should_not_count_a_card_played_after_it_was_seen() {
    let db = TestDatabase::new();
    (0..3).for_each(|_| {
        let visit = seed_recent_visit(&db);
        seed_impression(&db, visit, "v1", HomeRow::NewForYou);
        seed_impression(&db, visit, "v2", HomeRow::NewForYou);
    });
    let play = NewVideoPlay {
        origin: PlayOrigin::Channel,
        ..home_play(
            HomeVisitId::new(1).unwrap(),
            HomeRow::NewForYou,
            0,
            "v2",
            minutes_ago(30),
        )
    };
    seed_play(&db, play, None);

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.top_row, top_row(2, 1));
}

#[tokio::test]
async fn it_should_not_count_a_card_seen_in_2_visits() {
    let db = TestDatabase::new();
    (0..2).for_each(|_| {
        let visit = seed_recent_visit(&db);
        seed_impression(&db, visit, "v1", HomeRow::NewForYou);
    });

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.top_row, top_row(1, 0));
}

#[tokio::test]
async fn it_should_count_a_card_ignored_if_only_another_video_was_played() {
    let db = TestDatabase::new();
    (0..3).for_each(|_| {
        let visit = seed_recent_visit(&db);
        seed_impression(&db, visit, "v1", HomeRow::NewForYou);
    });
    let play = NewVideoPlay {
        origin: PlayOrigin::Channel,
        ..home_play(
            HomeVisitId::new(1).unwrap(),
            HomeRow::NewForYou,
            0,
            "v2",
            minutes_ago(30),
        )
    };
    seed_play(&db, play, None);

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.top_row, top_row(1, 1));
}

#[tokio::test]
async fn it_should_report_the_median_catch_up_delay_of_a_source() {
    let db = TestDatabase::new();
    [("v1", 18), ("v2", 20), ("v3", 30)]
        .into_iter()
        .for_each(|(youtube_id, delay)| {
            publish(&db, "@aleix", youtube_id, WatchedVia::Playback, delay)
        });

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.catch_up, vec![catch_up("@aleix", 3, 1200)]);
}

#[tokio::test]
async fn it_should_leave_bulk_marks_out_of_catch_up() {
    let db = TestDatabase::new();
    ["v1", "v2"]
        .into_iter()
        .for_each(|youtube_id| publish(&db, "@aleix", youtube_id, WatchedVia::Bulk, 18));

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(response.catch_up, vec![]);
}

#[tokio::test]
async fn it_should_list_the_5_sources_with_the_highest_affinity() {
    let db = TestDatabase::new();
    (1..=7).for_each(|watched| {
        (0..7).for_each(|i| {
            let via = if i < watched {
                WatchedVia::Playback
            } else {
                WatchedVia::Plex
            };
            publish(
                &db,
                &format!("@channel{watched}"),
                &format!("v{watched}-{i}"),
                via,
                10,
            );
        })
    });

    let response = metrics(metrics_reader(&db), None).await.unwrap();

    assert_eq!(
        response.catch_up,
        (3..=7)
            .rev()
            .map(|watched| catch_up(&format!("@channel{watched}"), watched, 600))
            .collect::<Vec<_>>()
    );
}

async fn record(
    recorder: HomeVisitRecorder,
    visit_id: i64,
    request: RecordImpressionRequest,
) -> Result<StatusCode, ApiError> {
    record_home_impression(State(recorder), Path(visit_id), Json(request)).await
}

fn request(video_id: &str, row: &str, position: i64) -> RecordImpressionRequest {
    RecordImpressionRequest {
        video_id: Some(video_id.to_string()),
        row: Some(row.to_string()),
        position: Some(position),
        category_id: None,
    }
}

/// Stores a video `rec-<id>` of the YouTube video `youtube_id`.
fn seed_video(db: &TestDatabase, id: &str, youtube_id: &str) {
    SqliteVideoRepository::new(db.database())
        .insert(&Video {
            id: VideoId::new(format!("rec-{id}")).unwrap(),
            ..video(youtube_id)
        })
        .unwrap();
}

fn seen(
    visit_id: i64,
    youtube_id: &str,
    video_id: &str,
    row: HomeRow,
    position: i64,
) -> HomeImpression {
    HomeImpression {
        spot: HomeSpot {
            visit_id: HomeVisitId::new(visit_id).unwrap(),
            row,
            position: RowPosition::new(position).unwrap(),
        },
        youtube_id: YoutubeVideoId::new(youtube_id).unwrap(),
        video_id: VideoId::new(video_id).unwrap(),
        seen_at: now(),
    }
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

/// A recorder for tests whose request is rejected before reaching it, on an
/// unmigrated in-memory database.
fn any_recorder() -> HomeVisitRecorder {
    HomeVisitRecorder::new(
        Arc::new(SqliteHomeVisitRepository::new(unused_connection())),
        Arc::new(SqliteHomeImpressionRepository::new(unused_connection())),
        Arc::new(SqliteVideoPlayRepository::new(unused_connection())),
        Arc::new(SqliteVideoRepository::new(unused_connection())),
        Arc::new(FixedClock(now())),
    )
}

fn unused_connection() -> crate::infrastructure::shared::sqlite_connection::Database {
    crate::infrastructure::shared::sqlite_connection::Database::single(
        rusqlite::Connection::open_in_memory().unwrap(),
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
            rewatch: false,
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

async fn metrics(
    reader: HomeMetricsReader,
    weeks: Option<&str>,
) -> Result<HomeMetricsResponse, ApiError> {
    let query = HomeMetricsQuery {
        weeks: weeks.map(str::to_string),
    };
    home_metrics(State(reader), Query(query))
        .await
        .map(|Json(response)| response)
}

fn metrics_reader(db: &TestDatabase) -> HomeMetricsReader {
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(now())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        CategoryVideoCollector::new(
            Arc::new(SqliteChannelRepository::new(db.database())),
            Arc::new(SqliteChannelVideoRepository::new(db.database())),
            Arc::new(SqlitePlaylistRepository::new(db.database())),
            Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
            Arc::new(SqliteVideoRepository::new(db.database())),
            Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        ),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), now()),
    );
    HomeMetricsReader::new(
        Arc::new(SqliteHomeVisitRepository::new(db.database())),
        Arc::new(SqliteHomeImpressionRepository::new(db.database())),
        Arc::new(SqliteVideoPlayRepository::new(db.database())),
        video_searcher,
        home_signals_reader(db.database(), now()),
        Arc::new(FixedClock(now())),
    )
}

/// A play of `youtube_id` started `at` from the card at `position` of `row`.
fn home_play(
    visit_id: HomeVisitId,
    row: HomeRow,
    position: i64,
    youtube_id: &str,
    at: DateTime<Utc>,
) -> NewVideoPlay {
    NewVideoPlay {
        video_id: VideoId::new(format!("rec-{youtube_id}")).unwrap(),
        youtube_id: YoutubeVideoId::new(youtube_id).unwrap(),
        origin: PlayOrigin::Home(HomeSpot {
            visit_id,
            row,
            position: RowPosition::new(position).unwrap(),
        }),
        started_at: at,
        rewatch: false,
    }
}

/// Stores `play`, engaged `engaged_after` it started.
fn seed_play(db: &TestDatabase, play: NewVideoPlay, engaged_after: Option<Duration>) {
    let plays = SqliteVideoPlayRepository::new(db.database());
    let stored = plays.insert(&play).unwrap();
    plays
        .save(&VideoPlay {
            engaged_at: engaged_after.map(|after| stored.started_at + after),
            ..stored
        })
        .unwrap();
}

/// The 7-day period `weeks_ago` periods before the one ending now.
fn week(weeks_ago: i64, visits: u32, hits: u32) -> MetricsWeekResponse {
    let ends_at = days_ago(7 * weeks_ago);
    MetricsWeekResponse {
        starts_at: ends_at - Duration::days(7),
        ends_at,
        visits,
        hits,
    }
}

/// A reader for tests whose request is rejected before reaching it, on an
/// unmigrated in-memory database.
fn any_metrics_reader() -> HomeMetricsReader {
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(unused_connection())),
        Arc::new(SqlitePlaylistVideoRepository::new(unused_connection())),
        Arc::new(SqliteChannelRepository::new(unused_connection())),
        Arc::new(SqliteChannelVideoRepository::new(unused_connection())),
        Arc::new(SqliteVideoRepository::new(unused_connection())),
        Arc::new(SqliteVideoMetadataRepository::new(unused_connection())),
        Arc::new(FixedClock(now())),
        Arc::new(SqliteCategoryRepository::new(unused_connection())),
        CategoryVideoCollector::new(
            Arc::new(SqliteChannelRepository::new(unused_connection())),
            Arc::new(SqliteChannelVideoRepository::new(unused_connection())),
            Arc::new(SqlitePlaylistRepository::new(unused_connection())),
            Arc::new(SqlitePlaylistVideoRepository::new(unused_connection())),
            Arc::new(SqliteVideoRepository::new(unused_connection())),
            Arc::new(SqliteVideoCategoriesRepository::new(unused_connection())),
        ),
        Arc::new(SqlitePreferencesRepository::new(unused_connection())),
        Arc::new(SqliteVideoSummaryRepository::new(unused_connection())),
        home_signals_reader(unused_connection(), now()),
    );
    HomeMetricsReader::new(
        Arc::new(SqliteHomeVisitRepository::new(unused_connection())),
        Arc::new(SqliteHomeImpressionRepository::new(unused_connection())),
        Arc::new(SqliteVideoPlayRepository::new(unused_connection())),
        video_searcher,
        home_signals_reader(unused_connection(), now()),
        Arc::new(FixedClock(now())),
    )
}

/// A visit started an hour ago.
fn seed_recent_visit(db: &TestDatabase) -> HomeVisitId {
    let visits = SqliteHomeVisitRepository::new(db.database());
    seed_visit(&visits, minutes_ago(60), minutes_ago(60)).id
}

fn seed_impression(db: &TestDatabase, visit_id: HomeVisitId, youtube_id: &str, row: HomeRow) {
    SqliteHomeImpressionRepository::new(db.database())
        .insert(&HomeImpression {
            spot: HomeSpot {
                row,
                ..impression(visit_id, youtube_id, minutes_ago(60)).spot
            },
            ..impression(visit_id, youtube_id, minutes_ago(60))
        })
        .unwrap();
}

/// A play from a card of an hour ago, engaged 10 minutes later if `hit`.
fn seed_row_play(
    db: &TestDatabase,
    visit_id: HomeVisitId,
    row: HomeRow,
    position: i64,
    youtube_id: &str,
    hit: bool,
) {
    let play = home_play(visit_id, row, position, youtube_id, minutes_ago(60));
    seed_play(db, play, hit.then(|| Duration::minutes(10)));
}

fn row(row: &'static str, cards_seen: u32, plays: u32, hits: u32) -> RowHitsResponse {
    RowHitsResponse {
        row,
        cards_seen,
        plays,
        hits,
    }
}

fn clicked(row: &'static str, position: u32, plays: u32) -> ClickedPositionResponse {
    ClickedPositionResponse {
        row,
        position,
        plays,
    }
}

fn top_row(seen: u32, ignored: u32) -> TopRowResponse {
    TopRowResponse { seen, ignored }
}

/// A video of channel `handle` published 10 days ago and watched
/// `delay_hours` later, marked as `via`.
fn publish(db: &TestDatabase, handle: &str, youtube_id: &str, via: WatchedVia, delay_hours: i64) {
    let published_at = days_ago(10);
    let channels = SqliteChannelRepository::new(db.database());
    let channel_id = ChannelHandle::new(handle).unwrap();
    if channels.find(&channel_id).unwrap().is_none() {
        channels.insert(&channel(handle)).unwrap();
    }
    let video = video(youtube_id)
        .mark_downloaded(Quality::High, "video.mp4", None, Some(600), published_at)
        .mark_watched(published_at + Duration::hours(delay_hours), via);
    SqliteVideoRepository::new(db.database())
        .insert(&video)
        .unwrap();
    SqliteChannelVideoRepository::new(db.database())
        .save(&ChannelVideo::create(
            channel_id,
            video.id.clone(),
            0,
            now(),
        ))
        .unwrap();
    let video_dir = tempfile::tempdir().unwrap();
    SqliteVideoMetadataRepository::new(db.database())
        .save(
            &video.id,
            &VideoMetadata::new(
                youtube_id,
                "",
                handle,
                handle,
                published_at,
                None,
                Vec::new(),
                youtube_id,
                None,
                youtube_id,
                now(),
            ),
            &EpisodeNumber::from_columns(2026, 10101).unwrap(),
            &video_dir.path().join("video.nfo"),
        )
        .unwrap();
}

/// A channel named as its handle.
fn channel(handle: &str) -> Channel {
    Channel::create(
        ChannelHandle::new(handle).unwrap(),
        handle,
        format!("UC{handle}"),
        Quality::High,
        VideoLimit::new(10).unwrap(),
        ReconcileInterval::default_interval(),
        PlaylistPath::new(format!("creators/{}", &handle[1..])).unwrap(),
        None,
        now(),
    )
}

fn catch_up(source_name: &str, watched: u32, median_delay_minutes: i64) -> SourceCatchUpResponse {
    SourceCatchUpResponse {
        source_name: source_name.to_string(),
        watched,
        median_delay_minutes,
    }
}
