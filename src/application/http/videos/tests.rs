use super::*;
use crate::application::http::test_support::{ai_verdict, categorization_resetter, user_verdict};
use crate::application::http::test_support::{home_signals_reader, video_play_recorder};
use crate::application::http::videos::dto::MoodReasonResponse;
use crate::application::http::videos::dto::{
    NewForYouReasonResponse, StartPlayRequest, StartPlayResponse,
};
use crate::domain::category::{Category, CategoryColor, CategoryMember, CategoryName};
use crate::domain::channel::{Channel, VideoLimit};
use crate::domain::channel_video::ChannelVideo;
use crate::domain::event::{DomainEvent, ScheduledEvent};
use crate::domain::home_visit::{HomeImpression, HomeRow, HomeSpot, HomeVisitId, RowPosition};
use crate::domain::llm_server::OllamaUrl;
use crate::domain::playlist::{Playlist, PlaylistKind, PlaylistName, PlaylistPath};
use crate::domain::playlist_video::PlaylistVideo;
use crate::domain::preferences::{Preferences, SummaryModel, SummarySettings};
use crate::domain::services::CategoryVideoCollector;
use crate::domain::services::VideoPlayRecorder;
use crate::domain::services::{VideoCategoryAssigner, VideoOwnerFinder};
use crate::domain::shared::{Quality, ReconcileInterval};
use crate::domain::task::{ScheduledTask, Task, TaskStatus};
use crate::domain::video::WatchedVia;
use crate::domain::video::{
    Chapters, Download, DownloadFailure, DownloadedQuality, EpisodeNumber, RetryAttempts,
    StepState, StepStatus, Subtitles, Thumbnail, Video, VideoChapter, VideoDiscarded, VideoId,
    WatchState, YoutubeVideoId,
};
use crate::domain::video_category::VideoCategories;
use crate::domain::video_category::{Verdict, VideoCategoriesChanged};
use crate::domain::video_metadata::VideoMetadata;
use crate::domain::video_play::{NewVideoPlay, PlayOrigin, PlayedSeconds, VideoPlay, VideoPlayId};
use crate::domain::video_summary::{SummaryText, VideoSummary};
use crate::domain::video_tags::{Mood, TagAuthor, Topic, VideoTags};
use crate::infrastructure::repositories::filesystem_video_file_repository::FakeVideoFileRepository;
use crate::infrastructure::repositories::sqlite_category_repository::{
    CategoryRepository, SqliteCategoryRepository,
};
use crate::infrastructure::repositories::sqlite_channel_repository::{
    ChannelRepository, SqliteChannelRepository,
};
use crate::infrastructure::repositories::sqlite_channel_video_repository::{
    ChannelVideoRepository, SqliteChannelVideoRepository,
};
use crate::infrastructure::repositories::sqlite_home_impression_repository::{
    HomeImpressionRepository, SqliteHomeImpressionRepository,
};
use crate::infrastructure::repositories::sqlite_home_visit_repository::{
    HomeVisitRepository, SqliteHomeVisitRepository,
};
use crate::infrastructure::repositories::sqlite_playlist_repository::{
    PlaylistRepository, SqlitePlaylistRepository,
};
use crate::infrastructure::repositories::sqlite_playlist_video_repository::{
    PlaylistVideoRepository, SqlitePlaylistVideoRepository,
};
use crate::infrastructure::repositories::sqlite_preferences_repository::{
    PreferencesRepository, SqlitePreferencesRepository,
};
use crate::infrastructure::repositories::sqlite_task_repository::{
    SqliteTaskRepository, TaskRepository,
};
use crate::infrastructure::repositories::sqlite_video_categories_repository::{
    SqliteVideoCategoriesRepository, VideoCategoriesRepository,
};
use crate::infrastructure::repositories::sqlite_video_category_verdict_repository::{
    SqliteVideoCategoryVerdictRepository, VideoCategoryVerdictRepository,
};
use crate::infrastructure::repositories::sqlite_video_metadata_repository::{
    SqliteVideoMetadataRepository, VideoMetadataRepository,
};
use crate::infrastructure::repositories::sqlite_video_play_repository::{
    SqliteVideoPlayRepository, VideoPlayRepository,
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
use crate::infrastructure::shared::category_lock::CategoryLock;
use crate::infrastructure::shared::domain_events::event_publisher::SqliteEventPublisher;
use crate::infrastructure::shared::domain_events::event_repository::{
    EventRepository, SqliteEventRepository,
};
use crate::infrastructure::shared::sqlite_connection::Database;
use crate::infrastructure::shared::sqlite_connection::TestDatabase;
use crate::infrastructure::shared::system_clock::FixedClock;
use chrono::{DateTime, Duration, Utc};
use dto::{
    ChapterResponse, HomeCategorySectionResponse, HomeVideoResponse, HomeVideoSourceResponse,
    StepResponse, VideoCategoryChoiceResponse, VideoStepsResponse,
};
use rusqlite::Connection;
use std::ops::Range;
use std::sync::Arc;

const SUMMARY: &str = "What the video says.";

#[tokio::test]
async fn it_should_include_the_summary_when_listing_playlist_videos() {
    let db = TestDatabase::new();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1").with_summaries_enabled(true))
        .unwrap();
    save_playlist_video(&video_repository, &playlist_video_repository, "PL1", &video);
    save_summary(&db, &video);
    save_preferences(&db, summaries_on());

    let response = list_for_playlist(home_video_searcher(&db), "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            summary: Some(SUMMARY.to_string()),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_hide_the_summary_when_ai_is_off() {
    let db = TestDatabase::new();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1").with_summaries_enabled(true))
        .unwrap();
    save_playlist_video(&video_repository, &playlist_video_repository, "PL1", &video);
    save_summary(&db, &video);
    save_preferences(
        &db,
        Preferences {
            ai_enabled: false,
            ..summaries_on()
        },
    );

    let response = list_for_playlist(home_video_searcher(&db), "PL1").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid1", "My Video")])
    );
    assert_eq!(
        SqliteVideoSummaryRepository::new(db.database())
            .find(&video.id)
            .unwrap()
            .map(|summary| summary.text),
        Some(SummaryText::new(SUMMARY))
    );
}

#[tokio::test]
async fn it_should_hide_the_summary_when_summaries_are_off() {
    let db = TestDatabase::new();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1").with_summaries_enabled(true))
        .unwrap();
    save_playlist_video(&video_repository, &playlist_video_repository, "PL1", &video);
    save_summary(&db, &video);
    save_preferences(
        &db,
        Preferences {
            ai_enabled: true,
            ..Preferences::default()
        },
    );

    let response = list_for_playlist(home_video_searcher(&db), "PL1").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid1", "My Video")])
    );
}

#[tokio::test]
async fn it_should_hide_the_summary_of_a_playlist_with_summaries_off() {
    let db = TestDatabase::new();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(&video_repository, &playlist_video_repository, "PL1", &video);
    save_summary(&db, &video);
    save_preferences(&db, summaries_on());

    let response = list_for_playlist(home_video_searcher(&db), "PL1").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid1", "My Video")])
    );
}

#[tokio::test]
async fn it_should_include_the_summary_when_listing_channel_videos() {
    let db = TestDatabase::new();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None).with_summaries_enabled(true))
        .unwrap();
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &video,
        0,
    );
    save_summary(&db, &video);
    save_preferences(&db, summaries_on());

    let response = list_for_channel(home_video_searcher(&db), "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            summary: Some(SUMMARY.to_string()),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_hide_the_summary_of_a_channel_with_summaries_off() {
    let db = TestDatabase::new();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &video,
        0,
    );
    save_summary(&db, &video);
    save_preferences(&db, summaries_on());

    let response = list_for_channel(home_video_searcher(&db), "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid1", "My Video")])
    );
}

#[tokio::test]
async fn it_should_report_no_summary_for_a_video_without_one() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1").with_summaries_enabled(true))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        ),
    );
    save_preferences(&db, summaries_on());

    let response = list_for_playlist(home_video_searcher(&db), "PL1").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid1", "My Video")])
    );
}

#[tokio::test]
async fn it_should_include_the_video_id_when_listing_category_videos() {
    let db = TestDatabase::new();
    let video = Video {
        id: VideoId::new("rec1").unwrap(),
        ..downloaded_video("vid1", "My Video", None, 10)
    };
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &video,
        0,
    );
    let chess = save_category_of(&db, &[channel_member("@somechannel")]);

    let response = list_for_category(home_video_searcher(&db), chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![CategoryVideoResponse {
            id: "rec1".to_string(),
            ..category_video_in(
                category_video_response("vid1", "My Video", 10, channel_source(None)),
                &[&chess]
            )
        }])
    );
}

#[tokio::test]
async fn it_should_report_in_progress_on_category_videos() {
    let db = TestDatabase::new();
    let video = Video {
        watch: WatchState {
            position: PlaybackPosition::new(480).unwrap(),
            ..WatchState::unwatched()
        },
        ..downloaded_video("vid1", "My Video", None, 10).lasting(Some(2400))
    };
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &video,
        0,
    );
    let chess = save_category_of(&db, &[channel_member("@somechannel")]);

    let response = list_for_category(home_video_searcher(&db), chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![CategoryVideoResponse {
            duration_seconds: Some(2400),
            position_seconds: 480,
            in_progress: true,
            ..category_video_in(
                category_video_response("vid1", "My Video", 10, channel_source(None)),
                &[&chess]
            )
        }])
    );
}

#[tokio::test]
async fn it_should_include_the_summary_when_listing_category_videos() {
    let db = TestDatabase::new();
    let video = downloaded_video("vid1", "My Video", None, 10);
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None).with_summaries_enabled(true))
        .unwrap();
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &video,
        0,
    );
    save_summary(&db, &video);
    let chess = save_category_of(&db, &[channel_member("@somechannel")]);
    save_preferences(&db, summaries_on());

    let response = list_for_category(home_video_searcher(&db), chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![CategoryVideoResponse {
            summary: Some(SUMMARY.to_string()),
            ..category_video_in(
                category_video_response("vid1", "My Video", 10, channel_source(None)),
                &[&chess]
            )
        }])
    );
}

#[tokio::test]
async fn it_should_hide_the_summary_of_a_category_video_when_ai_is_off() {
    let db = TestDatabase::new();
    let video = downloaded_video("vid1", "My Video", None, 10);
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None).with_summaries_enabled(true))
        .unwrap();
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &video,
        0,
    );
    save_summary(&db, &video);
    let chess = save_category_of(&db, &[channel_member("@somechannel")]);
    save_preferences(
        &db,
        Preferences {
            ai_enabled: false,
            ..summaries_on()
        },
    );

    let response = list_for_category(home_video_searcher(&db), chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![category_video_in(
            category_video_response("vid1", "My Video", 10, channel_source(None)),
            &[&chess]
        )])
    );
}

#[tokio::test]
async fn it_should_hide_the_summary_of_a_category_video_whose_source_opted_out() {
    let db = TestDatabase::new();
    let video = downloaded_video("vid1", "My Video", None, 10);
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &SqliteVideoRepository::new(db.database()),
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &video,
    );
    save_summary(&db, &video);
    let chess = save_category_of(&db, &[playlist_member("PL1")]);
    save_preferences(&db, summaries_on());

    let response = list_for_category(home_video_searcher(&db), chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![category_video_in(
            category_video_response("vid1", "My Video", 10, playlist_source()),
            &[&chess]
        )])
    );
}

#[tokio::test]
async fn it_should_follow_the_channel_copy_of_a_category_video() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_copy = downloaded_video("vid1", "My Video", None, 10);
    let playlist_copy = downloaded_video("vid1", "My Video", None, 10);
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1").with_summaries_enabled(true))
        .unwrap();
    save_channel_video(
        &video_repository,
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &channel_copy,
        0,
    );
    save_playlist_video(
        &video_repository,
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &playlist_copy,
    );
    save_summary(&db, &channel_copy);
    save_summary(&db, &playlist_copy);
    let chess = save_category_of(
        &db,
        &[channel_member("@somechannel"), playlist_member("PL1")],
    );
    save_preferences(&db, summaries_on());

    let response = list_for_category(home_video_searcher(&db), chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![category_video_in(
            category_video_response("vid1", "My Video", 10, channel_source(None)),
            &[&chess]
        )])
    );
}

#[tokio::test]
async fn it_should_list_playlist_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid1", "My Video")])
    );
}

#[tokio::test]
async fn it_should_include_the_episode_number_when_listing_playlist_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = Video {
        episode_number: Some(EpisodeNumber::from_columns(1, 7).unwrap()),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
    };
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            episode: Some(7),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_include_the_episode_number_when_listing_channel_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let video = Video {
        episode_number: Some(EpisodeNumber::from_columns(2024, 111501).unwrap()),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
    };
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &video,
        0,
    );
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            episode: Some(111501),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_include_the_video_id_when_listing_playlist_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = Video {
        id: VideoId::new("rec1").unwrap(),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
    };
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            id: "rec1".to_string(),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_list_a_retrying_video_with_its_steps() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp())
    .mark_errored("HTTP Error 503", fixed_timestamp());
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            status: "RETRYING".to_string(),
            steps: VideoStepsResponse {
                download: StepResponse {
                    status: "RETRYING".to_string(),
                    failed_attempts: 1,
                    next_attempt_at: Some(fixed_timestamp() + Duration::minutes(10)),
                    failure: Some("HTTP Error 503".to_string()),
                },
                ..steps_with_download("PENDING")
            },
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_list_a_downloaded_video_with_a_failed_summary() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp())
    .mark_downloaded(Quality::High, "My Video.mp4", None, None, fixed_timestamp())
    .mark_subtitles_fetched("My Video.en.srt", fixed_timestamp())
    .mark_summary_failed(fixed_timestamp());
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            steps: VideoStepsResponse {
                subtitles: step("DONE"),
                summary: StepResponse {
                    failed_attempts: 11,
                    ..step("FAILED")
                },
                ..steps_with_download("DONE")
            },
            subtitle_language: Some("en".to_string()),
            ..downloaded_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_include_download_details_of_downloaded_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp())
    .mark_downloaded(
        Quality::High,
        "My Video.mp4",
        Some("My Video.jpg".to_string()),
        Some(223),
        fixed_timestamp(),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            status: "DOWNLOADED".to_string(),
            quality: Some("high".to_string()),
            filename: Some("My Video.mp4".to_string()),
            thumbnail_filename: Some("My Video.jpg".to_string()),
            steps: VideoStepsResponse {
                thumbnail: step("DONE"),
                ..steps_with_download("DONE")
            },
            duration_seconds: Some(223),
            synced_at: Some(fixed_timestamp()),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_include_the_sync_time_when_listing_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let synced_at = DateTime::<Utc>::from_timestamp(1_700_000_600, 0).unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp())
    .mark_downloaded(Quality::High, "My Video.mp4", None, None, synced_at);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            status: "DOWNLOADED".to_string(),
            steps: steps_with_download("DONE"),
            quality: Some("high".to_string()),
            filename: Some("My Video.mp4".to_string()),
            updated_at: synced_at,
            synced_at: Some(synced_at),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_include_the_metadata_when_listing_playlist_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_metadata_repository = Arc::new(SqliteVideoMetadataRepository::new(db.database()));
    let video_dir = tempfile::tempdir().unwrap();
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp())
    .mark_downloaded(Quality::High, "My Video.mp4", None, None, fixed_timestamp());
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    video_metadata_repository
        .save(
            &video.id,
            &video_metadata(),
            &EpisodeNumber::from_columns(2024, 10101).unwrap(),
            &video_dir.path().join("S2024E010101 - My Video.nfo"),
        )
        .unwrap();
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        video_metadata_repository,
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            status: "DOWNLOADED".to_string(),
            steps: steps_with_download("DONE"),
            quality: Some("high".to_string()),
            filename: Some("My Video.mp4".to_string()),
            synced_at: Some(fixed_timestamp()),
            published_at: Some(published_timestamp()),
            channel_name: Some("Some Channel".to_string()),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_include_the_chapters_when_listing_playlist_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .with_chapters(game_chapters(), fixed_timestamp());
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            chapters: game_chapter_responses(),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_report_absent_metadata_when_listing_a_video_without_it() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_metadata_repository = Arc::new(SqliteVideoMetadataRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        video_metadata_repository.clone(),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            published_at: None,
            channel_name: None,
            ..pending_video_response("vid1", "My Video")
        }])
    );
    assert_eq!(video_metadata_repository.find(&video.id).unwrap(), None);
}

#[tokio::test]
async fn it_should_list_playlist_videos_by_position() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    for (youtube_id, title, position) in [
        ("vid_third", "Third", 2),
        ("vid_first", "First", 0),
        ("vid_second", "Second", 1),
    ] {
        let video = new_video(
            YoutubeVideoId::new(youtube_id).unwrap(),
            title,
            fixed_timestamp(),
        );
        video_repository.insert(&video).unwrap();
        playlist_video_repository
            .save(&PlaylistVideo::create(
                PlaylistId::new("PL1").unwrap(),
                video.id.clone(),
                position,
                fixed_timestamp(),
            ))
            .unwrap();
    }
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![
            pending_video_response("vid_first", "First"),
            pending_video_response("vid_second", "Second"),
            pending_video_response("vid_third", "Third"),
        ])
    );
}

#[tokio::test]
async fn it_should_include_watch_state_when_listing_playlist_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    for (video, position) in [
        (
            new_video(
                YoutubeVideoId::new("vid_watched").unwrap(),
                "Watched",
                fixed_timestamp(),
            )
            .mark_watched(watched_timestamp(), WatchedVia::Manual),
            0,
        ),
        (
            Video {
                watch: WatchState {
                    position: PlaybackPosition::new(42).unwrap(),
                    ..WatchState::unwatched()
                },
                ..new_video(
                    YoutubeVideoId::new("vid_partly").unwrap(),
                    "Partly",
                    fixed_timestamp(),
                )
            },
            1,
        ),
    ] {
        video_repository.insert(&video).unwrap();
        playlist_video_repository
            .save(&PlaylistVideo::create(
                PlaylistId::new("PL1").unwrap(),
                video.id.clone(),
                position,
                fixed_timestamp(),
            ))
            .unwrap();
    }
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![
            VideoResponse {
                watched: true,
                ..pending_video_response("vid_watched", "Watched")
            },
            VideoResponse {
                position_seconds: 42,
                in_progress: true,
                ..pending_video_response("vid_partly", "Partly")
            },
        ])
    );
}

#[tokio::test]
async fn it_should_list_no_videos_for_an_empty_playlist() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(response, Ok(vec![]));
}

#[tokio::test]
async fn it_should_omit_excluded_videos_from_a_playlist() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let kept = new_video(
        YoutubeVideoId::new("vid_kept").unwrap(),
        "Kept",
        fixed_timestamp(),
    );
    let excluded = new_video(
        YoutubeVideoId::new("vid_excluded").unwrap(),
        "Excluded",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp())
    .mark_removed(fixed_timestamp());
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &kept,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &excluded,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid_kept", "Kept")])
    );
}

#[tokio::test]
async fn it_should_fail_if_playlist_not_found() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));

    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL404").await;

    assert_eq!(
        response,
        Err(ApiError::bad_request("playlist PL404 not found"))
    );
}

#[tokio::test]
async fn it_should_fail_if_invalid_playlist_id_provided() {
    let response = list_for_playlist(any_video_searcher(), "   ").await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "YouTube playlist ID must not be empty"
        ))
    );
}

#[tokio::test]
async fn it_should_list_channel_videos_by_recency() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    for (youtube_id, title, position) in [("vid_newest", "Newest", 0), ("vid_oldest", "Oldest", 1)]
    {
        let video = new_video(
            YoutubeVideoId::new(youtube_id).unwrap(),
            title,
            fixed_timestamp(),
        );
        save_channel_video(
            video_repository.as_ref(),
            channel_video_repository.as_ref(),
            "@somechannel",
            &video,
            position,
        );
    }
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![
            pending_video_response("vid_newest", "Newest"),
            pending_video_response("vid_oldest", "Oldest"),
        ])
    );
}

#[tokio::test]
async fn it_should_list_unchecked_chapters_as_empty() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let unchecked = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "Unchecked",
        fixed_timestamp(),
    );
    let without_chapters = new_video(
        YoutubeVideoId::new("vid2").unwrap(),
        "Without",
        fixed_timestamp(),
    )
    .with_chapters(vec![], fixed_timestamp());
    [&unchecked, &without_chapters]
        .into_iter()
        .enumerate()
        .for_each(|(position, video)| {
            save_channel_video(
                video_repository.as_ref(),
                channel_video_repository.as_ref(),
                "@somechannel",
                video,
                position as i64,
            )
        });
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![
            pending_video_response("vid1", "Unchecked"),
            pending_video_response("vid2", "Without"),
        ])
    );
}

#[tokio::test]
async fn it_should_include_the_metadata_when_listing_channel_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let video_metadata_repository = Arc::new(SqliteVideoMetadataRepository::new(db.database()));
    let video_dir = tempfile::tempdir().unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp())
    .mark_downloaded(Quality::High, "My Video.mp4", None, None, fixed_timestamp());
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &video,
        0,
    );
    video_metadata_repository
        .save(
            &video.id,
            &video_metadata(),
            &EpisodeNumber::from_columns(2024, 10101).unwrap(),
            &video_dir.path().join("S2024E010101 - My Video.nfo"),
        )
        .unwrap();
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        video_metadata_repository,
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            status: "DOWNLOADED".to_string(),
            steps: steps_with_download("DONE"),
            quality: Some("high".to_string()),
            filename: Some("My Video.mp4".to_string()),
            synced_at: Some(fixed_timestamp()),
            published_at: Some(published_timestamp()),
            channel_name: Some("Some Channel".to_string()),
            ..pending_video_response("vid1", "My Video")
        }])
    );
}

#[tokio::test]
async fn it_should_include_watch_state_when_listing_channel_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &new_video(
            YoutubeVideoId::new("vid_watched").unwrap(),
            "Watched",
            fixed_timestamp(),
        )
        .mark_watched(watched_timestamp(), WatchedVia::Manual),
        0,
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &Video {
            watch: WatchState {
                position: PlaybackPosition::new(42).unwrap(),
                ..WatchState::unwatched()
            },
            ..new_video(
                YoutubeVideoId::new("vid_partly").unwrap(),
                "Partly",
                fixed_timestamp(),
            )
        },
        1,
    );
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![
            VideoResponse {
                watched: true,
                ..pending_video_response("vid_watched", "Watched")
            },
            VideoResponse {
                position_seconds: 42,
                in_progress: true,
                ..pending_video_response("vid_partly", "Partly")
            },
        ])
    );
}

#[tokio::test]
async fn it_should_report_whether_listed_channel_videos_are_in_progress() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &forty_minute_video_at("vid_at_8m", "At 8m", 480),
        0,
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &forty_minute_video_at("vid_at_5m", "At 5m", 300),
        1,
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &forty_minute_video_at("vid_watched", "Watched", 0)
            .mark_watched(watched_timestamp(), WatchedVia::Manual),
        2,
    );
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![
            VideoResponse {
                duration_seconds: Some(2400),
                position_seconds: 480,
                in_progress: true,
                ..downloaded_video_response("vid_at_8m", "At 8m")
            },
            VideoResponse {
                duration_seconds: Some(2400),
                position_seconds: 300,
                ..downloaded_video_response("vid_at_5m", "At 5m")
            },
            VideoResponse {
                duration_seconds: Some(2400),
                watched: true,
                ..downloaded_video_response("vid_watched", "Watched")
            },
        ])
    );
}

#[tokio::test]
async fn it_should_report_an_old_started_video_in_progress_when_listing_channel_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let played_ten_days_ago = Video {
        watch: WatchState {
            last_played_at: Some(watched_timestamp() - chrono::Duration::days(10)),
            ..forty_minute_video_at("vid_old", "Old", 480).watch
        },
        ..forty_minute_video_at("vid_old", "Old", 480)
    };
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &played_ten_days_ago,
        0,
    );
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![VideoResponse {
            duration_seconds: Some(2400),
            position_seconds: 480,
            in_progress: true,
            ..downloaded_video_response("vid_old", "Old")
        }])
    );
}

#[tokio::test]
async fn it_should_list_no_videos_for_an_empty_channel() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(response, Ok(vec![]));
}

#[tokio::test]
async fn it_should_omit_excluded_videos_from_a_channel() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let kept = new_video(
        YoutubeVideoId::new("vid_kept").unwrap(),
        "Kept",
        fixed_timestamp(),
    );
    let excluded = new_video(
        YoutubeVideoId::new("vid_excluded").unwrap(),
        "Excluded",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp())
    .mark_removed(fixed_timestamp());
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &kept,
        0,
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &excluded,
        1,
    );
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid_kept", "Kept")])
    );
}

#[tokio::test]
async fn it_should_fail_if_channel_not_found() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));

    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@missing").await;

    assert_eq!(
        response,
        Err(ApiError::bad_request("channel @missing not found"))
    );
}

#[tokio::test]
async fn it_should_fail_if_invalid_handle_provided() {
    let response = list_for_channel(any_video_searcher(), "somechannel").await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Channel handle must start with \"@\" (got \"somechannel\")"
        ))
    );
}

#[tokio::test]
async fn it_should_list_a_downloaded_video_under_latest_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video_lasting("vid1", "Long", Some(3600), 100),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![HomeVideoResponse {
                duration_seconds: Some(3600),
                ..home_video_response("vid1", "Long", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_include_the_video_id_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &Video {
            id: VideoId::new("rec1").unwrap(),
            ..video_lasting("vid1", "Long", Some(3600), 100)
        },
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![HomeVideoResponse {
                id: "rec1".to_string(),
                duration_seconds: Some(3600),
                ..home_video_response("vid1", "Long", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_started_video_under_continue_watching_only_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video(
            "vid1",
            "Started",
            120,
            watched_timestamp() - Duration::days(1),
        ),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: vec![HomeVideoResponse {
                position_seconds: 120,
                in_progress: true,
                ..home_video_response("vid1", "Started", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_short_video_under_quick_watches_only_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video_lasting("vid1", "Short", Some(600), 100),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            quick_watches: vec![HomeVideoResponse {
                duration_seconds: Some(600),
                ..home_video_response("vid1", "Short", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_not_repeat_a_continue_watching_video_in_quick_watches_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video("vid1", "Started Short", 120, watched_timestamp()).lasting(Some(600)),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: vec![HomeVideoResponse {
                duration_seconds: Some(600),
                position_seconds: 120,
                in_progress: true,
                ..home_video_response("vid1", "Started Short", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_show_videos_left_out_of_a_full_section_further_down_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_numbered_started_playlist_videos(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        7,
    );
    (0..7).for_each(|i| {
        save_playlist_video(
            video_repository.as_ref(),
            playlist_video_repository.as_ref(),
            "PL1",
            &video_lasting(
                &format!("short{i}"),
                &format!("Short {i}"),
                Some(600),
                200 + i,
            ),
        )
    });
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            new_for_you: vec![],
            continue_watching: numbered_started_videos(0..3),
            categories: vec![],
            quick_watches: (1..7).rev().map(short_video_response).collect(),
            latest: [short_video_response(0)]
                .into_iter()
                .chain(numbered_started_videos(3..7))
                .collect(),
            listen: vec![],
            focus: vec![],
        })
    );
}

#[tokio::test]
async fn it_should_cap_latest_on_home_at_18() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_numbered_playlist_videos(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        20,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: numbered_latest_videos((2..20).rev()),
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_no_home_videos_if_nothing_downloaded() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));

    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(response, Ok(empty_home()));
}

#[tokio::test]
async fn it_should_list_videos_from_playlists_and_channels_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid_from_playlist", "From Playlist", None, 100),
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video(
            "vid_from_channel",
            "From Channel",
            Some("From Channel.jpg"),
            200,
        ),
        0,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![
                HomeVideoResponse {
                    thumbnail_filename: Some("From Channel.jpg".to_string()),
                    ..home_video_response("vid_from_channel", "From Channel", channel_source(None))
                },
                home_video_response("vid_from_playlist", "From Playlist", playlist_source()),
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_include_the_channel_source_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", Some("@somechannel.jpg")))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid1", "My Video", None, 100),
        0,
    );
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![home_video_response(
                "vid1",
                "My Video",
                HomeVideoSourceResponse {
                    kind: "channel".to_string(),
                    id: "@somechannel".to_string(),
                    name: "Some Channel".to_string(),
                    path: "creators/somechannel".to_string(),
                    avatar_filename: Some("@somechannel.jpg".to_string()),
                }
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_include_the_publish_date_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let video_metadata_repository = Arc::new(SqliteVideoMetadataRepository::new(db.database()));
    let video_dir = tempfile::tempdir().unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let published = downloaded_video("vid1", "Published", None, 200);
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &published,
        0,
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid2", "Unknown date", None, 100),
        1,
    );
    video_metadata_repository
        .save(
            &published.id,
            &video_metadata(),
            &EpisodeNumber::from_columns(2024, 10101).unwrap(),
            &video_dir.path().join("S2024E010101 - Published.nfo"),
        )
        .unwrap();
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        video_metadata_repository,
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![
                HomeVideoResponse {
                    published_at: Some(published_timestamp()),
                    ..home_video_response("vid1", "Published", channel_source(None))
                },
                home_video_response("vid2", "Unknown date", channel_source(None)),
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_home_video_with_its_category() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid1", "My Video", None, 100)
            .mark_watched(watched_timestamp(), WatchedVia::Manual),
        0,
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![in_categories(
                HomeVideoResponse {
                    watched: true,
                    ..home_video_response("vid1", "My Video", channel_source(None))
                },
                &[&chess]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_home_video_without_categories() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid1", "My Video", None, 100),
        0,
    );
    category_repository
        .insert(&named_category("Chess", &[]))
        .unwrap();
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![in_categories(
                home_video_response("vid1", "My Video", channel_source(None)),
                &[]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_order_home_video_categories_by_name() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid1", "My Video", None, 100)
            .mark_watched(watched_timestamp(), WatchedVia::Manual),
        0,
    );
    let streams = named_category("Streams", &[channel_member("@somechannel")]);
    let chess = named_category("chess", &[channel_member("@somechannel")]);
    category_repository.insert(&streams).unwrap();
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&streams, &chess]);
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![in_categories(
                HomeVideoResponse {
                    watched: true,
                    ..home_video_response("vid1", "My Video", channel_source(None))
                },
                &[&chess, &streams]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_include_categories_reached_through_another_source() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    playlist_repository
        .insert(&Playlist {
            exclude_from_home: true,
            ..playlist("PL1")
        })
        .unwrap();
    let shared = downloaded_video("vid_shared", "Shared", None, 100)
        .mark_watched(watched_timestamp(), WatchedVia::Manual);
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &shared,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &shared,
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    let highlights = named_category("Highlights", &[playlist_member("PL1")]);
    category_repository.insert(&chess).unwrap();
    category_repository.insert(&highlights).unwrap();
    // `shared` is one video held by both sources, so in both categories.
    categorize_source(&db, &channel_member("@somechannel"), &[&chess, &highlights]);
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![in_categories(
                HomeVideoResponse {
                    watched: true,
                    ..home_video_response("vid_shared", "Shared", channel_source(None))
                },
                &[&chess, &highlights]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_category_reached_by_two_members_once() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    playlist_repository
        .insert(&Playlist {
            exclude_from_home: true,
            ..playlist("PL1")
        })
        .unwrap();
    let shared = downloaded_video("vid_shared", "Shared", None, 100)
        .mark_watched(watched_timestamp(), WatchedVia::Manual);
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &shared,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &shared,
    );
    let chess = named_category(
        "Chess",
        &[channel_member("@somechannel"), playlist_member("PL1")],
    );
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    categorize_source(&db, &playlist_member("PL1"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![in_categories(
                HomeVideoResponse {
                    watched: true,
                    ..home_video_response("vid_shared", "Shared", channel_source(None))
                },
                &[&chess]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_include_the_playlist_source_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid1", "My Video", None, 100),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![home_video_response(
                "vid1",
                "My Video",
                HomeVideoSourceResponse {
                    kind: "playlist".to_string(),
                    id: "PL1".to_string(),
                    name: "My Playlist".to_string(),
                    path: "music".to_string(),
                    avatar_filename: None,
                }
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_include_whether_a_video_was_watched_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid1", "My Video", None, 100)
            .mark_watched(watched_timestamp(), WatchedVia::Manual),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![HomeVideoResponse {
                watched: true,
                ..home_video_response("vid1", "My Video", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_latest_video_once_per_source_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let shared = downloaded_video("vid_shared", "Shared", None, 100);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &shared,
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &shared,
        0,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![
                home_video_response("vid_shared", "Shared", channel_source(None)),
                home_video_response("vid_shared", "Shared", playlist_source()),
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_exclude_not_downloaded_videos_from_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video(
            "vid_redownloading",
            "Redownloading",
            120,
            watched_timestamp(),
        )
        .reset_for_redownload(watched_timestamp()),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &new_video(
            YoutubeVideoId::new("vid_pending").unwrap(),
            "Pending",
            fixed_timestamp(),
        ),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(response, Ok(empty_home()));
}

#[tokio::test]
async fn it_should_exclude_excluded_videos_from_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &new_video(
            YoutubeVideoId::new("vid_excluded").unwrap(),
            "Excluded",
            fixed_timestamp(),
        )
        .start_download(fixed_timestamp())
        .mark_removed(fixed_timestamp()),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(response, Ok(empty_home()));
}

#[tokio::test]
async fn it_should_leave_videos_of_a_playlist_excluded_from_home_out_of_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository
        .insert(&Playlist {
            exclude_from_home: true,
            ..playlist("PL1")
        })
        .unwrap();
    [
        started_video("started", "Started", 120, watched_timestamp()),
        video_lasting("short", "Short", Some(600), 100),
        video_lasting("long", "Long", Some(3600), 100),
    ]
    .iter()
    .for_each(|video| {
        save_playlist_video(
            video_repository.as_ref(),
            playlist_video_repository.as_ref(),
            "PL1",
            video,
        )
    });
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(response, Ok(empty_home()));
}

#[tokio::test]
async fn it_should_show_a_video_of_an_excluded_playlist_through_another_source_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    playlist_repository
        .insert(&Playlist {
            exclude_from_home: true,
            ..playlist("PL2")
        })
        .unwrap();
    let shared = downloaded_video("vid_shared", "Shared", None, 100);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &shared,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL2",
        &shared,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![home_video_response(
                "vid_shared",
                "Shared",
                playlist_source()
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_fill_home_with_shown_playlists_if_an_excluded_one_has_newer_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    playlist_repository
        .insert(&Playlist {
            exclude_from_home: true,
            ..playlist("PL2")
        })
        .unwrap();
    save_numbered_playlist_videos(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        20,
    );
    (0..20).for_each(|i| {
        save_playlist_video(
            video_repository.as_ref(),
            playlist_video_repository.as_ref(),
            "PL2",
            &downloaded_video(
                &format!("excluded{i}"),
                &format!("Excluded {i}"),
                None,
                1_000 + i,
            ),
        )
    });
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: numbered_latest_videos((2..20).rev()),
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_order_continue_watching_by_last_played_first_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video(
            "vid_earlier",
            "Played Earlier",
            120,
            watched_timestamp() - Duration::days(3),
        ),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video(
            "vid_latest",
            "Played Latest",
            120,
            watched_timestamp() - Duration::hours(1),
        ),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: vec![
                HomeVideoResponse {
                    position_seconds: 120,
                    in_progress: true,
                    ..home_video_response("vid_latest", "Played Latest", playlist_source())
                },
                HomeVideoResponse {
                    position_seconds: 120,
                    in_progress: true,
                    ..home_video_response("vid_earlier", "Played Earlier", playlist_source())
                },
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_continue_only_videos_played_within_5_days_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video(
            "vid_5_days_ago",
            "5 Days Ago",
            120,
            watched_timestamp() - Duration::days(5),
        ),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video(
            "vid_over_5_days_ago",
            "Over 5 Days Ago",
            120,
            watched_timestamp() - Duration::days(5) - Duration::seconds(1),
        ),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: vec![HomeVideoResponse {
                position_seconds: 120,
                in_progress: true,
                ..home_video_response("vid_5_days_ago", "5 Days Ago", playlist_source())
            }],
            latest: vec![HomeVideoResponse {
                position_seconds: 120,
                in_progress: true,
                ..home_video_response("vid_over_5_days_ago", "Over 5 Days Ago", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_continue_only_videos_started_past_30_seconds_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video("vid_at_30", "At 30s", 30, watched_timestamp()),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video("vid_at_31", "At 31s", 31, watched_timestamp()),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: vec![HomeVideoResponse {
                position_seconds: 31,
                in_progress: true,
                ..home_video_response("vid_at_31", "At 31s", playlist_source())
            }],
            latest: vec![HomeVideoResponse {
                position_seconds: 30,
                ..home_video_response("vid_at_30", "At 30s", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_continue_only_videos_started_past_20_percent_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video("vid_at_7m", "At 7m", 420, watched_timestamp()).lasting(Some(2400)),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video("vid_at_8m", "At 8m", 480, watched_timestamp()).lasting(Some(2400)),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: vec![HomeVideoResponse {
                duration_seconds: Some(2400),
                position_seconds: 480,
                in_progress: true,
                ..home_video_response("vid_at_8m", "At 8m", playlist_source())
            }],
            latest: vec![HomeVideoResponse {
                duration_seconds: Some(2400),
                position_seconds: 420,
                ..home_video_response("vid_at_7m", "At 7m", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_continue_a_long_video_played_for_10_minutes_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video("vid_long", "Long", 600, watched_timestamp()).lasting(Some(7200)),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: vec![HomeVideoResponse {
                duration_seconds: Some(7200),
                position_seconds: 600,
                in_progress: true,
                ..home_video_response("vid_long", "Long", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_not_continue_watched_or_never_played_videos_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let watched = started_video("vid_watched", "Watched", 120, watched_timestamp());
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &Video {
            watch: WatchState {
                watched_at: Some(watched_timestamp()),
                ..watched.watch
            },
            created_at: DateTime::<Utc>::from_timestamp(200, 0).unwrap(),
            ..watched
        },
    );
    let never_played = started_video("vid_never_played", "Never Played", 120, watched_timestamp());
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &Video {
            watch: WatchState {
                last_played_at: None,
                ..never_played.watch
            },
            ..never_played
        },
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![
                HomeVideoResponse {
                    watched: true,
                    position_seconds: 120,
                    ..home_video_response("vid_watched", "Watched", playlist_source())
                },
                HomeVideoResponse {
                    position_seconds: 120,
                    in_progress: true,
                    ..home_video_response("vid_never_played", "Never Played", playlist_source())
                },
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_continue_watching_video_once_from_the_channel_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &started_video("vid_shared", "Shared", 120, watched_timestamp()),
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &started_video(
            "vid_shared",
            "Shared",
            120,
            watched_timestamp() - Duration::hours(1),
        ),
        0,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: vec![HomeVideoResponse {
                position_seconds: 120,
                in_progress: true,
                ..home_video_response("vid_shared", "Shared", channel_source(None))
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_order_quick_watches_newest_first_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video_lasting("vid_older", "Older", Some(600), 100),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video_lasting("vid_newer", "Newer", Some(600), 200),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            quick_watches: vec![
                HomeVideoResponse {
                    duration_seconds: Some(600),
                    ..home_video_response("vid_newer", "Newer", playlist_source())
                },
                HomeVideoResponse {
                    duration_seconds: Some(600),
                    ..home_video_response("vid_older", "Older", playlist_source())
                },
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_only_videos_under_15_minutes_as_quick_watches_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video_lasting("vid_899", "Just Under", Some(899), 100),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video_lasting("vid_900", "Fifteen Minutes", Some(900), 100),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            quick_watches: vec![HomeVideoResponse {
                duration_seconds: Some(899),
                ..home_video_response("vid_899", "Just Under", playlist_source())
            }],
            latest: vec![HomeVideoResponse {
                duration_seconds: Some(900),
                ..home_video_response("vid_900", "Fifteen Minutes", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_not_list_videos_without_duration_as_quick_watches_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video_lasting("vid1", "Unknown Duration", None, 100),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![home_video_response(
                "vid1",
                "Unknown Duration",
                playlist_source()
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_not_list_watched_videos_as_quick_watches_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video_lasting("vid_watched", "Watched", Some(600), 100)
            .mark_watched(watched_timestamp(), WatchedVia::Manual),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![HomeVideoResponse {
                duration_seconds: Some(600),
                watched: true,
                ..home_video_response("vid_watched", "Watched", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_quick_watch_once_from_the_channel_on_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &video_lasting("vid_shared", "Shared", Some(600), 200),
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &video_lasting("vid_shared", "Shared", Some(600), 100),
        0,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            quick_watches: vec![HomeVideoResponse {
                duration_seconds: Some(600),
                ..home_video_response("vid_shared", "Shared", channel_source(None))
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_fail_to_search_if_text_too_short() {
    let response = search(any_video_searcher(), Some(" a ")).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Search text must be at least 2 characters"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_search_if_text_missing() {
    let response = search(any_video_searcher(), None).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Search text must be at least 2 characters (missing)"
        ))
    );
}

#[tokio::test]
async fn it_should_search_videos_by_title_ignoring_case() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid1", "Chess Tactics: Spot the Trigger", None, 100),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid2", "Endgame Skills", None, 200),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let responses = [
        search(video_searcher.clone(), Some("tactics")).await,
        search(video_searcher, Some("TACTICS")).await,
    ];

    let tactics = SearchVideosResponse {
        videos: vec![home_video_response(
            "vid1",
            "Chess Tactics: Spot the Trigger",
            playlist_source(),
        )],
    };
    assert_eq!(responses, [Ok(tactics.clone()), Ok(tactics)]);
}

#[tokio::test]
async fn it_should_not_fold_accents_when_searching_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid1", "Víctor Falcón explica", None, 100),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = search(video_searcher, Some("falcon")).await;

    assert_eq!(response, Ok(SearchVideosResponse { videos: vec![] }));
}

#[tokio::test]
async fn it_should_find_a_video_tracked_twice_once_through_its_channel() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid1", "Chess Tactics", None, 100),
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid1", "Chess Tactics", None, 200),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = search(video_searcher, Some("tactics")).await;

    assert_eq!(
        response,
        Ok(SearchVideosResponse {
            videos: vec![home_video_response(
                "vid1",
                "Chess Tactics",
                channel_source(None)
            )],
        })
    );
}

#[tokio::test]
async fn it_should_not_find_videos_not_downloaded() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "Chess Tactics",
            fixed_timestamp(),
        ),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = search(video_searcher, Some("tactics")).await;

    assert_eq!(response, Ok(SearchVideosResponse { videos: vec![] }));
}

#[tokio::test]
async fn it_should_find_videos_of_a_playlist_excluded_from_home() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository
        .insert(&Playlist {
            exclude_from_home: true,
            ..playlist("PL1")
        })
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid1", "Chess Tactics", None, 100),
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = search(video_searcher, Some("tactics")).await;

    assert_eq!(
        response,
        Ok(SearchVideosResponse {
            videos: vec![home_video_response(
                "vid1",
                "Chess Tactics",
                playlist_source()
            )],
        })
    );
}

#[tokio::test]
async fn it_should_find_the_20_most_recently_synced_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    (0..30).for_each(|index| {
        save_playlist_video(
            video_repository.as_ref(),
            playlist_video_repository.as_ref(),
            "PL1",
            &downloaded_video(
                &format!("vid{index}"),
                &format!("Tactics {index}"),
                None,
                index,
            ),
        );
    });
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    );

    let response = search(video_searcher, Some("tactics")).await;

    assert_eq!(
        response,
        Ok(SearchVideosResponse {
            videos: (10..30)
                .rev()
                .map(|index| {
                    home_video_response(
                        &format!("vid{index}"),
                        &format!("Tactics {index}"),
                        playlist_source(),
                    )
                })
                .collect(),
        })
    );
}

#[tokio::test]
async fn it_should_record_playback_progress() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = video_with_duration("vid1", Some(100));
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = progress_request(30);

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: false }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                position: PlaybackPosition::new(30).unwrap(),
                last_played_at: Some(watched_timestamp()),
                ..video.watch
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_record_progress_on_every_copy_keeping_their_download_fields() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let downloaded = video_with_duration("vid1", Some(100));
    let downloading = Video {
        id: VideoId::new("rec-vid1-copy").unwrap(),
        episode_number: Some(EpisodeNumber::from_columns(2023, 111401).unwrap()),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
        .start_download(fixed_timestamp())
    };
    video_repository.insert(&downloaded).unwrap();
    video_repository.insert(&downloading).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );

    let response =
        record_progress(video_watch_state_updater, "rec-vid1", progress_request(30)).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: false }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![
            Video {
                version: 1,
                watch: WatchState {
                    position: PlaybackPosition::new(30).unwrap(),
                    last_played_at: Some(watched_timestamp()),
                    ..downloaded.watch
                },
                ..downloaded
            },
            Video {
                version: 1,
                watch: WatchState {
                    position: PlaybackPosition::new(30).unwrap(),
                    last_played_at: Some(watched_timestamp()),
                    ..downloading.watch
                },
                ..downloading
            },
        ]
    );
}

#[tokio::test]
async fn it_should_respond_watched_when_progress_reaches_the_watched_threshold() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = video_with_duration("vid1", Some(100));
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = progress_request(95);

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                watched_via: Some(WatchedVia::Playback),
                watched_at: Some(watched_timestamp()),
                last_played_at: Some(watched_timestamp()),
                ..video.watch
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_mark_the_video_watched_at_90_percent() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = Video {
        watch: WatchState {
            position: PlaybackPosition::new(60).unwrap(),
            ..WatchState::unwatched()
        },
        ..video_with_duration("vid1", Some(100))
    };
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = progress_request(90);

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                watched_via: Some(WatchedVia::Playback),
                watched_at: Some(watched_timestamp()),
                position: PlaybackPosition::start(),
                last_played_at: Some(watched_timestamp())
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_use_the_reported_duration_if_none_is_recorded() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = video_with_duration("vid1", None);
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = RecordProgressRequest {
        duration_seconds: Some(100),
        ..progress_request(95)
    };

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                watched_via: Some(WatchedVia::Playback),
                watched_at: Some(watched_timestamp()),
                last_played_at: Some(watched_timestamp()),
                ..video.watch
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_only_record_the_position_if_duration_is_unknown() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = video_with_duration("vid1", None);
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = progress_request(500);

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: false }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                position: PlaybackPosition::new(500).unwrap(),
                last_played_at: Some(watched_timestamp()),
                ..video.watch
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_save_a_position_under_the_started_threshold() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = video_with_duration("vid1", Some(2400));
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = progress_request(300);

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: false }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                watched_via: None,
                watched_at: None,
                position: PlaybackPosition::new(300).unwrap(),
                last_played_at: Some(watched_timestamp())
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_keep_a_watched_video_watched_early_in_a_rewatch() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video =
        video_with_duration("vid1", Some(2400)).mark_watched(fixed_timestamp(), WatchedVia::Manual);
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = RecordProgressRequest {
        was_watched: Some(true),
        ..progress_request(420)
    };

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                last_played_at: Some(watched_timestamp()),
                ..video.watch
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_mark_a_watched_video_unwatched_once_a_rewatch_counts_as_started() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video =
        video_with_duration("vid1", Some(2400)).mark_watched(fixed_timestamp(), WatchedVia::Manual);
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = RecordProgressRequest {
        was_watched: Some(true),
        ..progress_request(600)
    };

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: false }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                watched_via: None,
                watched_at: None,
                position: PlaybackPosition::new(600).unwrap(),
                last_played_at: Some(watched_timestamp())
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_keep_a_watched_video_watched_when_playing_on_past_90_percent() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video =
        video_with_duration("vid1", Some(100)).mark_watched(fixed_timestamp(), WatchedVia::Manual);
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = RecordProgressRequest {
        was_watched: Some(true),
        ..progress_request(95)
    };

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                last_played_at: Some(watched_timestamp()),
                ..video.watch
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_keep_a_watched_video_watched_when_a_rewatch_reaches_90_percent() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video =
        video_with_duration("vid1", Some(100)).mark_watched(fixed_timestamp(), WatchedVia::Manual);
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = RecordProgressRequest {
        was_watched: Some(true),
        ..progress_request(90)
    };

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                last_played_at: Some(watched_timestamp()),
                ..video.watch
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_record_the_last_played_time_on_every_copy() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let playlist_repository = SqlitePlaylistRepository::new(db.database());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let channel_copy = video_with_duration("vid1", Some(100));
    let playlist_copy = Video {
        id: VideoId::new("rec-vid1-playlist").unwrap(),
        ..video_with_duration("vid1", Some(100))
    };
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &channel_copy,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &playlist_copy,
    );
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        channel_repository,
        channel_video_repository,
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = progress_request(40);

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: false }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![
            Video {
                version: 1,
                watch: WatchState {
                    position: PlaybackPosition::new(40).unwrap(),
                    last_played_at: Some(watched_timestamp()),
                    ..channel_copy.watch
                },
                ..channel_copy
            },
            Video {
                version: 1,
                watch: WatchState {
                    position: PlaybackPosition::new(40).unwrap(),
                    last_played_at: Some(watched_timestamp()),
                    ..playlist_copy.watch
                },
                ..playlist_copy
            },
        ]
    );
}

#[tokio::test]
async fn it_should_record_the_last_played_time_even_if_the_watch_state_is_unchanged() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video =
        video_with_duration("vid1", Some(100)).mark_watched(fixed_timestamp(), WatchedVia::Manual);
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = RecordProgressRequest {
        was_watched: Some(true),
        ..progress_request(10)
    };

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                last_played_at: Some(watched_timestamp()),
                ..video.watch
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_ignore_a_stale_progress_report_on_a_video_marked_watched() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video =
        video_with_duration("vid1", Some(100)).mark_watched(fixed_timestamp(), WatchedVia::Manual);
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = RecordProgressRequest {
        was_watched: Some(false),
        ..progress_request(40)
    };

    let response = record_progress(video_watch_state_updater, "rec-vid1", request).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_fail_to_record_progress_of_an_unknown_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = video_with_duration("vid1", Some(100));
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );
    let request = progress_request(30);

    let response = record_progress(video_watch_state_updater, "x", request).await;

    assert_eq!(response, Err(ApiError::bad_request("video x not found")));
    assert_eq!(video_repository.list().unwrap(), vec![video]);
}

#[tokio::test]
async fn it_should_fail_to_record_progress_if_position_missing() {
    let request = RecordProgressRequest {
        position_seconds: None,
        ..progress_request(30)
    };

    let response = record_progress(any_video_watch_state_updater(), "vid1", request).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Playback position must not be negative (missing)"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_record_progress_if_was_watched_missing() {
    let request = RecordProgressRequest {
        was_watched: None,
        ..progress_request(30)
    };

    let response = record_progress(any_video_watch_state_updater(), "vid1", request).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Whether the video was watched must be stated (missing)"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_record_progress_if_invalid_position_provided() {
    let request = progress_request(-1);

    let response = record_progress(any_video_watch_state_updater(), "vid1", request).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Playback position must not be negative (got -1)"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_record_progress_if_invalid_duration_provided() {
    let request = RecordProgressRequest {
        duration_seconds: Some(0),
        ..progress_request(30)
    };

    let response = record_progress(any_video_watch_state_updater(), "vid1", request).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Video duration must be positive (got 0)"
        ))
    );
}

#[tokio::test]
async fn it_should_mark_a_video_watched() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = Video {
        watch: WatchState {
            position: PlaybackPosition::new(40).unwrap(),
            ..WatchState::unwatched()
        },
        ..video_with_duration("vid1", Some(100))
    };
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );

    let response = mark_watched(video_watch_state_updater, "rec-vid1").await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                watched_via: Some(WatchedVia::Manual),
                watched_at: Some(watched_timestamp()),
                position: PlaybackPosition::start(),
                ..video.watch
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_mark_every_copy_of_a_video_watched() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let playlist_repository = SqlitePlaylistRepository::new(db.database());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let channel_copy = video_with_duration("vid1", Some(100));
    let playlist_copy = Video {
        id: VideoId::new("rec-vid1-playlist").unwrap(),
        ..video_with_duration("vid1", Some(100))
    };
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &channel_copy,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &playlist_copy,
    );
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        channel_repository,
        channel_video_repository,
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );

    let response = mark_watched(video_watch_state_updater, "rec-vid1").await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![
            Video {
                version: 1,
                watch: WatchState {
                    watched_via: Some(WatchedVia::Manual),
                    watched_at: Some(watched_timestamp()),
                    ..channel_copy.watch
                },
                ..channel_copy
            },
            Video {
                version: 1,
                watch: WatchState {
                    watched_via: Some(WatchedVia::Manual),
                    watched_at: Some(watched_timestamp()),
                    ..playlist_copy.watch
                },
                ..playlist_copy
            },
        ]
    );
}

#[tokio::test]
async fn it_should_not_change_the_last_played_time_when_marking_a_video_watched() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = started_video("vid1", "My Video", 40, fixed_timestamp());
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );

    let response = mark_watched(video_watch_state_updater, "rec-vid1").await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            watch: WatchState {
                watched_via: Some(WatchedVia::Manual),
                watched_at: Some(watched_timestamp()),
                position: PlaybackPosition::start(),
                last_played_at: Some(fixed_timestamp())
            },
            ..video
        }]
    );
}

#[tokio::test]
async fn it_should_leave_an_already_watched_video_unchanged_when_marking_it_watched() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video =
        video_with_duration("vid1", Some(100)).mark_watched(fixed_timestamp(), WatchedVia::Manual);
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );

    let response = mark_watched(video_watch_state_updater, "rec-vid1").await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(video_repository.list().unwrap(), vec![video]);
}

#[tokio::test]
async fn it_should_fail_to_mark_watched_a_video_not_downloaded() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );

    let response = mark_watched(video_watch_state_updater, "rec-vid1").await;

    assert_eq!(
        response,
        Err(ApiError::bad_request("video rec-vid1 is not downloaded"))
    );
    assert_eq!(video_repository.list().unwrap(), vec![video]);
}

#[tokio::test]
async fn it_should_fail_to_mark_watched_an_unknown_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = video_with_duration("vid1", Some(100));
    video_repository.insert(&video).unwrap();
    let video_watch_state_updater = VideoWatchStateUpdater::new(
        video_repository.clone(),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        video_play_recorder(db.database(), watched_timestamp()),
    );

    let response = mark_watched(video_watch_state_updater, "x").await;

    assert_eq!(response, Err(ApiError::bad_request("video x not found")));
    assert_eq!(video_repository.list().unwrap(), vec![video]);
}

#[tokio::test]
async fn it_should_fail_to_mark_watched_if_invalid_video_id_provided() {
    let response = mark_watched(any_video_watch_state_updater(), "").await;

    assert_eq!(
        response,
        Err(ApiError::bad_request("Video ID must not be empty"))
    );
}

#[tokio::test]
async fn it_should_serve_a_playlist_videos_subtitles_as_web_vtt() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &video_with_subtitles("vid1"),
    );
    let video_file_repository = FakeVideoFileRepository::default()
        .with_file(format!("{VIDEOS_ROOT}/music/{SUBTITLE_FILENAME}"), SRT);
    let subtitle_reader = subtitle_reader(&db, video_file_repository);

    let response = subtitles(subtitle_reader, "rec-vid1").await;

    assert_eq!(response, Ok(vtt_body(VTT)));
}

#[tokio::test]
async fn it_should_serve_a_channel_videos_subtitles_as_web_vtt() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &video_with_subtitles("vid1"),
        0,
    );
    let video_file_repository = FakeVideoFileRepository::default().with_file(
        format!("{VIDEOS_ROOT}/creators/somechannel/{SUBTITLE_FILENAME}"),
        SRT,
    );
    let subtitle_reader = subtitle_reader(&db, video_file_repository);

    let response = subtitles(subtitle_reader, "rec-vid1").await;

    assert_eq!(response, Ok(vtt_body(VTT)));
}

#[tokio::test]
async fn it_should_serve_the_subtitles_of_the_requested_copy() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &Video {
            id: VideoId::new("playlist-copy").unwrap(),
            ..downloaded_video("vid1", "My Video", None, 1_700_000_000)
        },
    );
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &Video {
            id: VideoId::new("channel-copy").unwrap(),
            ..video_with_subtitles("vid1")
        },
        0,
    );
    let video_file_repository = FakeVideoFileRepository::default().with_file(
        format!("{VIDEOS_ROOT}/creators/somechannel/{SUBTITLE_FILENAME}"),
        SRT,
    );
    let subtitle_reader = subtitle_reader(&db, video_file_repository);

    let response = subtitles(subtitle_reader, "channel-copy").await;

    assert_eq!(response, Ok(vtt_body(VTT)));
}

#[tokio::test]
async fn it_should_fail_to_serve_subtitles_if_not_fetched() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &downloaded_video("vid1", "My Video", None, 1_700_000_000),
    );
    let video_file_repository = FakeVideoFileRepository::default()
        .with_file(format!("{VIDEOS_ROOT}/music/{SUBTITLE_FILENAME}"), SRT);
    let subtitle_reader = subtitle_reader(&db, video_file_repository);

    let response = subtitles(subtitle_reader, "rec-vid1").await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "video rec-vid1 has no subtitles"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_serve_subtitles_if_file_missing() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &video_with_subtitles("vid1"),
    );
    let subtitle_reader = subtitle_reader(&db, FakeVideoFileRepository::default());

    let response = subtitles(subtitle_reader, "rec-vid1").await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "video rec-vid1 has no subtitles"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_serve_subtitles_if_video_not_found() {
    let db = TestDatabase::new();
    let subtitle_reader = subtitle_reader(&db, FakeVideoFileRepository::default());

    let response = subtitles(subtitle_reader, "rec-vid1").await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "video rec-vid1 not found"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_serve_subtitles_if_source_not_found() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &video_with_subtitles("vid1"),
    );
    let video_file_repository = FakeVideoFileRepository::default()
        .with_file(format!("{VIDEOS_ROOT}/music/{SUBTITLE_FILENAME}"), SRT);
    let subtitle_reader = subtitle_reader(&db, video_file_repository);

    let response = subtitles(subtitle_reader, "rec-vid1").await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "video rec-vid1 not found"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_serve_subtitles_if_invalid_video_id_provided() {
    let response = subtitles(any_subtitle_reader(), "").await;

    assert_eq!(
        response,
        Err(ApiError::bad_request("Video ID must not be empty"))
    );
}

#[tokio::test]
async fn it_should_include_the_subtitle_language_when_listing_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    [
        video_with_subtitles("vid1"),
        downloaded_video("vid2", "Other Video", None, 1_700_000_000),
    ]
    .iter()
    .zip(0..)
    .for_each(|(video, position)| {
        video_repository.insert(video).unwrap();
        playlist_video_repository
            .save(&PlaylistVideo::create(
                PlaylistId::new("PL1").unwrap(),
                video.id.clone(),
                position,
                fixed_timestamp(),
            ))
            .unwrap();
    });
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![
            VideoResponse {
                subtitle_language: Some("en".to_string()),
                steps: VideoStepsResponse {
                    subtitles: step("DONE"),
                    ..steps_with_download("DONE")
                },
                ..downloaded_video_response("vid1", "My Video")
            },
            downloaded_video_response("vid2", "Other Video"),
        ])
    );
}

#[tokio::test]
async fn it_should_list_a_category_section_with_its_pending_videos_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    let channel_repository = SqliteChannelRepository::new(db.database());
    let category_repository = SqliteCategoryRepository::new(db.database());
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &downloaded_video("vid1", "Older", None, 100),
        0,
    );
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &downloaded_video("vid2", "Newer", None, 200),
        1,
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![category_section_response(
                &chess,
                vec![
                    in_categories(
                        home_video_response("vid2", "Newer", channel_source(None)),
                        &[&chess]
                    ),
                    in_categories(
                        home_video_response("vid1", "Older", channel_source(None)),
                        &[&chess]
                    ),
                ]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_no_category_sections_if_nothing_pending_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    let channel_repository = SqliteChannelRepository::new(db.database());
    let category_repository = SqliteCategoryRepository::new(db.database());
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &downloaded_video("vid1", "Seen", None, 100)
            .mark_watched(watched_timestamp(), WatchedVia::Manual),
        0,
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![in_categories(
                HomeVideoResponse {
                    watched: true,
                    ..home_video_response("vid1", "Seen", channel_source(None))
                },
                &[&chess]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_cap_a_category_section_at_6_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    let channel_repository = SqliteChannelRepository::new(db.database());
    let category_repository = SqliteCategoryRepository::new(db.database());
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    (0..10).for_each(|i| {
        save_channel_video(
            &video_repository,
            &channel_video_repository,
            "@somechannel",
            &downloaded_video(&format!("vid{i}"), &format!("Video {i}"), None, i),
            i,
        )
    });
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    let chess_card = |i: i64| {
        in_categories(
            home_video_response(
                &format!("vid{i}"),
                &format!("Video {i}"),
                channel_source(None),
            ),
            &[&chess],
        )
    };
    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![category_section_response(
                &chess,
                (4..10).rev().map(chess_card).collect()
            )],
            latest: (0..4).rev().map(chess_card).collect(),
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_category_section_video_once_from_the_channel_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    let playlist_repository = SqlitePlaylistRepository::new(db.database());
    let channel_repository = SqliteChannelRepository::new(db.database());
    let category_repository = SqliteCategoryRepository::new(db.database());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &downloaded_video("vid_shared", "Shared", None, 200),
    );
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &downloaded_video("vid_shared", "Shared", None, 100),
        0,
    );
    let chess = named_category(
        "Chess",
        &[channel_member("@somechannel"), playlist_member("PL1")],
    );
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    categorize_source(&db, &playlist_member("PL1"), &[&chess]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![category_section_response(
                &chess,
                vec![in_categories(
                    home_video_response("vid_shared", "Shared", channel_source(None)),
                    &[&chess]
                )]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_not_repeat_a_continue_watching_video_in_category_sections_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    let channel_repository = SqliteChannelRepository::new(db.database());
    let category_repository = SqliteCategoryRepository::new(db.database());
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &started_video(
            "vid1",
            "Started",
            120,
            watched_timestamp() - Duration::days(1),
        ),
        0,
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: vec![in_categories(
                HomeVideoResponse {
                    position_seconds: 120,
                    in_progress: true,
                    ..home_video_response("vid1", "Started", channel_source(None))
                },
                &[&chess]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_not_repeat_a_category_section_video_in_quick_watches_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    let channel_repository = SqliteChannelRepository::new(db.database());
    let category_repository = SqliteCategoryRepository::new(db.database());
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &video_lasting("vid1", "Short", Some(600), 100),
        0,
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![category_section_response(
                &chess,
                vec![in_categories(
                    HomeVideoResponse {
                        duration_seconds: Some(600),
                        ..home_video_response("vid1", "Short", channel_source(None))
                    },
                    &[&chess]
                )]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_not_repeat_a_category_section_video_in_latest_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    let playlist_repository = SqlitePlaylistRepository::new(db.database());
    let channel_repository = SqliteChannelRepository::new(db.database());
    let category_repository = SqliteCategoryRepository::new(db.database());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &downloaded_video("vid1", "Chess Video", None, 100),
        0,
    );
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &downloaded_video("vid2", "Other Video", None, 200),
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![category_section_response(
                &chess,
                vec![in_categories(
                    home_video_response("vid1", "Chess Video", channel_source(None)),
                    &[&chess]
                )]
            )],
            latest: vec![home_video_response(
                "vid2",
                "Other Video",
                playlist_source()
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_rank_category_sections_by_pending_videos_on_home() {
    let db = TestDatabase::new();
    let chess = save_category_channel(&db, "Chess", "@chess", 0..4);
    let science = save_category_channel(&db, "Science", "@science", 10..19);
    let streams = save_category_channel(&db, "Streams", "@streams", 30..31);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![
                category_section_of(&science, "@science", (13..19).rev()),
                category_section_of(&chess, "@chess", (0..4).rev()),
                category_section_of(&streams, "@streams", 30..31),
            ],
            latest: (10..13)
                .rev()
                .map(|i| category_card(&science, "@science", i))
                .collect(),
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_count_every_pending_video_when_ranking_category_sections_on_home() {
    let db = TestDatabase::new();
    let chess = save_category_channel(&db, "Chess", "@chess", 0..7);
    let science = save_category_channel(&db, "Science", "@science", 10..18);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![
                category_section_of(&science, "@science", (12..18).rev()),
                category_section_of(&chess, "@chess", (1..7).rev()),
            ],
            latest: vec![
                category_card(&science, "@science", 11),
                category_card(&science, "@science", 10),
                category_card(&chess, "@chess", 0),
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_not_count_continue_watching_videos_when_ranking_category_sections_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@chess", None))
        .unwrap();
    (0..3).for_each(|i| {
        save_channel_video(
            &video_repository,
            &channel_video_repository,
            "@chess",
            &downloaded_video(&format!("@chess{i}"), &format!("Chess {i}"), None, i),
            i,
        )
    });
    (3..5).for_each(|i| {
        save_channel_video(
            &video_repository,
            &channel_video_repository,
            "@chess",
            &started_video(
                &format!("@chess{i}"),
                &format!("Chess {i}"),
                120,
                watched_timestamp() - Duration::hours(i),
            ),
            i,
        )
    });
    let chess = named_category("Chess", &[channel_member("@chess")]);
    SqliteCategoryRepository::new(db.database())
        .insert(&chess)
        .unwrap();
    categorize_source(&db, &channel_member("@chess"), &[&chess]);
    let science = save_category_channel(&db, "Science", "@science", 10..14);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            continue_watching: (3..5)
                .map(|i| HomeVideoResponse {
                    position_seconds: 120,
                    in_progress: true,
                    ..category_card(&chess, "@chess", i)
                })
                .collect(),
            categories: vec![
                category_section_of(&science, "@science", (10..14).rev()),
                category_section_of(&chess, "@chess", (0..3).rev()),
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_break_category_section_ties_by_name_on_home() {
    let db = TestDatabase::new();
    let chess = save_category_channel(&db, "chess", "@chess", 0..3);
    let astronomy = save_category_channel(&db, "Astronomy", "@astronomy", 10..13);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![
                category_section_of(&astronomy, "@astronomy", (10..13).rev()),
                category_section_of(&chess, "@chess", (0..3).rev()),
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_cap_category_sections_at_3_on_home() {
    let db = TestDatabase::new();
    let art = save_category_channel(&db, "Art", "@art", 0..5);
    let biology = save_category_channel(&db, "Biology", "@biology", 10..14);
    let chess = save_category_channel(&db, "Chess", "@chess", 20..23);
    let drama = save_category_channel(&db, "Drama", "@drama", 30..32);
    let economy = save_category_channel(&db, "Economy", "@economy", 40..41);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![
                category_section_of(&art, "@art", (0..5).rev()),
                category_section_of(&biology, "@biology", (10..14).rev()),
                category_section_of(&chess, "@chess", (20..23).rev()),
            ],
            latest: vec![
                category_card(&economy, "@economy", 40),
                category_card(&drama, "@drama", 31),
                category_card(&drama, "@drama", 30),
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_a_video_in_two_categories_in_the_first_section_only_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    let channel_repository = SqliteChannelRepository::new(db.database());
    let category_repository = SqliteCategoryRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    channel_repository.insert(&channel("@chess", None)).unwrap();
    channel_repository
        .insert(&channel("@science", None))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &downloaded_video("vid_shared", "Shared", None, 50),
    );
    (0..2).for_each(|i| {
        save_channel_video(
            &video_repository,
            &channel_video_repository,
            "@chess",
            &downloaded_video(&format!("@chess{i}"), &format!("Chess {i}"), None, i),
            i,
        )
    });
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@science",
        &downloaded_video("@science10", "Science 10", None, 10),
        0,
    );
    let chess = named_category("Chess", &[channel_member("@chess"), playlist_member("PL1")]);
    let science = named_category(
        "Science",
        &[channel_member("@science"), playlist_member("PL1")],
    );
    category_repository.insert(&chess).unwrap();
    category_repository.insert(&science).unwrap();
    categorize_source(&db, &channel_member("@chess"), &[&chess]);
    categorize_source(&db, &channel_member("@science"), &[&science]);
    categorize_source(&db, &playlist_member("PL1"), &[&chess, &science]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![
                category_section_response(
                    &chess,
                    vec![
                        in_categories(
                            home_video_response("vid_shared", "Shared", playlist_source()),
                            &[&chess, &science]
                        ),
                        category_card(&chess, "@chess", 1),
                        category_card(&chess, "@chess", 0),
                    ]
                ),
                category_section_of(&science, "@science", 10..11),
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_skip_a_category_emptied_by_earlier_sections_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    let category_repository = SqliteCategoryRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@chess", None))
        .unwrap();
    (50..53).for_each(|i| {
        save_playlist_video(
            &video_repository,
            &playlist_video_repository,
            "PL1",
            &downloaded_video(&format!("shared{i}"), &format!("Shared {i}"), None, i),
        )
    });
    (0..2).for_each(|i| {
        save_channel_video(
            &video_repository,
            &channel_video_repository,
            "@chess",
            &downloaded_video(&format!("@chess{i}"), &format!("Chess {i}"), None, i),
            i,
        )
    });
    let chess = named_category("Chess", &[channel_member("@chess"), playlist_member("PL1")]);
    let science = named_category("Science", &[playlist_member("PL1")]);
    category_repository.insert(&chess).unwrap();
    category_repository.insert(&science).unwrap();
    categorize_source(&db, &channel_member("@chess"), &[&chess]);
    categorize_source(&db, &playlist_member("PL1"), &[&chess, &science]);
    let streams = save_category_channel(&db, "Streams", "@streams", 20..22);
    let drama = save_category_channel(&db, "Drama", "@drama", 30..31);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    let shared_card = |i: i64| {
        in_categories(
            home_video_response(
                &format!("shared{i}"),
                &format!("Shared {i}"),
                playlist_source(),
            ),
            &[&chess, &science],
        )
    };
    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![
                category_section_response(
                    &chess,
                    (50..53)
                        .rev()
                        .map(shared_card)
                        .chain((0..2).rev().map(|i| category_card(&chess, "@chess", i)))
                        .collect()
                ),
                category_section_of(&streams, "@streams", (20..22).rev()),
                category_section_of(&drama, "@drama", 30..31),
            ],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_leave_videos_of_a_playlist_excluded_from_home_out_of_category_sections_on_home()
{
    let db = TestDatabase::new();
    SqlitePlaylistRepository::new(db.database())
        .insert(&Playlist {
            exclude_from_home: true,
            ..playlist("PL1")
        })
        .unwrap();
    save_playlist_video(
        &SqliteVideoRepository::new(db.database()),
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &downloaded_video("vid1", "Highlight", None, 100),
    );
    let highlights = named_category("Highlights", &[playlist_member("PL1")]);
    SqliteCategoryRepository::new(db.database())
        .insert(&highlights)
        .unwrap();
    categorize_source(&db, &playlist_member("PL1"), &[&highlights]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(response, Ok(empty_home()));
}

#[tokio::test]
async fn it_should_show_a_category_video_through_a_source_shown_on_home() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&Playlist {
            exclude_from_home: true,
            ..playlist("PL1")
        })
        .unwrap();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &downloaded_video("vid_shared", "Shared", None, 100),
    );
    save_channel_video(
        &video_repository,
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &downloaded_video("vid_shared", "Shared", None, 100),
        0,
    );
    let highlights = named_category("Highlights", &[playlist_member("PL1")]);
    SqliteCategoryRepository::new(db.database())
        .insert(&highlights)
        .unwrap();
    categorize_source(&db, &playlist_member("PL1"), &[&highlights]);
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            categories: vec![category_section_response(
                &highlights,
                vec![in_categories(
                    home_video_response("vid_shared", "Shared", channel_source(None)),
                    &[&highlights]
                )]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_videos_for_a_category() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", Some("avatar.jpg")))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid1", "Oldest", None, 10),
        1,
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid3", "Newest", Some("vid3.jpg"), 30),
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid2", "Middle", None, 20),
    );
    let chess = category_with_members(&[channel_member("@somechannel"), playlist_member("PL1")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    categorize_source(&db, &playlist_member("PL1"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![
            CategoryVideoResponse {
                thumbnail_filename: Some("vid3.jpg".to_string()),
                steps: VideoStepsResponse {
                    thumbnail: step("DONE"),
                    ..steps_with_download("DONE")
                },
                ..category_video_in(
                    category_video_response(
                        "vid3",
                        "Newest",
                        30,
                        channel_source(Some("avatar.jpg"))
                    ),
                    &[&chess]
                )
            },
            category_video_in(
                category_video_response("vid2", "Middle", 20, playlist_source()),
                &[&chess]
            ),
            category_video_in(
                category_video_response("vid1", "Oldest", 10, channel_source(Some("avatar.jpg"))),
                &[&chess]
            ),
        ])
    );
}

#[tokio::test]
async fn it_should_list_category_videos_with_their_categories() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let shared = downloaded_video("vid_shared", "Shared", None, 100);
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &shared,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &shared,
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    let streams = named_category("Streams", &[playlist_member("PL1")]);
    category_repository.insert(&chess).unwrap();
    category_repository.insert(&streams).unwrap();
    // `shared` is one video held by both sources, so in both categories.
    categorize_source(&db, &channel_member("@somechannel"), &[&chess, &streams]);
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![category_video_in(
            category_video_response("vid_shared", "Shared", 100, channel_source(None)),
            &[&chess, &streams]
        )])
    );
}

#[tokio::test]
async fn it_should_list_a_shared_video_once_from_the_channel() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid_shared", "Shared", None, 20),
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid_shared", "Shared", None, 10),
        0,
    );
    let chess = category_with_members(&[playlist_member("PL1"), channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &playlist_member("PL1"), &[&chess]);
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![category_video_in(
            category_video_response("vid_shared", "Shared", 10, channel_source(None)),
            &[&chess]
        )])
    );
}

#[tokio::test]
async fn it_should_list_a_shared_video_once_from_the_first_member() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    playlist_repository.insert(&playlist("PL2")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid_shared", "Shared", None, 10),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL2",
        &downloaded_video("vid_shared", "Shared", None, 20),
    );
    let chess = category_with_members(&[playlist_member("PL2"), playlist_member("PL1")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &playlist_member("PL1"), &[&chess]);
    categorize_source(&db, &playlist_member("PL2"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![category_video_in(
            category_video_response(
                "vid_shared",
                "Shared",
                20,
                HomeVideoSourceResponse {
                    id: "PL2".to_string(),
                    ..playlist_source()
                }
            ),
            &[&chess]
        )])
    );
}

#[tokio::test]
async fn it_should_list_a_shared_video_once_from_a_member_before_a_former_member() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid_shared", "Shared", None, 10),
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid_shared", "Shared", None, 20),
    );
    // The channel's videos still hold the category it no longer has as a
    // member, as after a members change that failed halfway.
    let chess = category_with_members(&[playlist_member("PL1")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    categorize_source(&db, &playlist_member("PL1"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![category_video_in(
            category_video_response("vid_shared", "Shared", 20, playlist_source()),
            &[&chess]
        )])
    );
}

#[tokio::test]
async fn it_should_list_the_videos_of_former_members_from_their_own_source() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid_channel", "From channel", None, 20),
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid_playlist", "From playlist", None, 10),
    );
    // Neither source is a member anymore, but their videos still hold the
    // category, as after a members change that failed halfway.
    let chess = category_with_members(&[]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    categorize_source(&db, &playlist_member("PL1"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![
            category_video_in(
                category_video_response("vid_channel", "From channel", 20, channel_source(None)),
                &[&chess]
            ),
            category_video_in(
                category_video_response("vid_playlist", "From playlist", 10, playlist_source()),
                &[&chess]
            ),
        ])
    );
}

#[tokio::test]
async fn it_should_list_only_downloaded_videos_for_a_category() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let pending = |youtube_id: &str| {
        new_video(
            YoutubeVideoId::new(youtube_id).unwrap(),
            "Not downloaded",
            fixed_timestamp(),
        )
    };
    [
        downloaded_video("vid1", "Downloaded", None, 10),
        pending("pending"),
        pending("downloading").start_download(fixed_timestamp()),
        pending("failed").mark_download_failed("HTTP Error 503", fixed_timestamp()),
        pending("excluded").mark_removed(fixed_timestamp()),
    ]
    .iter()
    .for_each(|video| {
        save_channel_video(
            video_repository.as_ref(),
            channel_video_repository.as_ref(),
            "@somechannel",
            video,
            0,
        )
    });
    let chess = category_with_members(&[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![category_video_in(
            category_video_response("vid1", "Downloaded", 10, channel_source(None)),
            &[&chess]
        )])
    );
}

#[tokio::test]
async fn it_should_leave_out_continue_watching_if_turned_off() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &started_video(
            "vid1",
            "Started",
            120,
            watched_timestamp() - Duration::days(1),
        )
        .lasting(Some(600)),
    );
    save_preferences(
        &db,
        Preferences {
            home_show_continue_watching: false,
            ..Preferences::default()
        },
    );
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            quick_watches: vec![HomeVideoResponse {
                position_seconds: 120,
                in_progress: true,
                duration_seconds: Some(600),
                ..home_video_response("vid1", "Started", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_leave_out_category_sections_if_categories_off() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &video_lasting("vid1", "Short", Some(600), 100),
        0,
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    SqliteCategoryRepository::new(db.database())
        .insert(&chess)
        .unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    save_preferences(
        &db,
        Preferences {
            categories_enabled: false,
            ..Preferences::default()
        },
    );
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            quick_watches: vec![in_categories(
                HomeVideoResponse {
                    duration_seconds: Some(600),
                    ..home_video_response("vid1", "Short", channel_source(None))
                },
                &[&chess]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_leave_out_category_sections_if_home_categories_off() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        &video_repository,
        &channel_video_repository,
        "@somechannel",
        &video_lasting("vid1", "Short", Some(600), 100),
        0,
    );
    let chess = named_category("Chess", &[channel_member("@somechannel")]);
    SqliteCategoryRepository::new(db.database())
        .insert(&chess)
        .unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    save_preferences(
        &db,
        Preferences {
            home_show_categories: false,
            ..Preferences::default()
        },
    );
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            quick_watches: vec![in_categories(
                HomeVideoResponse {
                    duration_seconds: Some(600),
                    ..home_video_response("vid1", "Short", channel_source(None))
                },
                &[&chess]
            )],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_leave_out_quick_watches_if_turned_off() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &video_lasting("vid1", "Short", Some(600), 100),
    );
    save_preferences(
        &db,
        Preferences {
            home_show_quick_watches: false,
            ..Preferences::default()
        },
    );
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![HomeVideoResponse {
                duration_seconds: Some(600),
                ..home_video_response("vid1", "Short", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_leave_out_latest_if_turned_off() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &downloaded_video("vid1", "Long", None, 100),
    );
    save_preferences(
        &db,
        Preferences {
            home_show_latest: false,
            ..Preferences::default()
        },
    );
    let video_searcher = home_video_searcher(&db);

    let response = home(video_searcher).await;

    assert_eq!(response, Ok(empty_home()));
}

#[tokio::test]
async fn it_should_list_videos_of_a_playlist_excluded_from_home_for_a_category() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    playlist_repository
        .insert(&Playlist {
            exclude_from_home: true,
            ..playlist("PL1")
        })
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &downloaded_video("vid1", "Excluded from home", None, 10),
    );
    let chess = category_with_members(&[playlist_member("PL1")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &playlist_member("PL1"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![category_video_in(
            category_video_response("vid1", "Excluded from home", 10, playlist_source()),
            &[&chess]
        )])
    );
}

#[tokio::test]
async fn it_should_list_category_videos_with_their_playback_fields() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &video_with_subtitles("vid1"),
        0,
    );
    let chess = category_with_members(&[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![CategoryVideoResponse {
            subtitle_language: Some("en".to_string()),
            steps: VideoStepsResponse {
                subtitles: step("DONE"),
                ..steps_with_download("DONE")
            },
            ..category_video_in(
                category_video_response("vid1", "My Video", 1_700_000_000, channel_source(None)),
                &[&chess]
            )
        }])
    );
}

#[tokio::test]
async fn it_should_include_the_chapters_when_listing_category_videos() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &video_with_subtitles("vid1").with_chapters(game_chapters(), fixed_timestamp()),
        0,
    );
    let chess = category_with_members(&[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![CategoryVideoResponse {
            subtitle_language: Some("en".to_string()),
            steps: VideoStepsResponse {
                subtitles: step("DONE"),
                ..steps_with_download("DONE")
            },
            chapters: game_chapter_responses(),
            ..category_video_in(
                category_video_response("vid1", "My Video", 1_700_000_000, channel_source(None)),
                &[&chess]
            )
        }])
    );
}

#[tokio::test]
async fn it_should_list_category_videos_with_their_metadata() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    let video_metadata_repository = Arc::new(SqliteVideoMetadataRepository::new(db.database()));
    let video_dir = tempfile::tempdir().unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let video = downloaded_video("vid1", "My Video", None, 10);
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &video,
        0,
    );
    video_metadata_repository
        .save(
            &video.id,
            &video_metadata(),
            &EpisodeNumber::from_columns(2024, 10101).unwrap(),
            &video_dir.path().join("S2024E010101 - My Video.nfo"),
        )
        .unwrap();
    let chess = category_with_members(&[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        video_metadata_repository,
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![CategoryVideoResponse {
            published_at: Some(published_timestamp()),
            channel_name: Some("Some Channel".to_string()),
            ..category_video_in(
                category_video_response("vid1", "My Video", 10, channel_source(None)),
                &[&chess]
            )
        }])
    );
}

#[tokio::test]
async fn it_should_list_category_videos_newest_published_first() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    let video_metadata_repository = Arc::new(SqliteVideoMetadataRepository::new(db.database()));
    let video_dir = tempfile::tempdir().unwrap();
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let published_later = downloaded_video("vid1", "Published later", None, 10);
    let published_earlier = downloaded_video("vid2", "Published earlier", None, 30);
    for (index, video, published_at) in [
        (0, &published_later, 1_600_000_000),
        (1, &published_earlier, 1_500_000_000),
    ] {
        save_channel_video(
            video_repository.as_ref(),
            channel_video_repository.as_ref(),
            "@somechannel",
            video,
            index,
        );
        video_metadata_repository
            .save(
                &video.id,
                &VideoMetadata {
                    published_at: DateTime::<Utc>::from_timestamp(published_at, 0).unwrap(),
                    ..video_metadata()
                },
                &EpisodeNumber::from_columns(2024, 10101 + index as u32).unwrap(),
                &video_dir.path().join(format!("{}.nfo", video.title)),
            )
            .unwrap();
    }
    let chess = category_with_members(&[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        video_metadata_repository,
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response.map(|videos| videos
            .into_iter()
            .map(|video| video.title)
            .collect::<Vec<_>>()),
        Ok(vec![
            "Published later".to_string(),
            "Published earlier".to_string()
        ])
    );
}

#[tokio::test]
async fn it_should_list_category_videos_without_metadata_as_absent() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid1", "No metadata yet", Some("vid1.jpg"), 10),
        0,
    );
    let chess = category_with_members(&[channel_member("@somechannel")]);
    category_repository.insert(&chess).unwrap();
    categorize_source(&db, &channel_member("@somechannel"), &[&chess]);
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(
        response,
        Ok(vec![CategoryVideoResponse {
            thumbnail_filename: Some("vid1.jpg".to_string()),
            steps: VideoStepsResponse {
                thumbnail: step("DONE"),
                ..steps_with_download("DONE")
            },
            published_at: None,
            channel_name: None,
            ..category_video_in(
                category_video_response("vid1", "No metadata yet", 10, channel_source(None)),
                &[&chess]
            )
        }])
    );
}

#[tokio::test]
async fn it_should_list_no_videos_for_a_category_without_members() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    let category_repository = Arc::new(SqliteCategoryRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &downloaded_video("vid1", "Not in the category", None, 10),
        0,
    );
    let chess = category_with_members(&[]);
    category_repository.insert(&chess).unwrap();
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        category_repository,
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, chess.id.as_str()).await;

    assert_eq!(response, Ok(vec![]));
}

#[tokio::test]
async fn it_should_fail_to_list_videos_for_a_missing_category() {
    let db = TestDatabase::new();
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_category(video_searcher, "missing").await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "category missing not found"
        ))
    );
}

#[tokio::test]
async fn it_should_list_a_videos_categories_with_where_each_comes_from() {
    let db = TestDatabase::new();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@GothamChess", None))
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@GothamChess",
        &video,
        0,
    );
    let category_repository = SqliteCategoryRepository::new(db.database());
    let chess = named_category("Chess", &[channel_member("@GothamChess")]);
    let [funny, politics, sicilian, tech] =
        ["Funny", "Politics", "Sicilian", "Tech"].map(|name| named_category(name, &[]));
    [&tech, &chess, &sicilian, &politics, &funny]
        .into_iter()
        .for_each(|category| category_repository.insert(category).unwrap());
    let verdict_repository = SqliteVideoCategoryVerdictRepository::new(db.database());
    [
        ai_verdict(&video, &sicilian, Verdict::Yes),
        ai_verdict(&video, &tech, Verdict::No),
        user_verdict(&video, &funny, Verdict::Yes),
    ]
    .iter()
    .for_each(|verdict| verdict_repository.save(verdict).unwrap());

    let response = list_categories_of(video_category_choice_searcher(&db), video.id.as_str()).await;

    assert_eq!(
        response,
        Ok(VideoCategoriesResponse {
            categorization_enabled: false,
            categories: vec![
                choice_response(&chess, true, Some("source"), None),
                choice_response(&funny, true, Some("user"), Some("yes")),
                choice_response(&politics, false, None, None),
                choice_response(&sicilian, true, Some("ai"), Some("yes")),
                choice_response(&tech, false, Some("ai"), Some("no")),
            ],
        })
    );
}

#[tokio::test]
async fn it_should_report_the_source_for_a_member_category_even_with_a_verdict() {
    let db = TestDatabase::new();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@GothamChess", None))
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@GothamChess",
        &video,
        0,
    );
    let chess = named_category("Chess", &[channel_member("@GothamChess")]);
    SqliteCategoryRepository::new(db.database())
        .insert(&chess)
        .unwrap();
    SqliteVideoCategoryVerdictRepository::new(db.database())
        .save(&ai_verdict(&video, &chess, Verdict::No))
        .unwrap();

    let response = list_categories_of(video_category_choice_searcher(&db), video.id.as_str()).await;

    assert_eq!(
        response,
        Ok(VideoCategoriesResponse {
            categorization_enabled: false,
            categories: vec![choice_response(&chess, true, Some("source"), Some("no"))],
        })
    );
}

#[tokio::test]
async fn it_should_say_whether_the_videos_source_has_categorization_on() {
    let db = TestDatabase::new();
    SqliteChannelRepository::new(db.database())
        .insert(
            &channel("@GothamChess", None)
                .with_summaries_enabled(true)
                .with_categorization_enabled(true),
        )
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@GothamChess",
        &video,
        0,
    );

    let response = list_categories_of(video_category_choice_searcher(&db), video.id.as_str()).await;

    assert_eq!(
        response,
        Ok(VideoCategoriesResponse {
            categorization_enabled: true,
            categories: vec![],
        })
    );
}

#[tokio::test]
async fn it_should_report_categorization_off_for_a_video_whose_source_has_summaries_off() {
    let db = TestDatabase::new();
    SqliteChannelRepository::new(db.database())
        .insert(
            &channel("@GothamChess", None)
                .with_summaries_enabled(false)
                .with_categorization_enabled(true),
        )
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@GothamChess",
        &video,
        0,
    );

    let response = list_categories_of(video_category_choice_searcher(&db), video.id.as_str()).await;

    assert_eq!(
        response,
        Ok(VideoCategoriesResponse {
            categorization_enabled: false,
            categories: vec![],
        })
    );
}

#[tokio::test]
async fn it_should_return_not_found_for_the_categories_of_an_unknown_video() {
    let db = TestDatabase::new();

    let response = list_categories_of(video_category_choice_searcher(&db), "rec1").await;

    assert_eq!(
        response,
        Err(ApiError::new(StatusCode::NOT_FOUND, "video not found"))
    );
}

#[tokio::test]
async fn it_should_add_a_category_by_hand_replacing_an_ai_no() {
    let db = TestDatabase::new();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@GothamChess", None))
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@GothamChess",
        &video,
        0,
    );
    let sicilian = named_category("Sicilian", &[]);
    SqliteCategoryRepository::new(db.database())
        .insert(&sicilian)
        .unwrap();
    let verdict_repository = SqliteVideoCategoryVerdictRepository::new(db.database());
    verdict_repository
        .save(&ai_verdict(&video, &sicilian, Verdict::No))
        .unwrap();
    let request = SetVideoCategoryRequest {
        belongs: Some(serde_json::json!(true)),
    };

    let response = set_category_of(&db, video.id.as_str(), sicilian.id.as_str(), request).await;

    assert_eq!(
        response,
        Ok(VideoCategoriesResponse {
            categorization_enabled: false,
            categories: vec![choice_response(&sicilian, true, Some("user"), Some("yes"))],
        })
    );
    assert_eq!(
        verdict_repository
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![user_verdict(&video, &sicilian, Verdict::Yes)]
    );
    assert_eq!(
        SqliteVideoCategoriesRepository::new(db.database())
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![VideoCategories::new(
            video.id.clone(),
            vec![sicilian.id.clone()]
        )]
    );
    assert_eq!(
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_eligible()
            .unwrap(),
        vec![categories_changed_event(1, &[&video])]
    );
}

#[tokio::test]
async fn it_should_remove_an_ai_category_by_hand() {
    let db = TestDatabase::new();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@GothamChess", None))
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@GothamChess",
        &video,
        0,
    );
    let food = named_category("Food for thought", &[]);
    SqliteCategoryRepository::new(db.database())
        .insert(&food)
        .unwrap();
    let verdict_repository = SqliteVideoCategoryVerdictRepository::new(db.database());
    verdict_repository
        .save(&ai_verdict(&video, &food, Verdict::Yes))
        .unwrap();
    let video_categories_repository = SqliteVideoCategoriesRepository::new(db.database());
    video_categories_repository
        .save_many(&[VideoCategories::new(
            video.id.clone(),
            vec![food.id.clone()],
        )])
        .unwrap();
    let request = SetVideoCategoryRequest {
        belongs: Some(serde_json::json!(false)),
    };

    let response = set_category_of(&db, video.id.as_str(), food.id.as_str(), request).await;

    assert_eq!(
        response,
        Ok(VideoCategoriesResponse {
            categorization_enabled: false,
            categories: vec![choice_response(&food, false, Some("user"), Some("no"))],
        })
    );
    assert_eq!(
        verdict_repository
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![user_verdict(&video, &food, Verdict::No)]
    );
    assert_eq!(
        video_categories_repository
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![VideoCategories::none(video.id.clone())]
    );
    assert_eq!(
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_eligible()
            .unwrap(),
        vec![categories_changed_event(1, &[&video])]
    );
}

#[tokio::test]
async fn it_should_reject_setting_a_category_given_by_the_source() {
    let db = TestDatabase::new();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@GothamChess", None))
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@GothamChess",
        &video,
        0,
    );
    let chess = named_category("Chess", &[channel_member("@GothamChess")]);
    SqliteCategoryRepository::new(db.database())
        .insert(&chess)
        .unwrap();
    let request = SetVideoCategoryRequest {
        belongs: Some(serde_json::json!(false)),
    };

    let response = set_category_of(&db, video.id.as_str(), chess.id.as_str(), request).await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::CONFLICT,
            "This category comes from the video's channel"
        ))
    );
    assert_eq!(
        SqliteVideoCategoryVerdictRepository::new(db.database())
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![]
    );
    assert_eq!(
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_eligible()
            .unwrap(),
        vec![]
    );
}

#[tokio::test]
async fn it_should_reject_a_missing_or_non_boolean_belongs() {
    let mut responses = Vec::new();
    for belongs in [None, Some(serde_json::json!("true"))] {
        responses.push(
            set_category_with(
                video_category_editor(&unused_connection),
                video_category_choice_searcher_on(&unused_connection),
                "rec1",
                "chess",
                SetVideoCategoryRequest { belongs },
            )
            .await,
        );
    }

    assert_eq!(
        responses,
        vec![
            Err(ApiError::bad_request("belongs must be true or false")),
            Err(ApiError::bad_request("belongs must be true or false")),
        ]
    );
}

#[tokio::test]
async fn it_should_return_not_found_for_an_unknown_video_or_category_when_setting() {
    let db = TestDatabase::new();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@GothamChess", None))
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@GothamChess",
        &video,
        0,
    );
    let chess = named_category("Chess", &[]);
    SqliteCategoryRepository::new(db.database())
        .insert(&chess)
        .unwrap();
    let belongs = || SetVideoCategoryRequest {
        belongs: Some(serde_json::json!(true)),
    };

    let unknown_video = set_category_of(&db, "unknown", chess.id.as_str(), belongs()).await;
    let unknown_category = set_category_of(&db, video.id.as_str(), "unknown", belongs()).await;

    assert_eq!(
        (unknown_video, unknown_category),
        (
            Err(ApiError::new(StatusCode::NOT_FOUND, "video not found")),
            Err(ApiError::new(StatusCode::NOT_FOUND, "category not found")),
        )
    );
    assert_eq!(
        SqliteVideoCategoryVerdictRepository::new(db.database())
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![]
    );
}

#[tokio::test]
async fn it_should_retry_a_failed_video() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let task_repository =
        SqliteTaskRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .mark_download_failed("HTTP Error 503", fixed_timestamp() - Duration::days(1));
    video_repository.insert(&video).unwrap();

    let response = retry_video(
        State(video_retrier(&db)),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.find(&video.id).unwrap(),
        Some(Video {
            version: 1,
            updated_at: fixed_timestamp(),
            download: Download {
                started: false,
                state: StepState {
                    status: StepStatus::Pending,
                    attempts: RetryAttempts::default()
                },
                failure: None,
                ..video.download.clone()
            },
            ..video.clone()
        })
    );
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![pending_task(
            1,
            &Task::SyncVideo {
                video_id: video.id.as_str().to_string()
            }
        )]
    );
}

#[tokio::test]
async fn it_should_retry_the_failed_steps_of_a_downloaded_video() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let verdict_repository = SqliteVideoCategoryVerdictRepository::new(db.database());
    let a_day_ago = fixed_timestamp() - Duration::days(1);
    let video = Video {
        subtitles: Subtitles::unavailable_at(Some(a_day_ago)),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
        .mark_downloaded(
            Quality::High,
            "My Video.mp4",
            Some("My Video.jpg".to_string()),
            None,
            a_day_ago,
        )
        .mark_summary_failed(a_day_ago)
    };
    video_repository.insert(&video).unwrap();
    let [politics, tech] = ["Politics", "Tech"].map(|name| named_category(name, &[]));
    [
        ai_verdict(&video, &politics, Verdict::Yes),
        ai_verdict(&video, &tech, Verdict::Failed),
    ]
    .iter()
    .for_each(|verdict| verdict_repository.save(verdict).unwrap());

    let response = retry_video(
        State(video_retrier(&db)),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.find(&video.id).unwrap(),
        Some(Video {
            version: 1,
            summary: StepState::pending(),
            updated_at: fixed_timestamp(),
            ..video.clone()
        })
    );
    assert_eq!(
        verdict_repository
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![ai_verdict(&video, &politics, Verdict::Yes)]
    );
}

#[tokio::test]
async fn it_should_retry_every_retrying_or_failed_step() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let a_day_ago = fixed_timestamp() - Duration::days(1);
    let video = Video {
        subtitles: Subtitles::checked(Some(a_day_ago), 11),
        chapters: Chapters::checked(Some(a_day_ago), 2),
        downloaded_quality: DownloadedQuality::checked(Some(a_day_ago), 11),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
        .mark_downloaded(Quality::High, "My Video.mp4", None, None, a_day_ago)
        .record_thumbnail_failure(a_day_ago)
        .record_summary_failure(a_day_ago)
        .mark_categorization_failed(a_day_ago)
    };
    video_repository.insert(&video).unwrap();

    let response = retry_video(
        State(video_retrier(&db)),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.find(&video.id).unwrap(),
        Some(Video {
            version: 1,
            summary: StepState::pending(),
            categorization: StepState::pending(),
            updated_at: fixed_timestamp(),
            subtitles: Subtitles {
                filename: video.subtitles.filename.clone(),
                ..Subtitles::pending()
            },
            chapters: Chapters {
                found: video.chapters.found.clone(),
                ..Chapters::pending()
            },
            downloaded_quality: DownloadedQuality {
                height: video.downloaded_quality.height,
                ..DownloadedQuality::pending()
            },
            thumbnail: Thumbnail {
                state: StepState::pending(),
                ..video.thumbnail.clone()
            },
            ..video.clone()
        })
    );
}

#[tokio::test]
async fn it_should_bring_forward_a_queued_retry() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let task_repository =
        SqliteTaskRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .mark_errored("HTTP Error 503", fixed_timestamp())
    .mark_errored("HTTP Error 503", fixed_timestamp())
    .mark_errored("HTTP Error 503", fixed_timestamp());
    video_repository.insert(&video).unwrap();
    let download = Task::DownloadVideo {
        video_id: video.id.as_str().to_string(),
    };
    task_repository
        .schedule(&download, fixed_timestamp() + Duration::hours(6))
        .unwrap();

    let response = retry_video(
        State(video_retrier(&db)),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![
            pending_task(1, &download),
            pending_task(
                2,
                &Task::SyncVideo {
                    video_id: video.id.as_str().to_string()
                }
            ),
        ]
    );
}

#[tokio::test]
async fn it_should_fail_to_retry_an_unknown_video() {
    let db = TestDatabase::new();

    let response = retry_video(State(video_retrier(&db)), Path("rec1".to_string())).await;

    assert_eq!(
        response,
        Err(ApiError::new(StatusCode::NOT_FOUND, "video rec1 not found"))
    );
    assert_eq!(
        SqliteTaskRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_non_completed()
            .unwrap(),
        vec![]
    );
}

#[tokio::test]
async fn it_should_rerun_a_videos_ai_categorization() {
    let db = TestDatabase::new();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@GothamChess", None))
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .mark_categorization_failed(fixed_timestamp() - Duration::days(1));
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        "@GothamChess",
        &video,
        0,
    );
    let category_repository = SqliteCategoryRepository::new(db.database());
    let [funny, politics, tech] =
        ["Funny", "Politics", "Tech"].map(|name| named_category(name, &[]));
    [&funny, &politics, &tech]
        .into_iter()
        .for_each(|category| category_repository.insert(category).unwrap());
    let verdict_repository = SqliteVideoCategoryVerdictRepository::new(db.database());
    [
        ai_verdict(&video, &politics, Verdict::Yes),
        ai_verdict(&video, &tech, Verdict::Failed),
        user_verdict(&video, &funny, Verdict::Yes),
    ]
    .iter()
    .for_each(|verdict| verdict_repository.save(verdict).unwrap());
    let video_categories_repository = SqliteVideoCategoriesRepository::new(db.database());
    video_categories_repository
        .save_many(&[VideoCategories::new(
            video.id.clone(),
            vec![politics.id.clone(), funny.id.clone()],
        )])
        .unwrap();

    let response = delete_video_ai_verdicts(
        State(video_category_editor(&|| db.database())),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        SqliteVideoRepository::new(db.database())
            .find(&video.id)
            .unwrap(),
        Some(Video {
            version: 1,
            categorization: StepState::pending(),
            updated_at: fixed_timestamp(),
            ..video.clone()
        })
    );
    assert_eq!(
        verdict_repository
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![user_verdict(&video, &funny, Verdict::Yes)]
    );
    assert_eq!(
        video_categories_repository
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![VideoCategories::new(
            video.id.clone(),
            vec![funny.id.clone()]
        )]
    );
    assert_eq!(
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_eligible()
            .unwrap(),
        vec![categories_changed_event(1, &[&video])]
    );
    assert_eq!(
        SqliteTaskRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_non_completed()
            .unwrap(),
        vec![pending_task(
            1,
            &Task::SyncVideo {
                video_id: video.id.as_str().to_string()
            }
        )]
    );
}

#[tokio::test]
async fn it_should_return_not_found_when_rerunning_an_unknown_video() {
    let db = TestDatabase::new();

    let response = delete_video_ai_verdicts(
        State(video_category_editor(&|| db.database())),
        Path("rec1".to_string()),
    )
    .await;

    assert_eq!(
        response,
        Err(ApiError::new(StatusCode::NOT_FOUND, "video not found"))
    );
    assert_eq!(
        SqliteTaskRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_non_completed()
            .unwrap(),
        vec![]
    );
}

#[tokio::test]
async fn it_should_discard_a_retrying_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .mark_errored("HTTP Error 503", fixed_timestamp())
    .mark_errored("HTTP Error 503", fixed_timestamp())
    .mark_errored("HTTP Error 503", fixed_timestamp());
    video_repository.insert(&video).unwrap();
    task_repository
        .schedule(
            &Task::DownloadVideo {
                video_id: video.id.as_str().to_string(),
            },
            fixed_timestamp() + Duration::hours(6),
        )
        .unwrap();

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.find(&video.id).unwrap(),
        Some(Video {
            version: 1,
            updated_at: fixed_timestamp(),
            download: Download {
                state: StepState::pending(),
                started: false,
                discarded: true,
                failure: None,
                file: None,
            },
            ..video.clone()
        })
    );
    assert_eq!(task_repository.list_non_completed().unwrap(), vec![]);
}

#[tokio::test]
async fn it_should_cancel_every_pending_task_of_a_discarded_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    video_repository.insert(&video).unwrap();
    let video_id = video.id.as_str().to_string();
    task_repository
        .schedule(
            &Task::FetchThumbnail {
                video_id: video_id.clone(),
            },
            fixed_timestamp(),
        )
        .unwrap();
    task_repository
        .schedule(&Task::DownloadVideo { video_id }, fixed_timestamp())
        .unwrap();

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(task_repository.list_non_completed().unwrap(), vec![]);
}

#[tokio::test]
async fn it_should_discard_a_failed_video() {
    let db = TestDatabase::new();
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .mark_download_failed("HTTP Error 503", fixed_timestamp() - Duration::days(1));
    video_repository.insert(&video).unwrap();

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.find(&video.id).unwrap(),
        Some(Video {
            version: 1,
            updated_at: fixed_timestamp(),
            download: Download {
                discarded: true,
                ..Download::pending()
            },
            ..video.clone()
        })
    );
}

#[tokio::test]
async fn it_should_discard_a_downloaded_video_and_clear_its_files() {
    let db = TestDatabase::new();
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = downloaded_video("vid1", "My Video", Some("My Video.jpg"), 0)
        .mark_subtitles_fetched("My Video.en.srt", fixed_timestamp());
    video_repository.insert(&video).unwrap();

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.find(&video.id).unwrap(),
        Some(Video {
            version: 1,
            updated_at: fixed_timestamp(),
            download: Download {
                discarded: true,
                ..Download::pending()
            },
            thumbnail: Thumbnail {
                filename: None,
                ..video.thumbnail.clone()
            },
            subtitles: Subtitles {
                filename: None,
                ..video.subtitles.clone()
            },
            ..video.clone()
        })
    );
}

#[tokio::test]
async fn it_should_announce_the_files_of_a_discarded_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    let video = downloaded_video("vid1", "My Video", Some("My Video.jpg"), 0)
        .mark_subtitles_fetched("My Video.en.srt", fixed_timestamp());
    save_channel_video(
        video_repository.as_ref(),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &video,
        0,
    );

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_eligible()
            .unwrap(),
        vec![pending_event(
            1,
            DomainEvent::VideoDiscarded(VideoDiscarded {
                video_id: video.id.as_str().to_string(),
                output_dir: "/videos/creators/somechannel".to_string(),
                filename: Some("My Video.mp4".to_string()),
                thumbnail_filename: Some("My Video.jpg".to_string()),
                subtitle_filename: Some("My Video.en.srt".to_string()),
            })
        )]
    );
}

#[tokio::test]
async fn it_should_skip_the_files_event_if_the_video_never_downloaded() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .mark_errored("HTTP Error 503", fixed_timestamp());
    save_channel_video(
        video_repository.as_ref(),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &video,
        0,
    );

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_eligible()
            .unwrap(),
        vec![]
    );
}

#[tokio::test]
async fn it_should_ignore_discarding_a_discarded_video() {
    let db = TestDatabase::new();
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp() - Duration::days(1),
    )
    .discard(fixed_timestamp() - Duration::days(1))
    .unwrap();
    video_repository.insert(&video).unwrap();

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(video_repository.find(&video.id).unwrap(), Some(video));
    assert_eq!(
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_eligible()
            .unwrap(),
        vec![]
    );
}

#[tokio::test]
async fn it_should_fail_to_discard_a_video_being_downloaded() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp());
    video_repository.insert(&video).unwrap();
    let sync = Task::SyncVideo {
        video_id: video.id.as_str().to_string(),
    };
    task_repository.schedule(&sync, fixed_timestamp()).unwrap();

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::CONFLICT,
            "video rec-vid1 can't be discarded while in progress"
        ))
    );
    assert_eq!(video_repository.find(&video.id).unwrap(), Some(video));
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![pending_task(1, &sync)]
    );
}

#[tokio::test]
async fn it_should_fail_to_discard_an_unavailable_video() {
    let db = TestDatabase::new();
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .mark_removed(fixed_timestamp());
    video_repository.insert(&video).unwrap();

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::CONFLICT,
            "video rec-vid1 can't be discarded while unavailable"
        ))
    );
    assert_eq!(video_repository.find(&video.id).unwrap(), Some(video));
}

#[tokio::test]
async fn it_should_fail_to_discard_an_unknown_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path("rec1".to_string()),
    )
    .await;

    assert_eq!(
        response,
        Err(ApiError::new(StatusCode::NOT_FOUND, "video rec1 not found"))
    );
}

#[tokio::test]
async fn it_should_omit_discarded_videos_from_a_channel_list() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let kept = new_video(
        YoutubeVideoId::new("vid_kept").unwrap(),
        "Kept",
        fixed_timestamp(),
    );
    let discarded = new_video(
        YoutubeVideoId::new("vid_discarded").unwrap(),
        "Discarded",
        fixed_timestamp(),
    )
    .discard(fixed_timestamp())
    .unwrap();
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &kept,
        0,
    );
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &discarded,
        1,
    );
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid_kept", "Kept")])
    );
}

#[tokio::test]
async fn it_should_omit_discarded_videos_from_a_playlist_list() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let kept = new_video(
        YoutubeVideoId::new("vid_kept").unwrap(),
        "Kept",
        fixed_timestamp(),
    );
    let discarded = new_video(
        YoutubeVideoId::new("vid_discarded").unwrap(),
        "Discarded",
        fixed_timestamp(),
    )
    .discard(fixed_timestamp())
    .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &kept,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        "PL1",
        &discarded,
    );
    let video_searcher = VideoSearcher::new(
        playlist_repository,
        playlist_video_repository,
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_playlist(video_searcher, "PL1").await;

    assert_eq!(
        response,
        Ok(vec![pending_video_response("vid_kept", "Kept")])
    );
}

#[tokio::test]
async fn it_should_keep_a_discarded_download_on_retry() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let task_repository =
        SqliteTaskRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let video = Video {
        thumbnail: Thumbnail {
            state: StepState::pending().give_up(fixed_timestamp()),
            filename: None,
        },
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
        .discard(fixed_timestamp())
        .unwrap()
    };
    video_repository.insert(&video).unwrap();

    let response = retry_video(
        State(video_retrier(&db)),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.find(&video.id).unwrap(),
        Some(Video {
            version: 1,
            thumbnail: Thumbnail {
                state: StepState::pending(),
                filename: None,
            },
            ..video.clone()
        })
    );
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![pending_task(
            1,
            &Task::SyncVideo {
                video_id: video.id.as_str().to_string()
            }
        )]
    );
}

#[tokio::test]
async fn it_should_announce_the_thumbnail_of_a_discarded_video_never_downloaded() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    let video = Video {
        thumbnail: Thumbnail {
            state: StepState::pending().succeed(),
            filename: Some("Season 2026/S2026E031601 - My Video.jpg".to_string()),
        },
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
        .mark_errored("HTTP Error 503", fixed_timestamp())
    };
    save_channel_video(
        video_repository.as_ref(),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &video,
        0,
    );

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())))
            .list_eligible()
            .unwrap(),
        vec![pending_event(
            1,
            DomainEvent::VideoDiscarded(VideoDiscarded {
                video_id: video.id.as_str().to_string(),
                output_dir: "/videos/creators/somechannel".to_string(),
                filename: None,
                thumbnail_filename: Some("Season 2026/S2026E031601 - My Video.jpg".to_string()),
                subtitle_filename: None,
            })
        )]
    );
}

#[tokio::test]
async fn it_should_favorite_a_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    video_repository.insert(&video).unwrap();
    let video_favoriter = VideoFavoriter::new(
        video_repository.clone(),
        Arc::new(FixedClock(favorited_timestamp())),
    );

    let response = favorite(video_favoriter, video.id.as_str()).await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.find(&video.id).unwrap(),
        Some(Video {
            favorited_at: Some(favorited_timestamp()),
            updated_at: favorited_timestamp(),
            version: 1,
            ..video
        })
    );
}

#[tokio::test]
async fn it_should_favorite_every_copy_of_the_youtube_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_copy = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    let playlist_copy = playlist_copy_of(&channel_copy);
    save_channel_video(
        video_repository.as_ref(),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &channel_copy,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &playlist_copy,
    );
    let video_favoriter = VideoFavoriter::new(
        video_repository.clone(),
        Arc::new(FixedClock(favorited_timestamp())),
    );

    let response = favorite(video_favoriter, channel_copy.id.as_str()).await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository
            .find_many(&[channel_copy.id.clone(), playlist_copy.id.clone()])
            .unwrap(),
        vec![favorited(channel_copy), favorited(playlist_copy)]
    );
}

#[tokio::test]
async fn it_should_keep_the_favorite_time_when_favorited_again() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = Video {
        favorited_at: Some(fixed_timestamp()),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
    };
    video_repository.insert(&video).unwrap();
    let video_favoriter = VideoFavoriter::new(
        video_repository.clone(),
        Arc::new(FixedClock(favorited_timestamp())),
    );

    let response = favorite(video_favoriter, video.id.as_str()).await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(video_repository.find(&video.id).unwrap(), Some(video));
}

#[tokio::test]
async fn it_should_unfavorite_every_copy_of_the_youtube_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_copy = Video {
        favorited_at: Some(fixed_timestamp()),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
    };
    let playlist_copy = playlist_copy_of(&channel_copy);
    save_channel_video(
        video_repository.as_ref(),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &channel_copy,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &playlist_copy,
    );
    let video_favoriter = VideoFavoriter::new(
        video_repository.clone(),
        Arc::new(FixedClock(favorited_timestamp())),
    );

    let response = unfavorite(video_favoriter, playlist_copy.id.as_str()).await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository
            .find_many(&[channel_copy.id.clone(), playlist_copy.id.clone()])
            .unwrap(),
        vec![unfavorited(channel_copy), unfavorited(playlist_copy)]
    );
}

#[tokio::test]
async fn it_should_ignore_unfavorite_of_a_video_that_is_not_a_favorite() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    );
    video_repository.insert(&video).unwrap();
    let video_favoriter = VideoFavoriter::new(
        video_repository.clone(),
        Arc::new(FixedClock(favorited_timestamp())),
    );

    let response = unfavorite(video_favoriter, video.id.as_str()).await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(video_repository.find(&video.id).unwrap(), Some(video));
}

#[tokio::test]
async fn it_should_fail_to_favorite_a_discarded_video() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video = new_video(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .discard(fixed_timestamp())
    .unwrap();
    video_repository.insert(&video).unwrap();
    let video_favoriter = VideoFavoriter::new(
        video_repository.clone(),
        Arc::new(FixedClock(favorited_timestamp())),
    );

    let response = favorite(video_favoriter, video.id.as_str()).await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::CONFLICT,
            "video rec-vid1 can't be favorited while discarded"
        ))
    );
    assert_eq!(video_repository.find(&video.id).unwrap(), Some(video));
}

#[tokio::test]
async fn it_should_fail_to_favorite_an_unknown_video() {
    let db = TestDatabase::new();
    let video_favoriter = VideoFavoriter::new(
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(FixedClock(favorited_timestamp())),
    );

    let favorited = favorite(video_favoriter.clone(), "rec1").await;
    let unfavorited = unfavorite(video_favoriter, "rec1").await;

    assert_eq!(
        (favorited, unfavorited),
        (
            Err(ApiError::new(StatusCode::NOT_FOUND, "video rec1 not found")),
            Err(ApiError::new(StatusCode::NOT_FOUND, "video rec1 not found"))
        )
    );
}

#[tokio::test]
async fn it_should_unfavorite_every_copy_when_discarding_a_favorite() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let channel_copy = Video {
        favorited_at: Some(fixed_timestamp()),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
    };
    let playlist_copy = playlist_copy_of(&channel_copy);
    save_channel_video(
        video_repository.as_ref(),
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &channel_copy,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &playlist_copy,
    );

    let response = discard_video(
        State(video_discarder(
            &db,
            video_repository.clone(),
            task_repository.clone(),
        )),
        Path(channel_copy.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository
            .find_many(&[channel_copy.id.clone(), playlist_copy.id.clone()])
            .unwrap(),
        vec![
            Video {
                favorited_at: None,
                version: 1,
                ..channel_copy.discard(fixed_timestamp()).unwrap()
            },
            Video {
                favorited_at: None,
                version: 1,
                ..playlist_copy
            }
        ]
    );
}

#[tokio::test]
async fn it_should_report_favorite_and_kept_in_a_channel_list() {
    let db = TestDatabase::new();
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let channel_video_repository = Arc::new(SqliteChannelVideoRepository::new(db.database()));
    let channel_repository = Arc::new(SqliteChannelRepository::new(db.database()));
    channel_repository
        .insert(&channel("@somechannel", None))
        .unwrap();
    let listed = new_video(
        YoutubeVideoId::new("vid_listed").unwrap(),
        "Listed",
        fixed_timestamp(),
    );
    let kept = Video {
        favorited_at: Some(fixed_timestamp()),
        ..new_video(
            YoutubeVideoId::new("vid_kept").unwrap(),
            "Kept",
            fixed_timestamp(),
        )
    };
    save_channel_video(
        video_repository.as_ref(),
        channel_video_repository.as_ref(),
        "@somechannel",
        &listed,
        0,
    );
    video_repository.insert(&kept).unwrap();
    channel_video_repository
        .save(&ChannelVideo {
            kept: true,
            ..ChannelVideo::create(
                ChannelHandle::new("@somechannel").unwrap(),
                kept.id.clone(),
                1,
                fixed_timestamp(),
            )
        })
        .unwrap();
    let video_searcher = VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        channel_repository,
        channel_video_repository,
        video_repository,
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(&db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), fixed_timestamp()),
    );

    let response = list_for_channel(video_searcher, "@somechannel").await;

    assert_eq!(
        response,
        Ok(vec![
            pending_video_response("vid_listed", "Listed"),
            VideoResponse {
                favorite: true,
                kept: true,
                ..pending_video_response("vid_kept", "Kept")
            }
        ])
    );
}

#[tokio::test]
async fn it_should_report_favorite_on_home_cards() {
    let db = TestDatabase::new();
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &SqliteVideoRepository::new(db.database()),
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &Video {
            favorited_at: Some(fixed_timestamp()),
            ..video_lasting("vid1", "Long", Some(3600), 100)
        },
    );

    let response = home(home_video_searcher(&db)).await;

    assert_eq!(
        response,
        Ok(HomeResponse {
            latest: vec![HomeVideoResponse {
                duration_seconds: Some(3600),
                favorite: true,
                ..home_video_response("vid1", "Long", playlist_source())
            }],
            ..empty_home()
        })
    );
}

#[tokio::test]
async fn it_should_list_favorites_most_recently_favorited_first() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    [
        ("vidA", "A", fixed_timestamp()),
        ("vidB", "B", favorited_timestamp()),
    ]
    .into_iter()
    .for_each(|(youtube_id, title, favorited_at)| {
        save_playlist_video(
            &video_repository,
            &playlist_video_repository,
            "PL1",
            &Video {
                favorited_at: Some(favorited_at),
                ..downloaded_video(youtube_id, title, None, 100)
            },
        );
    });
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &downloaded_video("vidC", "Not a favorite", None, 100),
    );

    let response = favorites(home_video_searcher(&db)).await;

    assert_eq!(
        response,
        Ok(vec![
            favorite_response("vidB", "B", playlist_source()),
            favorite_response("vidA", "A", playlist_source()),
        ])
    );
}

#[tokio::test]
async fn it_should_list_a_favorite_tracked_twice_once_from_its_channel() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    SqliteChannelRepository::new(db.database())
        .insert(&channel("@somechannel", None))
        .unwrap();
    let channel_copy = Video {
        favorited_at: Some(fixed_timestamp()),
        ..downloaded_video("vid1", "My Video", None, 100)
    };
    save_playlist_video(
        &video_repository,
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &playlist_copy_of(&channel_copy),
    );
    save_channel_video(
        &video_repository,
        &SqliteChannelVideoRepository::new(db.database()),
        "@somechannel",
        &channel_copy,
        0,
    );

    let response = favorites(home_video_searcher(&db)).await;

    assert_eq!(
        response,
        Ok(vec![favorite_response(
            "vid1",
            "My Video",
            channel_source(None)
        )])
    );
}

#[tokio::test]
async fn it_should_omit_unavailable_favorites_from_the_favorites_list() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let playlist_video_repository = SqlitePlaylistVideoRepository::new(db.database());
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &Video {
            favorited_at: Some(fixed_timestamp()),
            ..downloaded_video("vid1", "Available", None, 100)
        },
    );
    save_playlist_video(
        &video_repository,
        &playlist_video_repository,
        "PL1",
        &Video {
            favorited_at: Some(fixed_timestamp()),
            ..new_video(
                YoutubeVideoId::new("vid2").unwrap(),
                "Members only",
                fixed_timestamp(),
            )
            .mark_unavailable(
                &DownloadFailure::new("Join this channel to get access to members-only content."),
                fixed_timestamp(),
            )
        },
    );

    let response = favorites(home_video_searcher(&db)).await;

    assert_eq!(
        response,
        Ok(vec![favorite_response(
            "vid1",
            "Available",
            playlist_source()
        )])
    );
}

#[tokio::test]
async fn it_should_list_no_favorites() {
    let db = TestDatabase::new();
    SqlitePlaylistRepository::new(db.database())
        .insert(&playlist("PL1"))
        .unwrap();
    save_playlist_video(
        &SqliteVideoRepository::new(db.database()),
        &SqlitePlaylistVideoRepository::new(db.database()),
        "PL1",
        &downloaded_video("vid1", "Not a favorite", None, 100),
    );

    let response = favorites(home_video_searcher(&db)).await;

    assert_eq!(response, Ok(vec![]));
}

#[tokio::test]
async fn it_should_record_a_play_from_a_channel_page() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);
    let recorder = video_play_recorder(db.database(), watched_timestamp());

    let response = start_play(recorder, "rec-vid1", play_request("channel")).await;

    assert_eq!(
        response,
        Ok((StatusCode::CREATED, StartPlayResponse { id: 1 }))
    );
    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(stored_play(PlayOrigin::Channel))
    );
}

#[tokio::test]
async fn it_should_record_a_play_from_the_home_with_its_spot() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    let visits = SqliteHomeVisitRepository::new(db.database());
    seed_play_video(&db);
    visits.insert(watched_timestamp()).unwrap();
    let recorder = video_play_recorder(db.database(), watched_timestamp());

    let response = start_play(recorder, "rec-vid1", home_play_request(1)).await;

    assert_eq!(
        response,
        Ok((StatusCode::CREATED, StartPlayResponse { id: 1 }))
    );
    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(stored_play(PlayOrigin::Home(HomeSpot {
            visit_id: HomeVisitId::new(1).unwrap(),
            row: HomeRow::NewForYou,
            position: RowPosition::new(2).unwrap(),
        })))
    );
}

#[tokio::test]
async fn it_should_fail_to_record_a_home_play_if_visit_missing() {
    let recorder = video_play_recorder(unused_connection(), watched_timestamp());
    let request = StartPlayRequest {
        visit_id: None,
        ..home_play_request(1)
    };

    let response = start_play(recorder, "rec-vid1", request).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "visit_id is required for a play from the home"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_record_a_play_if_origin_unknown() {
    let recorder = video_play_recorder(unused_connection(), watched_timestamp());

    let response = start_play(recorder, "rec-vid1", play_request("plex")).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Origin must be one of home, channel, playlist, category, search, favorites or queue (got \"plex\")"
        ))
    );
}

#[tokio::test]
async fn it_should_fail_to_record_a_play_if_video_not_found() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    let recorder = video_play_recorder(db.database(), watched_timestamp());

    let response = start_play(recorder, "missing", play_request("channel")).await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "video missing not found"
        ))
    );
    assert_eq!(plays.find(&play_id(1)).unwrap(), None);
}

#[tokio::test]
async fn it_should_fail_to_record_a_home_play_if_visit_not_found() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);
    let recorder = video_play_recorder(db.database(), watched_timestamp());

    let response = start_play(recorder, "rec-vid1", home_play_request(5)).await;

    assert_eq!(
        response,
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "home visit 5 not found"
        ))
    );
    assert_eq!(plays.find(&play_id(1)).unwrap(), None);
}

#[tokio::test]
async fn it_should_record_a_play_of_a_watched_video_as_a_rewatch() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    SqliteVideoRepository::new(db.database())
        .insert(
            &video_with_duration("vid1", Some(100))
                .mark_watched(fixed_timestamp(), WatchedVia::Manual),
        )
        .unwrap();
    let recorder = video_play_recorder(db.database(), watched_timestamp());

    start_play(recorder, "rec-vid1", play_request("channel"))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(VideoPlay {
            rewatch: true,
            ..stored_play(PlayOrigin::Channel)
        })
    );
}

#[tokio::test]
async fn it_should_record_a_play_picking_up_an_unfinished_rewatch_as_a_rewatch() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);
    seed_earlier_play(&db, "rec-vid1", true, false);
    let recorder = video_play_recorder(db.database(), watched_timestamp());

    start_play(recorder, "rec-vid1", play_request("channel"))
        .await
        .unwrap();

    assert_eq!(rewatch_of(&plays, 2), Some(true));
}

#[tokio::test]
async fn it_should_record_a_rewatch_picked_up_on_another_copy() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);
    SqliteVideoRepository::new(db.database())
        .insert(&playlist_copy_of(&video_with_duration("vid1", Some(100))))
        .unwrap();
    seed_earlier_play(&db, "rec-vid1", true, false);
    let recorder = video_play_recorder(db.database(), watched_timestamp());

    start_play(recorder, "rec-vid1-playlist", play_request("playlist"))
        .await
        .unwrap();

    assert_eq!(rewatch_of(&plays, 2), Some(true));
}

#[tokio::test]
async fn it_should_not_record_a_rewatch_after_a_finished_one() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);
    seed_earlier_play(&db, "rec-vid1", true, true);
    let recorder = video_play_recorder(db.database(), watched_timestamp());

    start_play(recorder, "rec-vid1", play_request("channel"))
        .await
        .unwrap();

    assert_eq!(rewatch_of(&plays, 2), Some(false));
}

#[tokio::test]
async fn it_should_not_record_a_rewatch_picking_up_an_unfinished_first_watch() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);
    seed_earlier_play(&db, "rec-vid1", false, false);
    let recorder = video_play_recorder(db.database(), watched_timestamp());

    start_play(recorder, "rec-vid1", play_request("channel"))
        .await
        .unwrap();

    assert_eq!(rewatch_of(&plays, 2), Some(false));
}

#[tokio::test]
async fn it_should_engage_a_play_that_played_half() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    SqliteVideoRepository::new(db.database())
        .insert(&video_with_duration("vid1", Some(1000)))
        .unwrap();
    seed_play(&db, 0);

    record_progress(progress_updater(&db), "rec-vid1", played_report(500, 500))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(engaged(
            played(progressed_play(500, false), 500),
            watched_timestamp()
        ))
    );
}

#[tokio::test]
async fn it_should_engage_a_play_that_played_8_minutes() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    SqliteVideoRepository::new(db.database())
        .insert(&video_with_duration("vid1", Some(3600)))
        .unwrap();
    seed_play(&db, 0);

    record_progress(progress_updater(&db), "rec-vid1", played_report(480, 480))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(engaged(
            played(progressed_play(480, false), 480),
            watched_timestamp()
        ))
    );
}

#[tokio::test]
async fn it_should_not_engage_a_play_resumed_past_half() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    SqliteVideoRepository::new(db.database())
        .insert(&video_with_duration("vid1", Some(1000)))
        .unwrap();
    seed_play(&db, 0);

    record_progress(progress_updater(&db), "rec-vid1", played_report(615, 15))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(played(progressed_play(615, false), 15))
    );
}

#[tokio::test]
async fn it_should_not_engage_a_play_that_sought_forward() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    SqliteVideoRepository::new(db.database())
        .insert(&video_with_duration("vid1", Some(1000)))
        .unwrap();
    seed_play(&db, 0);

    record_progress(progress_updater(&db), "rec-vid1", played_report(900, 20))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(played(progressed_play(900, true), 20))
    );
}

#[tokio::test]
async fn it_should_not_engage_a_play_only_for_making_the_video_watched() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    SqliteVideoRepository::new(db.database())
        .insert(&video_with_duration("vid1", Some(1000)))
        .unwrap();
    seed_play(&db, 880);

    let response = record_progress(progress_updater(&db), "rec-vid1", played_report(905, 25)).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(played(progressed_play(905, true), 25))
    );
}

#[tokio::test]
async fn it_should_engage_a_play_of_unknown_duration_after_8_minutes() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    SqliteVideoRepository::new(db.database())
        .insert(&video_with_duration("vid1", None))
        .unwrap();
    seed_play(&db, 0);

    record_progress(progress_updater(&db), "rec-vid1", played_report(300, 300))
        .await
        .unwrap();
    let after_5_minutes = plays.find(&play_id(1)).unwrap();
    record_progress(progress_updater(&db), "rec-vid1", played_report(480, 480))
        .await
        .unwrap();

    assert_eq!(
        (after_5_minutes, plays.find(&play_id(1)).unwrap()),
        (
            Some(played(progressed_play(300, false), 300)),
            Some(engaged(
                played(progressed_play(480, false), 480),
                watched_timestamp()
            ))
        )
    );
}

#[tokio::test]
async fn it_should_keep_when_a_play_got_engaged() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    SqliteVideoRepository::new(db.database())
        .insert(&video_with_duration("vid1", Some(1000)))
        .unwrap();
    seed_play(&db, 500);
    let an_hour_ago = watched_timestamp() - chrono::Duration::hours(1);
    plays
        .save(&engaged(
            played(progressed_play(500, false), 500),
            an_hour_ago,
        ))
        .unwrap();

    record_progress(progress_updater(&db), "rec-vid1", played_report(800, 800))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(engaged(
            played(progressed_play(800, false), 800),
            an_hour_ago
        ))
    );
}

#[tokio::test]
async fn it_should_keep_the_most_played_time() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    SqliteVideoRepository::new(db.database())
        .insert(&video_with_duration("vid1", Some(1000)))
        .unwrap();
    seed_play(&db, 300);
    plays
        .save(&played(progressed_play(300, false), 300))
        .unwrap();

    record_progress(progress_updater(&db), "rec-vid1", played_report(300, 100))
        .await
        .unwrap();
    record_progress(progress_updater(&db), "rec-vid1", play_report(300, 1))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(played(progressed_play(300, false), 300))
    );
}

#[tokio::test]
async fn it_should_fail_to_record_progress_if_played_seconds_negative() {
    let request = RecordProgressRequest {
        played_seconds: Some(-1),
        ..progress_request(30)
    };

    let response = record_progress(any_video_watch_state_updater(), "vid1", request).await;

    assert_eq!(
        response,
        Err(ApiError::bad_request(
            "Played seconds must not be negative (got -1)"
        ))
    );
}

#[tokio::test]
async fn it_should_raise_the_play_furthest_position_on_progress() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);
    seed_play(&db, 60);

    record_progress(progress_updater(&db), "rec-vid1", play_report(30, 1))
        .await
        .unwrap();
    record_progress(progress_updater(&db), "rec-vid1", play_report(75, 1))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(progressed_play(75, false))
    );
}

#[tokio::test]
async fn it_should_keep_the_play_furthest_position_if_seeking_back() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);
    seed_play(&db, 60);

    record_progress(progress_updater(&db), "rec-vid1", play_report(20, 1))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(progressed_play(60, false))
    );
}

#[tokio::test]
async fn it_should_count_a_play_watched_if_progress_crosses_90_percent() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);
    seed_play(&db, 0);

    let response = record_progress(progress_updater(&db), "rec-vid1", play_report(95, 1)).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: true }));
    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(progressed_play(95, true))
    );
}

#[tokio::test]
async fn it_should_leave_the_play_unchanged_if_report_stale() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    let videos = SqliteVideoRepository::new(db.database());
    videos
        .insert(
            &video_with_duration("vid1", Some(100))
                .mark_watched(fixed_timestamp(), WatchedVia::Manual),
        )
        .unwrap();
    seed_play(&db, 60);

    record_progress(progress_updater(&db), "rec-vid1", play_report(80, 1))
        .await
        .unwrap();

    assert_eq!(
        plays.find(&play_id(1)).unwrap(),
        Some(progressed_play(60, false))
    );
}

#[tokio::test]
async fn it_should_ignore_an_unknown_play_on_progress() {
    let db = TestDatabase::new();
    let plays = SqliteVideoPlayRepository::new(db.database());
    seed_play_video(&db);

    let response = record_progress(progress_updater(&db), "rec-vid1", play_report(50, 9)).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: false }));
    assert_eq!(plays.find(&play_id(9)).unwrap(), None);
}

#[tokio::test]
async fn it_should_record_playback_as_how_a_video_became_watched() {
    let db = TestDatabase::new();
    seed_play_video(&db);

    record_progress(progress_updater(&db), "rec-vid1", progress_request(95))
        .await
        .unwrap();

    assert_eq!(watched_via(&db), Some(WatchedVia::Playback));
}

#[tokio::test]
async fn it_should_record_a_manual_mark_as_how_a_video_became_watched() {
    let db = TestDatabase::new();
    seed_play_video(&db);

    mark_watched(progress_updater(&db), "rec-vid1")
        .await
        .unwrap();

    assert_eq!(watched_via(&db), Some(WatchedVia::Manual));
}

#[tokio::test]
async fn it_should_forget_how_a_video_became_watched_if_rewatched() {
    let db = TestDatabase::new();
    SqliteVideoRepository::new(db.database())
        .insert(
            &video_with_duration("vid1", Some(100))
                .mark_watched(fixed_timestamp(), WatchedVia::Manual),
        )
        .unwrap();
    let rewatch = RecordProgressRequest {
        was_watched: Some(true),
        ..progress_request(50)
    };

    let response = record_progress(progress_updater(&db), "rec-vid1", rewatch).await;

    assert_eq!(response, Ok(RecordProgressResponse { watched: false }));
    assert_eq!(watched_via(&db), None);
}

#[tokio::test]
async fn it_should_list_a_fresh_video_of_a_followed_source_first_in_new_for_you() {
    let db = TestDatabase::new();
    follow(&db, "@other");
    follow(&db, "@aleix");
    publish(&db, "@other", "other-2d", 48, Watch::No);
    publish(&db, "@other", "other-3d", 72, Watch::No);
    publish(&db, "@aleix", "aleix-18h", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["aleix-18h", "other-2d", "other-3d"]);
}

#[tokio::test]
async fn it_should_leave_sources_not_followed_out_of_new_for_you() {
    let db = TestDatabase::new();
    ignore_source(&db, "@ignored");
    publish(&db, "@ignored", "ignored-new", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, Vec::<String>::new());
}

#[tokio::test]
async fn it_should_leave_videos_older_than_7_days_out_of_new_for_you() {
    let db = TestDatabase::new();
    follow(&db, "@followed");
    publish(&db, "@followed", "six-days", 6 * 24, Watch::No);
    publish(&db, "@followed", "eight-days", 8 * 24, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["six-days"]);
}

#[tokio::test]
async fn it_should_leave_started_videos_out_of_new_for_you() {
    let db = TestDatabase::new();
    follow(&db, "@followed");
    publish(&db, "@followed", "untouched", 18, Watch::No);
    publish(&db, "@followed", "started", 18, Watch::Started);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["untouched"]);
}

#[tokio::test]
async fn it_should_leave_fatigued_out_videos_out_of_new_for_you() {
    let db = TestDatabase::new();
    follow(&db, "@followed");
    publish(&db, "@followed", "fresh", 18, Watch::No);
    let ignored = publish(&db, "@followed", "ignored", 18, Watch::No);
    show_in_visits(&db, &ignored, 8);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["fresh"]);
}

#[tokio::test]
async fn it_should_cap_new_for_you_at_7_picks_and_a_wildcard() {
    let db = TestDatabase::new();
    follow(&db, "@followed");
    (1..=12).for_each(|i| {
        publish(&db, "@followed", &format!("pick{i}"), i, Watch::No);
    });
    rarely_watch(&db, "@rare");
    publish(&db, "@rare", "wildcard", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(
        new_for_you,
        [
            "pick1", "pick2", "wildcard", "pick3", "pick4", "pick5", "pick6", "pick7"
        ]
    );
}

#[tokio::test]
async fn it_should_not_count_bulk_marks_as_watches_for_new_for_you() {
    let db = TestDatabase::new();
    marked_history(&db, "@marked", Some(WatchedVia::Bulk), 3600);
    publish(&db, "@marked", "new", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, Vec::<String>::new());
}

#[tokio::test]
async fn it_should_not_count_plex_marks_as_watches_for_new_for_you() {
    let db = TestDatabase::new();
    marked_history(&db, "@marked", Some(WatchedVia::Plex), 3600);
    publish(&db, "@marked", "new", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, Vec::<String>::new());
}

#[tokio::test]
async fn it_should_not_count_old_same_instant_marks_as_watches_for_new_for_you() {
    let db = TestDatabase::new();
    marked_history(&db, "@marked", None, 0);
    publish(&db, "@marked", "new", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, Vec::<String>::new());
}

#[tokio::test]
async fn it_should_count_old_marks_far_apart_as_watches_for_new_for_you() {
    let db = TestDatabase::new();
    marked_history(&db, "@marked", None, 3600);
    publish(&db, "@marked", "new", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["new"]);
}

#[tokio::test]
async fn it_should_let_fatigue_outweigh_affinity_in_new_for_you() {
    let db = TestDatabase::new();
    follow(&db, "@fan");
    history(&db, "@casual", 3);
    let more_ignored = publish(&db, "@fan", "more-ignored", 1, Watch::No);
    let less_ignored = publish(&db, "@casual", "less-ignored", 1, Watch::No);
    show_in_visits(&db, &more_ignored, 6);
    show_in_visits(&db, &less_ignored, 4);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["less-ignored", "more-ignored"]);
}

#[tokio::test]
async fn it_should_drop_a_source_from_new_for_you_once_its_new_videos_go_unwatched() {
    let db = TestDatabase::new();
    faded_source(&db, "@faded");
    publish(&db, "@faded", "new", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, Vec::<String>::new());
}

#[tokio::test]
async fn it_should_bring_a_source_back_to_new_for_you_once_watching_resumes() {
    let db = TestDatabase::new();
    faded_source(&db, "@faded");
    (0..5).for_each(|i| {
        publish(&db, "@faded", &format!("resumed{i}"), 24 + i, Watch::Played);
    });
    publish(&db, "@faded", "new", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["new"]);
}

#[tokio::test]
async fn it_should_put_the_wildcard_third_in_new_for_you() {
    let db = TestDatabase::new();
    followed_with_fresh(&db, 3);
    rarely_watch(&db, "@rare");
    publish(&db, "@rare", "wildcard", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["pick1", "pick2", "wildcard", "pick3"]);
}

#[tokio::test]
async fn it_should_list_no_wildcard_if_fewer_than_2_picks() {
    let db = TestDatabase::new();
    followed_with_fresh(&db, 1);
    rarely_watch(&db, "@rare");
    publish(&db, "@rare", "wildcard", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["pick1"]);
}

#[tokio::test]
async fn it_should_never_pick_the_wildcard_from_a_never_watched_source() {
    let db = TestDatabase::new();
    followed_with_fresh(&db, 2);
    ignore_source(&db, "@never");
    publish(&db, "@never", "never", 18, Watch::No);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["pick1", "pick2"]);
}

#[tokio::test]
async fn it_should_rotate_the_wildcard_with_the_latest_visit() {
    let db = TestDatabase::new();
    followed_with_fresh(&db, 2);
    rarely_watch(&db, "@rare");
    publish(&db, "@rare", "first", 10, Watch::No);
    publish(&db, "@rare", "second", 20, Watch::No);
    publish(&db, "@rare", "third", 30, Watch::No);
    let visit_repository = SqliteHomeVisitRepository::new(db.database());
    (0..4).for_each(|_| {
        visit_repository.insert(watched_timestamp()).unwrap();
    });

    let in_visit_4 = new_for_you_ids(&db).await;
    visit_repository.insert(watched_timestamp()).unwrap();
    let in_visit_5 = new_for_you_ids(&db).await;

    assert_eq!(
        (in_visit_4, in_visit_5),
        (
            vec!["pick1".to_string(), "pick2".into(), "second".into()],
            vec!["pick1".to_string(), "pick2".into(), "third".into()],
        )
    );
}

#[tokio::test]
async fn it_should_never_pick_a_fatigued_out_wildcard() {
    let db = TestDatabase::new();
    followed_with_fresh(&db, 2);
    rarely_watch(&db, "@rare");
    let ignored = publish(&db, "@rare", "ignored", 18, Watch::No);
    show_in_visits(&db, &ignored, 8);

    let new_for_you = new_for_you_ids(&db).await;

    assert_eq!(new_for_you, ["pick1", "pick2"]);
}

#[tokio::test]
async fn it_should_explain_a_pick_by_its_source_watched_share() {
    let db = TestDatabase::new();
    history(&db, "@followed", 4);
    publish(&db, "@followed", "new", 18, Watch::No);

    let reasons = new_for_you_reasons(&db).await;

    assert_eq!(
        reasons,
        [NewForYouReasonResponse {
            kind: "high_affinity".to_string(),
            watched_share: Some(0.8),
        }]
    );
}

#[tokio::test]
async fn it_should_explain_a_pick_as_fresh_from_a_followed_source() {
    let db = TestDatabase::new();
    history(&db, "@followed", 2);
    publish(&db, "@followed", "new", 18, Watch::No);

    let reasons = new_for_you_reasons(&db).await;

    assert_eq!(
        reasons,
        [NewForYouReasonResponse {
            kind: "fresh_from_followed".to_string(),
            watched_share: None,
        }]
    );
}

#[tokio::test]
async fn it_should_explain_the_wildcard() {
    let db = TestDatabase::new();
    followed_with_fresh(&db, 2);
    rarely_watch(&db, "@rare");
    publish(&db, "@rare", "wildcard", 18, Watch::No);

    let reasons = new_for_you_reasons(&db).await;

    assert_eq!(
        reasons[2],
        NewForYouReasonResponse {
            kind: "wildcard".to_string(),
            watched_share: None,
        }
    );
}

#[tokio::test]
async fn it_should_sink_a_video_ignored_across_visits() {
    let db = TestDatabase::new();
    publish_quick(&db, "@somechannel", "other", 18);
    let ignored = publish_quick(&db, "@somechannel", "ignored", 17);

    let before = home_ids(&db).await.quick_watches;
    show_in_visits(&db, &ignored, 4);
    let after = home_ids(&db).await.quick_watches;

    assert_eq!(
        (before, after),
        (
            vec!["ignored".to_string(), "other".into()],
            vec!["other".to_string(), "ignored".into()],
        )
    );
}

#[tokio::test]
async fn it_should_leave_a_fatigued_out_video_out_of_ranked_rows_but_in_latest() {
    let db = TestDatabase::new();
    let ignored = publish_quick(&db, "@somechannel", "ignored", 18);
    categorize_channel(&db, "Chess", "@somechannel");
    show_in_visits(&db, &ignored, 8);

    let home = home_ids(&db).await;

    assert_eq!(
        home,
        HomeIds {
            latest: vec!["ignored".to_string()],
            ..HomeIds::default()
        }
    );
}

#[tokio::test]
async fn it_should_reset_fatigue_once_the_video_is_played() {
    let db = TestDatabase::new();
    let video = publish_quick(&db, "@somechannel", "replayed", 18);
    show_in_visits(&db, &video, 8);
    SqliteVideoRepository::new(db.database())
        .update(&Video {
            watch: WatchState {
                last_played_at: Some(watched_timestamp() - chrono::Duration::minutes(30)),
                ..WatchState::unwatched()
            },
            ..video
        })
        .unwrap();

    let home = home_ids(&db).await;

    assert_eq!(home.quick_watches, ["replayed"]);
}

#[tokio::test]
async fn it_should_leave_an_abandoned_video_out_of_continue_watching_and_ranked_rows() {
    let db = TestDatabase::new();
    let published_at = watched_timestamp() - chrono::Duration::days(5);
    let video = Video {
        watch: WatchState {
            position: PlaybackPosition::new(720).unwrap(),
            last_played_at: Some(watched_timestamp() - chrono::Duration::days(4)),
            ..WatchState::unwatched()
        },
        ..lasting("abandoned", 10800, published_at)
    };
    save_published(&db, "@somechannel", &video, published_at);
    categorize_channel(&db, "Chess", "@somechannel");

    let home = home_ids(&db).await;

    assert_eq!(
        home,
        HomeIds {
            latest: vec!["abandoned".to_string()],
            ..HomeIds::default()
        }
    );
}

#[tokio::test]
async fn it_should_cap_continue_watching_at_3() {
    let db = TestDatabase::new();
    (1..=4).for_each(|days| {
        save_started(&db, &format!("started{days}"), days);
    });

    let home = home_ids(&db).await;

    assert_eq!(home.continue_watching, ["started1", "started2", "started3"]);
}

#[tokio::test]
async fn it_should_leave_videos_not_played_for_5_days_out_of_continue_watching() {
    let db = TestDatabase::new();
    save_started(&db, "four-days", 4);
    save_started(&db, "six-days", 6);

    let home = home_ids(&db).await;

    assert_eq!(home.continue_watching, ["four-days"]);
}

#[tokio::test]
async fn it_should_leave_fatigued_out_videos_out_of_continue_watching() {
    let db = TestDatabase::new();
    save_started(&db, "kept", 1);
    let ignored = save_started(&db, "ignored", 1);
    show_in_visits(&db, &ignored, 8);

    let home = home_ids(&db).await;

    assert_eq!(home.continue_watching, ["kept"]);
}

#[tokio::test]
async fn it_should_order_quick_watches_by_score() {
    let db = TestDatabase::new();
    follow(&db, "@liked");
    publish_quick(&db, "@liked", "liked-older", 200);
    publish_quick(&db, "@meh", "meh-newer", 190);

    let home = home_ids(&db).await;

    assert_eq!(home.quick_watches, ["liked-older", "meh-newer"]);
}

#[tokio::test]
async fn it_should_order_quick_watches_with_equal_scores_by_sync_time() {
    let db = TestDatabase::new();
    let published_at = watched_timestamp() - chrono::Duration::hours(18);
    [("synced-first", 2), ("synced-last", 1)]
        .iter()
        .for_each(|(youtube_id, hours_ago)| {
            let synced_at = watched_timestamp() - chrono::Duration::hours(*hours_ago);
            let video = lasting(youtube_id, 600, synced_at);
            save_published(&db, "@somechannel", &video, published_at);
        });

    let home = home_ids(&db).await;

    assert_eq!(home.quick_watches, ["synced-last", "synced-first"]);
}

#[tokio::test]
async fn it_should_order_category_section_videos_by_score() {
    let db = TestDatabase::new();
    follow(&db, "@liked");
    publish_quick(&db, "@liked", "liked-older", 200);
    publish_quick(&db, "@meh", "meh-newer", 190);
    let category = named_category("Chess", &[channel_member("@liked")]);
    SqliteCategoryRepository::new(db.database())
        .insert(&category)
        .unwrap();
    categorize_source(&db, &channel_member("@liked"), &[&category]);
    categorize_source(&db, &channel_member("@meh"), &[&category]);

    let home = home_ids(&db).await;

    assert_eq!(
        home.categories
            .into_iter()
            .map(|(_, videos)| videos[..2].to_vec())
            .collect::<Vec<_>>(),
        [["liked-older", "meh-newer"]]
    );
}

#[tokio::test]
async fn it_should_not_count_fatigued_out_videos_when_ranking_categories() {
    let db = TestDatabase::new();
    (1..=3).for_each(|i| {
        let video = publish_quick(&db, "@ignored", &format!("ignored{i}"), 18);
        if i > 1 {
            show_in_visits(&db, &video, 8);
        }
    });
    publish_quick(&db, "@wanted", "wanted1", 18);
    publish_quick(&db, "@wanted", "wanted2", 19);
    categorize_channel(&db, "Art", "@ignored");
    categorize_channel(&db, "Zoo", "@wanted");

    let home = home_ids(&db).await;

    assert_eq!(
        home.categories
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>(),
        ["Zoo", "Art"]
    );
}

#[tokio::test]
async fn it_should_not_repeat_a_new_for_you_video_below() {
    let db = TestDatabase::new();
    follow(&db, "@followed");
    publish_quick(&db, "@followed", "fresh", 18);
    categorize_channel(&db, "Chess", "@followed");

    let home = home_ids(&db).await;

    assert_eq!(
        (
            home.new_for_you,
            home.quick_watches,
            home.categories
                .into_iter()
                .flat_map(|(_, videos)| videos)
                .chain(home.latest)
                .filter(|id| id == "fresh")
                .count()
        ),
        (vec!["fresh".to_string()], Vec::new(), 0)
    );
}

#[tokio::test]
async fn it_should_keep_latest_videos_chronological_whatever_their_score() {
    let db = TestDatabase::new();
    follow(&db, "@liked");
    let older = watched_timestamp() - chrono::Duration::days(9);
    let newer = watched_timestamp() - chrono::Duration::days(8);
    save_published(&db, "@liked", &lasting("liked-older", 3600, older), older);
    save_published(&db, "@meh", &lasting("meh-newer", 3600, newer), newer);

    let home = home_ids(&db).await;

    assert_eq!(home.latest[..2], ["meh-newer", "liked-older"]);
}

#[tokio::test]
async fn it_should_leave_new_for_you_empty_if_turned_off() {
    let db = TestDatabase::new();
    follow(&db, "@followed");
    publish_quick(&db, "@followed", "fresh", 18);
    save_preferences(
        &db,
        Preferences {
            home_show_new_for_you: false,
            ..Preferences::default()
        },
    );

    let home = home_ids(&db).await;

    assert_eq!(
        (home.new_for_you, home.quick_watches),
        (Vec::new(), vec!["fresh".to_string()])
    );
}

#[tokio::test]
async fn it_should_retry_a_failed_tagging() {
    let db = TestDatabase::new();
    let video_repository = SqliteVideoRepository::new(db.database());
    let video = Video {
        tagging: StepState::pending().give_up(fixed_timestamp() - Duration::days(1)),
        ..new_video(
            YoutubeVideoId::new("vid1").unwrap(),
            "My Video",
            fixed_timestamp(),
        )
    };
    video_repository.insert(&video).unwrap();

    let response = retry_video(
        State(video_retrier(&db)),
        Path(video.id.as_str().to_string()),
    )
    .await;

    assert_eq!(response, Ok(StatusCode::NO_CONTENT));
    assert_eq!(
        video_repository.find(&video.id).unwrap(),
        Some(Video {
            version: 1,
            updated_at: fixed_timestamp(),
            tagging: StepState::pending(),
            ..video
        })
    );
}

#[tokio::test]
async fn it_should_list_tagged_videos_under_their_mood_rows_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_channel(&db, "@talks");
    (1..=3).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));
    (4..=6).for_each(|i| seed_mood_video(&db, "@talks", &format!("f{i}"), i, Mood::Focus));

    let home = home_ids(&db).await;

    assert_eq!(
        (home.listen, home.focus),
        (ids(&["l3", "l2", "l1"]), ids(&["f6", "f5", "f4"]))
    );
}

#[tokio::test]
async fn it_should_leave_light_and_watched_videos_out_of_mood_rows_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_channel(&db, "@talks");
    (1..=3).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));
    seed_mood_video(&db, "@talks", "light", 4, Mood::Light);
    let watched = downloaded_video("seen", "seen", None, 5)
        .mark_watched(watched_timestamp(), WatchedVia::Manual);
    seed_tagged(&db, "@talks", &watched, 5, Some(Mood::Listen), &[]);

    let home = home_ids(&db).await;

    assert_eq!(
        (home.listen, home.focus),
        (ids(&["l3", "l2", "l1"]), ids(&[]))
    );
}

#[tokio::test]
async fn it_should_not_repeat_a_continue_watching_video_in_a_mood_row_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_channel(&db, "@talks");
    (1..=3).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));
    let started = started_video(
        "started",
        "Started",
        120,
        watched_timestamp() - Duration::days(1),
    );
    seed_tagged(&db, "@talks", &started, 4, Some(Mood::Listen), &[]);

    let home = home_ids(&db).await;

    assert_eq!(
        (home.continue_watching, home.listen),
        (ids(&["started"]), ids(&["l3", "l2", "l1"]))
    );
}

#[tokio::test]
async fn it_should_cap_a_mood_row_at_6_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_channel(&db, "@talks");
    (1..=8).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));

    let home = home_ids(&db).await;

    assert_eq!(home.listen, ids(&["l8", "l7", "l6", "l5", "l4", "l3"]));
}

#[tokio::test]
async fn it_should_give_an_untagged_video_its_channels_dominant_mood_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_channel(&db, "@talks");
    (1..=5).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));
    seed_video_of(&db, "@talks", &downloaded_video("new", "new", None, 6), 6);

    let home = home_ids(&db).await;

    assert_eq!(home.listen, ids(&["new", "l5", "l4", "l3", "l2", "l1"]));
}

#[tokio::test]
async fn it_should_leave_a_mood_row_empty_with_fewer_than_3_own_moods_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_channel(&db, "@talks");
    (1..=2).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));

    let home = home_ids(&db).await;

    assert_eq!(home.listen, ids(&[]));
}

#[tokio::test]
async fn it_should_drop_categories_and_quick_watches_while_a_mood_row_shows_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_category_and_quick_watch(&db);
    (1..=3).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));

    let home = home_ids(&db).await;

    assert_eq!(
        (home.listen, home.categories, home.quick_watches),
        (ids(&["l3", "l2", "l1"]), vec![], ids(&[]))
    );
}

#[tokio::test]
async fn it_should_keep_categories_and_quick_watches_while_no_mood_row_shows_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_category_and_quick_watch(&db);

    let home = home_ids(&db).await;

    assert_eq!(
        (home.listen, home.categories, home.quick_watches),
        (
            ids(&[]),
            vec![("Chess".to_string(), ids(&["@chess2", "@chess1"]))],
            ids(&["short"])
        )
    );
}

#[tokio::test]
async fn it_should_list_no_mood_rows_if_ai_is_off_on_home() {
    let db = TestDatabase::new();
    save_preferences(&db, Preferences::default());
    seed_channel(&db, "@talks");
    (1..=3).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));

    let home = home_ids(&db).await;

    assert_eq!((home.listen, home.focus), (ids(&[]), ids(&[])));
}

#[tokio::test]
async fn it_should_list_the_same_home_as_untagged_videos_if_ai_is_off_on_home() {
    let tagged = TestDatabase::new();
    let untagged = TestDatabase::new();
    save_preferences(&tagged, Preferences::default());
    save_preferences(&untagged, Preferences::default());
    seed_channel(&tagged, "@talks");
    seed_channel(&untagged, "@talks");
    (1..=4).for_each(|i| {
        let video = video_lasting(&format!("l{i}"), &format!("Talk {i}"), Some(600), i);
        seed_tagged(&tagged, "@talks", &video, i, Some(Mood::Listen), &["chess"]);
        seed_video_of(&untagged, "@talks", &video, i);
    });

    let home_tagged = home(home_video_searcher(&tagged)).await.unwrap();
    let home_untagged = home(home_video_searcher(&untagged)).await.unwrap();

    let quick_watches: Vec<String> = home_untagged
        .quick_watches
        .iter()
        .map(|video| video.youtube_id.clone())
        .collect();
    assert_eq!(
        (home_tagged, quick_watches),
        (home_untagged, ids(&["l4", "l3", "l2", "l1"]))
    );
}

#[tokio::test]
async fn it_should_list_no_mood_rows_if_moods_are_turned_off_on_home() {
    let db = TestDatabase::new();
    save_preferences(
        &db,
        Preferences {
            home_show_moods: false,
            ..ai_on_preferences()
        },
    );
    seed_channel(&db, "@talks");
    (1..=3).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));

    let home = home_ids(&db).await;

    assert_eq!((home.listen, home.focus), (ids(&[]), ids(&[])));
}

#[tokio::test]
async fn it_should_keep_latest_videos_newest_first_while_mood_rows_show_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_channel(&db, "@talks");
    (1..=3).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));
    seed_video_of(&db, "@talks", &downloaded_video("new1", "new1", None, 4), 4);
    seed_video_of(&db, "@talks", &downloaded_video("new2", "new2", None, 5), 5);

    let home = home_ids(&db).await;

    assert_eq!(home.latest, ids(&["new2", "new1"]));
}

#[tokio::test]
async fn it_should_rank_a_followed_topic_above_the_rest_of_its_channel_on_home() {
    let db = TestDatabase::new();
    ai_on_without_new_for_you(&db);
    seed_topic_history(&db);
    seed_published(
        &db,
        "other",
        3,
        watched_timestamp(),
        Some(Mood::Listen),
        &["cooking"],
    );
    seed_published(
        &db,
        "liked",
        2,
        watched_timestamp(),
        Some(Mood::Listen),
        &["chess"],
    );
    seed_published(
        &db,
        "plain",
        4,
        watched_timestamp(),
        Some(Mood::Listen),
        &[],
    );

    let home = home_ids(&db).await;

    assert_eq!(home.listen, ids(&["liked", "plain", "other"]));
}

#[tokio::test]
async fn it_should_rank_by_source_affinity_if_ai_is_off_on_home() {
    let db = TestDatabase::new();
    seed_topic_history(&db);
    seed_published(
        &db,
        "other",
        3,
        watched_timestamp(),
        Some(Mood::Listen),
        &["cooking"],
    );
    seed_published(
        &db,
        "liked",
        2,
        watched_timestamp(),
        Some(Mood::Listen),
        &["chess"],
    );

    let home = home(home_video_searcher(&db)).await.unwrap();

    assert_eq!(
        home.new_for_you
            .into_iter()
            .map(|video| video.youtube_id)
            .collect::<Vec<String>>(),
        ids(&["other", "liked"])
    );
}

#[tokio::test]
async fn it_should_explain_a_mood_card_by_its_topic_on_home() {
    let db = TestDatabase::new();
    ai_on_without_new_for_you(&db);
    seed_topic_history(&db);
    (1..=3).for_each(|i| {
        seed_published(
            &db,
            &format!("l{i}"),
            i,
            watched_timestamp(),
            Some(Mood::Listen),
            &["chess"],
        )
    });

    let home = home(home_video_searcher(&db)).await.unwrap();

    assert_eq!(
        home.listen.into_iter().next().map(|video| video.reason),
        Some(MoodReasonResponse {
            kind: "topic_affinity".to_string(),
            watched_share: None
        })
    );
}

#[tokio::test]
async fn it_should_explain_a_mood_card_by_its_sources_watched_share_on_home() {
    let db = TestDatabase::new();
    ai_on_without_new_for_you(&db);
    seed_channel(&db, "@talks");
    (1..=6).for_each(|i| seed_history_video(&db, &format!("w{i}"), i, true, &[]));
    (1..=3).for_each(|i| {
        seed_published(
            &db,
            &format!("l{i}"),
            10 + i,
            watched_timestamp(),
            Some(Mood::Listen),
            &[],
        )
    });

    let home = home(home_video_searcher(&db)).await.unwrap();

    assert_eq!(
        home.listen.into_iter().next().map(|video| video.reason),
        Some(MoodReasonResponse {
            kind: "high_affinity".to_string(),
            watched_share: Some(1.0)
        })
    );
}

#[tokio::test]
async fn it_should_explain_a_mood_card_by_its_mood_on_home() {
    let db = TestDatabase::new();
    ai_on(&db);
    seed_channel(&db, "@talks");
    (1..=3).for_each(|i| seed_mood_video(&db, "@talks", &format!("l{i}"), i, Mood::Listen));

    let home = home(home_video_searcher(&db)).await.unwrap();

    assert_eq!(
        home.listen.into_iter().next().map(|video| video.reason),
        Some(MoodReasonResponse {
            kind: "mood".to_string(),
            watched_share: None
        })
    );
}

#[tokio::test]
async fn it_should_measure_a_topic_against_the_tagged_videos_of_its_source_on_home() {
    let db = TestDatabase::new();
    ai_on_without_new_for_you(&db);
    seed_channel(&db, "@talks");
    (1..=6).for_each(|i| seed_history_video(&db, &format!("chess{i}"), i, true, &["chess"]));
    (7..=12).for_each(|i| {
        let untagged = downloaded_video(&format!("untagged{i}"), "untagged", None, i);
        seed_video_of(&db, "@talks", &untagged, i);
        save_published_at(&db, &untagged, watched_timestamp() - Duration::days(14), i);
    });
    (1..=3).for_each(|i| {
        seed_published(
            &db,
            &format!("l{i}"),
            20 + i,
            watched_timestamp(),
            Some(Mood::Listen),
            &["chess"],
        )
    });

    let home = home(home_video_searcher(&db)).await.unwrap();

    assert_eq!(
        home.listen.into_iter().next().map(|video| video.reason),
        Some(MoodReasonResponse {
            kind: "mood".to_string(),
            watched_share: None
        })
    );
}

async fn favorite(video_favoriter: VideoFavoriter, id: &str) -> Result<StatusCode, ApiError> {
    favorite_video(State(video_favoriter), Path(id.to_string())).await
}

async fn unfavorite(video_favoriter: VideoFavoriter, id: &str) -> Result<StatusCode, ApiError> {
    unfavorite_video(State(video_favoriter), Path(id.to_string())).await
}

async fn favorites(video_searcher: VideoSearcher) -> Result<Vec<CategoryVideoResponse>, ApiError> {
    list_favorite_videos(State(video_searcher))
        .await
        .map(|Json(videos)| videos)
}

async fn list_categories_of(
    video_category_choice_searcher: VideoCategoryChoiceSearcher,
    id: &str,
) -> Result<VideoCategoriesResponse, ApiError> {
    list_video_categories(State(video_category_choice_searcher), Path(id.to_string()))
        .await
        .map(|Json(body)| body)
}

/// A choice searcher over every SQLite repository of `db`.
fn video_category_choice_searcher(db: &TestDatabase) -> VideoCategoryChoiceSearcher {
    video_category_choice_searcher_on(&|| db.database())
}

fn video_category_choice_searcher_on(
    database: &dyn Fn() -> Database,
) -> VideoCategoryChoiceSearcher {
    VideoCategoryChoiceSearcher::new(
        Arc::new(SqliteVideoRepository::new(database())),
        Arc::new(video_owner_finder(database)),
        Arc::new(SqliteCategoryRepository::new(database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(database())),
    )
}

async fn set_category_of(
    db: &TestDatabase,
    id: &str,
    category_id: &str,
    request: SetVideoCategoryRequest,
) -> Result<VideoCategoriesResponse, ApiError> {
    let database = || db.database();
    set_category_with(
        video_category_editor(&database),
        video_category_choice_searcher_on(&database),
        id,
        category_id,
        request,
    )
    .await
}

async fn set_category_with(
    video_category_editor: VideoCategoryEditor,
    video_category_choice_searcher: VideoCategoryChoiceSearcher,
    id: &str,
    category_id: &str,
    request: SetVideoCategoryRequest,
) -> Result<VideoCategoriesResponse, ApiError> {
    set_video_category(
        State(video_category_editor),
        State(video_category_choice_searcher),
        Path((id.to_string(), category_id.to_string())),
        Json(request),
    )
    .await
    .map(|Json(body)| body)
}

/// A video discarder over the video and task repositories a test asserts on;
/// the remaining ports are SQLite ones of `db`, at `fixed_timestamp()`.
fn video_discarder(
    db: &TestDatabase,
    video_repository: Arc<dyn VideoRepository>,
    task_repository: Arc<dyn TaskRepository>,
) -> VideoDiscarder {
    let clock = Arc::new(FixedClock(fixed_timestamp()));
    VideoDiscarder::new(
        video_repository,
        Arc::new(video_owner_finder(&|| db.database())),
        task_repository,
        Arc::new(SqliteEventPublisher::new(db.database(), clock.clone())),
        clock.clone(),
        VideoFavoriter::new(Arc::new(SqliteVideoRepository::new(db.database())), clock),
    )
}

/// A video retrier over every SQLite repository `db` opens, at
/// `fixed_timestamp()`.
fn video_retrier(db: &TestDatabase) -> VideoRetrier {
    VideoRetrier::new(
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FixedClock(fixed_timestamp())),
    )
}

/// A video category editor over every SQLite repository `database`
/// opens, at `fixed_timestamp()`.
fn video_category_editor(database: &dyn Fn() -> Database) -> VideoCategoryEditor {
    let clock = Arc::new(FixedClock(fixed_timestamp()));
    VideoCategoryEditor::new(
        Arc::new(SqliteVideoRepository::new(database())),
        Arc::new(video_owner_finder(database)),
        Arc::new(SqliteCategoryRepository::new(database())),
        Arc::new(SqliteChannelRepository::new(database())),
        Arc::new(SqlitePlaylistRepository::new(database())),
        Arc::new(SqliteChannelVideoRepository::new(database())),
        Arc::new(SqlitePlaylistVideoRepository::new(database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(database())),
        VideoCategoryAssigner::new(
            Arc::new(SqliteVideoRepository::new(database())),
            Arc::new(SqliteVideoCategoryVerdictRepository::new(database())),
            Arc::new(SqliteVideoCategoriesRepository::new(database())),
            Arc::new(SqliteCategoryRepository::new(database())),
            Arc::new(SqliteChannelVideoRepository::new(database())),
            Arc::new(SqlitePlaylistVideoRepository::new(database())),
            Arc::new(SqliteEventPublisher::new(database(), clock.clone())),
            Arc::new(CategoryLock::default()),
        ),
        Arc::new(SqliteTaskRepository::new(database(), clock.clone())),
        clock,
        categorization_resetter(database()),
    )
}

fn video_owner_finder(database: &dyn Fn() -> Database) -> VideoOwnerFinder {
    VideoOwnerFinder::new(
        Arc::new(SqliteChannelVideoRepository::new(database())),
        Arc::new(SqlitePlaylistVideoRepository::new(database())),
        Arc::new(SqliteChannelRepository::new(database())),
        Arc::new(SqlitePlaylistRepository::new(database())),
        "/videos",
    )
}

fn pending_task(id: i64, task: &Task) -> ScheduledTask {
    ScheduledTask {
        id,
        task: task.clone(),
        status: TaskStatus::Pending,
        retries: 0,
        run_at: fixed_timestamp(),
        created_at: fixed_timestamp(),
        updated_at: fixed_timestamp(),
        last_error: None,
    }
}

fn pending_event(id: i64, event: DomainEvent) -> ScheduledEvent {
    ScheduledEvent {
        id,
        event_type: event.event_type().to_string(),
        payload: event.payload().to_string(),
        retries: 0,
        run_at: fixed_timestamp(),
        created_at: fixed_timestamp(),
        updated_at: fixed_timestamp(),
        last_error: None,
    }
}

fn categories_changed_event(id: i64, videos: &[&Video]) -> ScheduledEvent {
    let mut video_ids: Vec<String> = videos
        .iter()
        .map(|video| video.id.as_str().to_string())
        .collect();
    video_ids.sort();
    let event = DomainEvent::VideoCategoriesChanged(VideoCategoriesChanged { video_ids });
    ScheduledEvent {
        id,
        event_type: event.event_type().to_string(),
        payload: event.payload().to_string(),
        retries: 0,
        run_at: fixed_timestamp(),
        created_at: fixed_timestamp(),
        updated_at: fixed_timestamp(),
        last_error: None,
    }
}

fn choice_response(
    category: &Category,
    belongs: bool,
    from: Option<&str>,
    verdict: Option<&str>,
) -> VideoCategoryChoiceResponse {
    VideoCategoryChoiceResponse {
        id: category.id.as_str().to_string(),
        name: category.name.as_str().to_string(),
        color: category.color.as_str().to_string(),
        belongs,
        from: from.map(str::to_string),
        verdict: verdict.map(str::to_string),
    }
}

/// A searcher for tests whose request is rejected before reaching it. Its
/// repositories sit on an unmigrated in-memory database, so a request that
/// wrongly got through would fail loudly instead of passing.
fn any_video_searcher() -> VideoSearcher {
    VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(unused_connection())),
        Arc::new(SqlitePlaylistVideoRepository::new(unused_connection())),
        Arc::new(SqliteChannelRepository::new(unused_connection())),
        Arc::new(SqliteChannelVideoRepository::new(unused_connection())),
        Arc::new(SqliteVideoRepository::new(unused_connection())),
        Arc::new(SqliteVideoMetadataRepository::new(unused_connection())),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(SqliteCategoryRepository::new(unused_connection())),
        any_category_video_collector(),
        Arc::new(SqlitePreferencesRepository::new(unused_connection())),
        Arc::new(SqliteVideoSummaryRepository::new(unused_connection())),
        home_signals_reader(unused_connection(), fixed_timestamp()),
    )
}

/// An updater for tests whose request is rejected before reaching it, on
/// an unmigrated in-memory database like `any_video_searcher`.
fn any_video_watch_state_updater() -> VideoWatchStateUpdater {
    VideoWatchStateUpdater::new(
        Arc::new(SqliteVideoRepository::new(unused_connection())),
        Arc::new(SqliteChannelRepository::new(unused_connection())),
        Arc::new(SqliteChannelVideoRepository::new(unused_connection())),
        Arc::new(SqlitePlaylistRepository::new(unused_connection())),
        Arc::new(SqlitePlaylistVideoRepository::new(unused_connection())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(unused_connection())),
        any_category_video_collector(),
        video_play_recorder(unused_connection(), watched_timestamp()),
    )
}

/// A reader for tests whose request is rejected before reaching it, on
/// an unmigrated in-memory database like `any_video_searcher`.
fn any_subtitle_reader() -> SubtitleReader {
    SubtitleReader::new(
        Arc::new(SqliteVideoRepository::new(unused_connection())),
        Arc::new(VideoOwnerFinder::new(
            Arc::new(SqliteChannelVideoRepository::new(unused_connection())),
            Arc::new(SqlitePlaylistVideoRepository::new(unused_connection())),
            Arc::new(SqliteChannelRepository::new(unused_connection())),
            Arc::new(SqlitePlaylistRepository::new(unused_connection())),
            VIDEOS_ROOT,
        )),
        Arc::new(FakeVideoFileRepository::default()),
    )
}

/// A reader on `db` like the repositories each test seeds, reading
/// subtitle files from `video_file_repository`.
fn subtitle_reader(
    db: &TestDatabase,
    video_file_repository: FakeVideoFileRepository,
) -> SubtitleReader {
    SubtitleReader::new(
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(VideoOwnerFinder::new(
            Arc::new(SqliteChannelVideoRepository::new(db.database())),
            Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
            Arc::new(SqliteChannelRepository::new(db.database())),
            Arc::new(SqlitePlaylistRepository::new(db.database())),
            VIDEOS_ROOT,
        )),
        Arc::new(video_file_repository),
    )
}

/// The collector the searcher and updater read category videos through,
/// on `db` like the repositories each test seeds.
fn category_video_collector(db: &TestDatabase) -> CategoryVideoCollector {
    CategoryVideoCollector::new(
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
    )
}

/// A collector on an unmigrated in-memory database, like
/// `any_video_searcher`.
fn any_category_video_collector() -> CategoryVideoCollector {
    CategoryVideoCollector::new(
        Arc::new(SqliteChannelRepository::new(unused_connection())),
        Arc::new(SqliteChannelVideoRepository::new(unused_connection())),
        Arc::new(SqlitePlaylistRepository::new(unused_connection())),
        Arc::new(SqlitePlaylistVideoRepository::new(unused_connection())),
        Arc::new(SqliteVideoRepository::new(unused_connection())),
        Arc::new(SqliteVideoCategoriesRepository::new(unused_connection())),
    )
}

fn unused_connection() -> crate::infrastructure::shared::sqlite_connection::Database {
    crate::infrastructure::shared::sqlite_connection::Database::single(
        Connection::open_in_memory().unwrap(),
    )
}

fn save_playlist_video(
    video_repository: &dyn VideoRepository,
    playlist_video_repository: &dyn PlaylistVideoRepository,
    playlist_id: &str,
    video: &Video,
) {
    // A video tracked by two sources is stored once, as last seeded.
    video_repository.delete(&video.id).unwrap();
    video_repository.insert(video).unwrap();
    playlist_video_repository
        .save(&PlaylistVideo::create(
            PlaylistId::new(playlist_id).unwrap(),
            video.id.clone(),
            0,
            fixed_timestamp(),
        ))
        .unwrap();
}

fn save_channel_video(
    video_repository: &dyn VideoRepository,
    channel_video_repository: &dyn ChannelVideoRepository,
    handle: &str,
    video: &Video,
    position: i64,
) {
    // A video tracked by two sources is stored once, as last seeded.
    video_repository.delete(&video.id).unwrap();
    video_repository.insert(video).unwrap();
    channel_video_repository
        .save(&ChannelVideo::create(
            ChannelHandle::new(handle).unwrap(),
            video.id.clone(),
            position,
            fixed_timestamp(),
        ))
        .unwrap();
}

/// Saves `count` downloaded videos to playlist `PL1`, video `i` created
/// `i` seconds after the epoch so recency order is the reverse of `i`.
fn save_numbered_playlist_videos(
    video_repository: &dyn VideoRepository,
    playlist_video_repository: &dyn PlaylistVideoRepository,
    count: i64,
) {
    for i in 0..count {
        save_playlist_video(
            video_repository,
            playlist_video_repository,
            "PL1",
            &downloaded_video(&format!("vid{i}"), &format!("Video {i}"), None, i),
        );
    }
}

/// Saves `count` started videos to playlist `PL1`, video `i` last played `i`
/// seconds before `watched_timestamp()` so last played order follows `i`.
fn save_numbered_started_playlist_videos(
    video_repository: &dyn VideoRepository,
    playlist_video_repository: &dyn PlaylistVideoRepository,
    count: i64,
) {
    for i in 0..count {
        save_playlist_video(
            video_repository,
            playlist_video_repository,
            "PL1",
            &started_video(
                &format!("vid{i}"),
                &format!("Video {i}"),
                120,
                watched_timestamp() - Duration::seconds(i),
            ),
        );
    }
}

fn numbered_started_videos(numbers: impl Iterator<Item = i64>) -> Vec<HomeVideoResponse> {
    numbers
        .map(|i| HomeVideoResponse {
            position_seconds: 120,
            in_progress: true,
            ..home_video_response(&format!("vid{i}"), &format!("Video {i}"), playlist_source())
        })
        .collect()
}

fn numbered_latest_videos(numbers: impl Iterator<Item = i64>) -> Vec<HomeVideoResponse> {
    numbers
        .map(|i| home_video_response(&format!("vid{i}"), &format!("Video {i}"), playlist_source()))
        .collect()
}

fn short_video_response(i: i64) -> HomeVideoResponse {
    HomeVideoResponse {
        duration_seconds: Some(600),
        ..home_video_response(
            &format!("short{i}"),
            &format!("Short {i}"),
            playlist_source(),
        )
    }
}

fn empty_home() -> HomeResponse {
    HomeResponse {
        new_for_you: vec![],
        continue_watching: vec![],
        categories: vec![],
        quick_watches: vec![],
        latest: vec![],
        listen: vec![],
        focus: vec![],
    }
}

fn game_chapters() -> Vec<VideoChapter> {
    vec![
        VideoChapter {
            start_seconds: 0,
            end_seconds: 1037,
            title: "Game 1".to_string(),
        },
        VideoChapter {
            start_seconds: 1037,
            end_seconds: 2201,
            title: "Game 2".to_string(),
        },
    ]
}

fn game_chapter_responses() -> Vec<ChapterResponse> {
    vec![
        ChapterResponse {
            start_seconds: 0,
            end_seconds: 1037,
            title: "Game 1".to_string(),
        },
        ChapterResponse {
            start_seconds: 1037,
            end_seconds: 2201,
            title: "Game 2".to_string(),
        },
    ]
}

/// `Video::create` with the id `rec-<youtube_id>`, so responses
/// can be expected without reading it back.
fn new_video(youtube_id: YoutubeVideoId, title: &str, now: DateTime<Utc>) -> Video {
    Video {
        id: VideoId::new(format!("rec-{}", youtube_id.as_str())).unwrap(),
        ..Video::create(youtube_id, title, now)
    }
}

/// A video downloaded at `fixed_timestamp()`, lasting 40 minutes, unwatched
/// and saved at `position_seconds`.
fn forty_minute_video_at(youtube_id: &str, title: &str, position_seconds: i64) -> Video {
    Video {
        watch: WatchState {
            position: PlaybackPosition::new(position_seconds).unwrap(),
            ..WatchState::unwatched()
        },
        ..new_video(
            YoutubeVideoId::new(youtube_id).unwrap(),
            title,
            fixed_timestamp(),
        )
        .mark_downloaded(
            Quality::High,
            format!("{title}.mp4"),
            None,
            Some(2400),
            fixed_timestamp(),
        )
    }
}

fn pending_video_response(youtube_id: &str, title: &str) -> VideoResponse {
    VideoResponse {
        id: format!("rec-{youtube_id}"),
        youtube_id: youtube_id.to_string(),
        title: title.to_string(),
        status: "PENDING".to_string(),
        steps: steps_with_download("PENDING"),
        quality: None,
        filename: None,
        thumbnail_filename: None,
        duration_seconds: None,
        created_at: fixed_timestamp(),
        updated_at: fixed_timestamp(),
        watched: false,
        position_seconds: 0,
        in_progress: false,
        synced_at: None,
        published_at: None,
        channel_name: None,
        subtitle_language: None,
        chapters: vec![],
        summary: None,
        episode: None,
        favorite: false,
        kept: false,
    }
}

fn downloaded_video_response(youtube_id: &str, title: &str) -> VideoResponse {
    VideoResponse {
        status: "DOWNLOADED".to_string(),
        steps: steps_with_download("DONE"),
        quality: Some("high".to_string()),
        filename: Some(format!("{title}.mp4")),
        synced_at: Some(fixed_timestamp()),
        ..pending_video_response(youtube_id, title)
    }
}

/// Every step Pending but the download, `download_status`.
fn steps_with_download(download_status: &str) -> VideoStepsResponse {
    VideoStepsResponse {
        download: step(download_status),
        thumbnail: step("PENDING"),
        subtitles: step("PENDING"),
        chapters: step("PENDING"),
        quality: step("PENDING"),
        summary: step("PENDING"),
        categorization: step("PENDING"),
    }
}

fn step(status: &str) -> StepResponse {
    StepResponse {
        status: status.to_string(),
        failed_attempts: 0,
        next_attempt_at: None,
        failure: None,
    }
}

fn home_video_response(
    youtube_id: &str,
    title: &str,
    source: HomeVideoSourceResponse,
) -> HomeVideoResponse {
    HomeVideoResponse {
        id: format!("rec-{youtube_id}"),
        youtube_id: youtube_id.to_string(),
        title: title.to_string(),
        thumbnail_filename: None,
        duration_seconds: None,
        watched: false,
        position_seconds: 0,
        in_progress: false,
        published_at: None,
        source,
        category_ids: vec![],
        favorite: false,
    }
}

fn category_video_response(
    youtube_id: &str,
    title: &str,
    created_at_seconds: i64,
    source: HomeVideoSourceResponse,
) -> CategoryVideoResponse {
    let created_at = DateTime::<Utc>::from_timestamp(created_at_seconds, 0).unwrap();
    CategoryVideoResponse {
        id: format!("rec-{youtube_id}"),
        youtube_id: youtube_id.to_string(),
        title: title.to_string(),
        status: "DOWNLOADED".to_string(),
        steps: steps_with_download("DONE"),
        quality: Some("high".to_string()),
        filename: Some(format!("{title}.mp4")),
        thumbnail_filename: None,
        duration_seconds: None,
        created_at,
        updated_at: created_at,
        watched: false,
        position_seconds: 0,
        in_progress: false,
        synced_at: Some(created_at),
        published_at: None,
        channel_name: None,
        subtitle_language: None,
        chapters: vec![],
        summary: None,
        episode: None,
        favorite: false,
        source,
        category_ids: vec![],
    }
}

fn category_video_in(
    video: CategoryVideoResponse,
    categories: &[&Category],
) -> CategoryVideoResponse {
    CategoryVideoResponse {
        category_ids: categories
            .iter()
            .map(|category| category.id.as_str().to_string())
            .collect(),
        ..video
    }
}

fn in_categories(card: HomeVideoResponse, categories: &[&Category]) -> HomeVideoResponse {
    HomeVideoResponse {
        category_ids: categories
            .iter()
            .map(|category| category.id.as_str().to_string())
            .collect(),
        ..card
    }
}

fn category_section_response(
    category: &Category,
    videos: Vec<HomeVideoResponse>,
) -> HomeCategorySectionResponse {
    HomeCategorySectionResponse {
        id: category.id.as_str().to_string(),
        name: category.name.as_str().to_string(),
        color: category.color.as_str().to_string(),
        videos,
    }
}

/// Saves the channel `handle` with downloaded, unwatched videos created at
/// each of `created` (id `<handle><i>`, title `<name> <i>`), and a category
/// `name` holding it.
fn save_category_channel(
    db: &TestDatabase,
    name: &str,
    handle: &str,
    created: Range<i64>,
) -> Category {
    let video_repository = SqliteVideoRepository::new(db.database());
    let channel_video_repository = SqliteChannelVideoRepository::new(db.database());
    SqliteChannelRepository::new(db.database())
        .insert(&channel(handle, None))
        .unwrap();
    created.for_each(|i| {
        save_channel_video(
            &video_repository,
            &channel_video_repository,
            handle,
            &downloaded_video(&format!("{handle}{i}"), &format!("{name} {i}"), None, i),
            i,
        )
    });
    let category = named_category(name, &[channel_member(handle)]);
    SqliteCategoryRepository::new(db.database())
        .insert(&category)
        .unwrap();
    categorize_source(db, &channel_member(handle), &[&category]);
    category
}

fn save_preferences(db: &TestDatabase, preferences: Preferences) {
    SqlitePreferencesRepository::new(db.database())
        .save(&preferences)
        .unwrap();
}

/// AI and summaries on.
fn summaries_on() -> Preferences {
    Preferences {
        ai_enabled: true,
        summaries: SummarySettings {
            enabled: true,
            ..SummarySettings::default()
        },
        ..Preferences::default()
    }
}

/// Stores `SUMMARY` for `video`.
fn save_summary(db: &TestDatabase, video: &Video) {
    SqliteVideoSummaryRepository::new(db.database())
        .save(&VideoSummary::create(
            video.id.clone(),
            SummaryText::new(SUMMARY),
            &SummaryModel::default(),
            fixed_timestamp(),
        ))
        .unwrap();
}

/// Stores a category "Chess" of `members`, every one of them having it.
fn save_category_of(db: &TestDatabase, members: &[CategoryMember]) -> Category {
    let category = named_category("Chess", members);
    SqliteCategoryRepository::new(db.database())
        .insert(&category)
        .unwrap();
    members
        .iter()
        .for_each(|member| categorize_source(db, member, &[&category]));
    category
}

/// A video searcher over every SQLite repository of `db`.
fn home_video_searcher(db: &TestDatabase) -> VideoSearcher {
    VideoSearcher::new(
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqliteVideoMetadataRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(db),
        Arc::new(SqlitePreferencesRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        home_signals_reader(db.database(), watched_timestamp()),
    )
}

/// The card of video `i` saved by `save_category_channel`.
fn category_card(category: &Category, handle: &str, i: i64) -> HomeVideoResponse {
    in_categories(
        home_video_response(
            &format!("{handle}{i}"),
            &format!("{} {i}", category.name.as_str()),
            HomeVideoSourceResponse {
                id: handle.to_string(),
                ..channel_source(None)
            },
        ),
        &[category],
    )
}

/// The section of `category` listing videos `numbers` saved by
/// `save_category_channel`.
fn category_section_of(
    category: &Category,
    handle: &str,
    numbers: impl Iterator<Item = i64>,
) -> HomeCategorySectionResponse {
    category_section_response(
        category,
        numbers
            .map(|i| category_card(category, handle, i))
            .collect(),
    )
}

fn playlist_source() -> HomeVideoSourceResponse {
    HomeVideoSourceResponse {
        kind: "playlist".to_string(),
        id: "PL1".to_string(),
        name: "My Playlist".to_string(),
        path: "music".to_string(),
        avatar_filename: None,
    }
}

fn channel_source(avatar_filename: Option<&str>) -> HomeVideoSourceResponse {
    HomeVideoSourceResponse {
        kind: "channel".to_string(),
        id: "@somechannel".to_string(),
        name: "Some Channel".to_string(),
        path: "creators/somechannel".to_string(),
        avatar_filename: avatar_filename.map(str::to_string),
    }
}

fn category_with_members(members: &[CategoryMember]) -> Category {
    named_category("Chess", members)
}

fn named_category(name: &str, members: &[CategoryMember]) -> Category {
    Category::create(
        CategoryName::new(name).unwrap(),
        CategoryColor::new(CategoryColor::PALETTE[0]).unwrap(),
        fixed_timestamp(),
    )
    .with_members(members.to_vec())
}

fn channel_member(handle: &str) -> CategoryMember {
    CategoryMember::Channel(ChannelHandle::new(handle).unwrap())
}

fn playlist_member(id: &str) -> CategoryMember {
    CategoryMember::Playlist(PlaylistId::new(id).unwrap())
}

fn fixed_timestamp() -> DateTime<Utc> {
    DateTime::<Utc>::from_timestamp(1_700_000_000, 0).unwrap()
}

fn playlist(id: &str) -> Playlist {
    Playlist::create(
        PlaylistId::new(id).unwrap(),
        PlaylistName::new("My Playlist").unwrap(),
        PlaylistPath::new("music").unwrap(),
        Quality::High,
        PlaylistKind::YoutubeLinked,
        false,
        ReconcileInterval::default_interval(),
        fixed_timestamp(),
    )
}

fn channel(id: &str, avatar_filename: Option<&str>) -> Channel {
    Channel::create(
        ChannelHandle::new(id).unwrap(),
        "Some Channel",
        "UC123",
        Quality::High,
        VideoLimit::new(10).unwrap(),
        ReconcileInterval::default_interval(),
        PlaylistPath::new("creators/somechannel").unwrap(),
        avatar_filename.map(str::to_string),
        fixed_timestamp(),
    )
}

fn downloaded_video(
    youtube_id: &str,
    title: &str,
    thumbnail_filename: Option<&str>,
    created_at_seconds: i64,
) -> Video {
    let created_at = DateTime::<Utc>::from_timestamp(created_at_seconds, 0).unwrap();
    new_video(YoutubeVideoId::new(youtube_id).unwrap(), title, created_at).mark_downloaded(
        Quality::High,
        format!("{title}.mp4"),
        thumbnail_filename.map(str::to_string),
        None,
        created_at,
    )
}

/// A downloaded, unwatched video stopped at `position_seconds`, last played
/// at `last_played_at`.
fn started_video(
    youtube_id: &str,
    title: &str,
    position_seconds: i64,
    last_played_at: DateTime<Utc>,
) -> Video {
    Video {
        watch: WatchState {
            position: PlaybackPosition::new(position_seconds).unwrap(),
            last_played_at: Some(last_played_at),
            ..WatchState::unwatched()
        },
        ..downloaded_video(youtube_id, title, None, 100)
    }
}

/// A downloaded, unwatched video lasting `duration_seconds`, created
/// `created_at_seconds` after the epoch.
fn video_lasting(
    youtube_id: &str,
    title: &str,
    duration_seconds: Option<i64>,
    created_at_seconds: i64,
) -> Video {
    downloaded_video(youtube_id, title, None, created_at_seconds).lasting(duration_seconds)
}

fn video_with_duration(youtube_id: &str, duration_seconds: Option<i64>) -> Video {
    new_video(
        YoutubeVideoId::new(youtube_id).unwrap(),
        "My Video",
        fixed_timestamp(),
    )
    .mark_downloaded(
        Quality::High,
        "My Video.mp4",
        None,
        duration_seconds,
        fixed_timestamp(),
    )
}

fn video_metadata() -> VideoMetadata {
    VideoMetadata::new(
        "My Video",
        "A description\nwith two lines",
        "Some Channel",
        "Some Channel",
        published_timestamp(),
        None,
        Vec::new(),
        "vid1",
        None,
        "20231114 My Video",
        fixed_timestamp(),
    )
}

fn published_timestamp() -> DateTime<Utc> {
    DateTime::<Utc>::from_timestamp(1_600_000_000, 0).unwrap()
}

fn progress_request(position_seconds: i64) -> RecordProgressRequest {
    RecordProgressRequest {
        play_id: None,
        played_seconds: None,
        position_seconds: Some(position_seconds),
        duration_seconds: None,
        was_watched: Some(false),
    }
}

fn watched_timestamp() -> DateTime<Utc> {
    DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap()
}

async fn record_progress(
    video_watch_state_updater: VideoWatchStateUpdater,
    youtube_id: &str,
    request: RecordProgressRequest,
) -> Result<RecordProgressResponse, ApiError> {
    record_video_progress(
        State(video_watch_state_updater),
        Path(youtube_id.to_string()),
        Json(request),
    )
    .await
    .map(|Json(response)| response)
}

async fn mark_watched(
    video_watch_state_updater: VideoWatchStateUpdater,
    youtube_id: &str,
) -> Result<StatusCode, ApiError> {
    mark_video_watched(
        State(video_watch_state_updater),
        Path(youtube_id.to_string()),
    )
    .await
}

async fn list_for_playlist(
    video_searcher: VideoSearcher,
    playlist_id: &str,
) -> Result<Vec<VideoResponse>, ApiError> {
    list_videos_for_playlist(State(video_searcher), Path(playlist_id.to_string()))
        .await
        .map(|Json(videos)| videos)
}

async fn list_for_category(
    video_searcher: VideoSearcher,
    id: &str,
) -> Result<Vec<CategoryVideoResponse>, ApiError> {
    list_videos_for_category(State(video_searcher), Path(id.to_string()))
        .await
        .map(|Json(videos)| videos)
}

async fn list_for_channel(
    video_searcher: VideoSearcher,
    handle: &str,
) -> Result<Vec<VideoResponse>, ApiError> {
    list_videos_for_channel(State(video_searcher), Path(handle.to_string()))
        .await
        .map(|Json(videos)| videos)
}

const VIDEOS_ROOT: &str = "/videos";
const SUBTITLE_FILENAME: &str = "Season 1/S01E001 - My Video.en.srt";
const SRT: &str = "1\n00:00:01,500 --> 00:00:03,000\nHello there\n\n2\n00:00:03,000 --> 00:00:04,250\nGeneral Kenobi\n";
const VTT: &str = "WEBVTT\n\n1\n00:00:01.500 --> 00:00:03.000\nHello there\n\n2\n00:00:03.000 --> 00:00:04.250\nGeneral Kenobi\n";

/// A downloaded video whose `en` subtitles are fetched as
/// `SUBTITLE_FILENAME`.
fn video_with_subtitles(youtube_id: &str) -> Video {
    downloaded_video(youtube_id, "My Video", None, 1_700_000_000)
        .mark_subtitles_fetched(SUBTITLE_FILENAME, fixed_timestamp())
}

fn vtt_body(body: &str) -> VttResponse {
    (
        [(CONTENT_TYPE, "text/vtt; charset=utf-8")],
        body.to_string(),
    )
}

async fn subtitles(subtitle_reader: SubtitleReader, id: &str) -> Result<VttResponse, ApiError> {
    get_video_subtitles(State(subtitle_reader), Path(id.to_string())).await
}

async fn search(
    video_searcher: VideoSearcher,
    q: Option<&str>,
) -> Result<SearchVideosResponse, ApiError> {
    search_videos(
        State(video_searcher),
        Query(SearchVideosQuery {
            q: q.map(str::to_string),
        }),
    )
    .await
    .map(|Json(response)| response)
}

async fn home(video_searcher: VideoSearcher) -> Result<HomeResponse, ApiError> {
    list_home_videos(State(video_searcher))
        .await
        .map(|Json(home)| home)
}

/// Seeds every stored video of `source` as belonging to `categories`.
fn categorize_source(db: &TestDatabase, source: &CategoryMember, categories: &[&Category]) {
    let video_ids: Vec<VideoId> = match source {
        CategoryMember::Channel(handle) => SqliteChannelVideoRepository::new(db.database())
            .list_for_channel(handle)
            .unwrap()
            .into_iter()
            .map(|channel_video| channel_video.video_id)
            .collect(),
        CategoryMember::Playlist(id) => SqlitePlaylistVideoRepository::new(db.database())
            .list_for_playlist(id)
            .unwrap()
            .into_iter()
            .map(|playlist_video| playlist_video.video_id)
            .collect(),
    };
    let category_ids: Vec<CategoryId> = categories
        .iter()
        .map(|category| category.id.clone())
        .collect();
    SqliteVideoCategoriesRepository::new(db.database())
        .save_many(
            &video_ids
                .into_iter()
                .map(|video_id| VideoCategories::new(video_id, category_ids.clone()))
                .collect::<Vec<_>>(),
        )
        .unwrap();
}

/// When a test favorites a video: a day after `fixed_timestamp()`.
fn favorited_timestamp() -> DateTime<Utc> {
    fixed_timestamp() + Duration::days(1)
}

/// Another stored copy of `video`'s YouTube video, as a playlist holds it.
fn playlist_copy_of(video: &Video) -> Video {
    Video {
        id: VideoId::new(format!("{}-playlist", video.id.as_str())).unwrap(),
        ..video.clone()
    }
}

/// `video` as stored once favorited at `favorited_timestamp()`.
fn favorited(video: Video) -> Video {
    Video {
        favorited_at: Some(favorited_timestamp()),
        updated_at: favorited_timestamp(),
        version: video.version + 1,
        ..video
    }
}

/// `video` as stored once unfavorited at `favorited_timestamp()`.
fn unfavorited(video: Video) -> Video {
    Video {
        favorited_at: None,
        updated_at: favorited_timestamp(),
        version: video.version + 1,
        ..video
    }
}

/// A favorite as listed: a downloaded video created at second 100.
fn favorite_response(
    youtube_id: &str,
    title: &str,
    source: HomeVideoSourceResponse,
) -> CategoryVideoResponse {
    CategoryVideoResponse {
        favorite: true,
        ..category_video_response(youtube_id, title, 100, source)
    }
}

async fn start_play(
    video_play_recorder: VideoPlayRecorder,
    video_id: &str,
    request: StartPlayRequest,
) -> Result<(StatusCode, StartPlayResponse), ApiError> {
    start_video_play(
        State(video_play_recorder),
        Path(video_id.to_string()),
        Json(request),
    )
    .await
    .map(|(status, Json(response))| (status, response))
}

fn play_request(origin: &str) -> StartPlayRequest {
    StartPlayRequest {
        origin: Some(origin.to_string()),
        visit_id: None,
        row: None,
        position: None,
        category_id: None,
    }
}

fn home_play_request(visit_id: i64) -> StartPlayRequest {
    StartPlayRequest {
        visit_id: Some(visit_id),
        row: Some("new_for_you".to_string()),
        position: Some(2),
        ..play_request("home")
    }
}

fn play_id(id: i64) -> VideoPlayId {
    VideoPlayId::new(id).unwrap()
}

/// The first play of `seed_play_video`'s video, just started.
fn stored_play(origin: PlayOrigin) -> VideoPlay {
    VideoPlay {
        id: play_id(1),
        video_id: VideoId::new("rec-vid1").unwrap(),
        youtube_id: YoutubeVideoId::new("vid1").unwrap(),
        origin,
        started_at: watched_timestamp(),
        furthest_position: PlaybackPosition::start(),
        became_watched: false,
        played: PlayedSeconds::none(),
        engaged_at: None,
        rewatch: false,
    }
}

/// Stores `rec-vid1`, a downloaded 100-second video.
fn seed_play_video(db: &TestDatabase) {
    SqliteVideoRepository::new(db.database())
        .insert(&video_with_duration("vid1", Some(100)))
        .unwrap();
}

/// A watch state updater over every SQLite repository of `db`.
fn progress_updater(db: &TestDatabase) -> VideoWatchStateUpdater {
    VideoWatchStateUpdater::new(
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqliteChannelRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FixedClock(watched_timestamp())),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        category_video_collector(db),
        video_play_recorder(db.database(), watched_timestamp()),
    )
}

fn play_report(position_seconds: i64, play: i64) -> RecordProgressRequest {
    RecordProgressRequest {
        play_id: Some(play),
        ..progress_request(position_seconds)
    }
}

/// A report at `position_seconds` of play 1, which has played `seconds`.
fn played_report(position_seconds: i64, seconds: i64) -> RecordProgressRequest {
    RecordProgressRequest {
        played_seconds: Some(seconds),
        ..play_report(position_seconds, 1)
    }
}

fn played(play: VideoPlay, seconds: i64) -> VideoPlay {
    VideoPlay {
        played: PlayedSeconds::new(seconds).unwrap(),
        ..play
    }
}

/// Stores a play of `video_id`, a copy of `vid1`, started an hour ago.
fn seed_earlier_play(db: &TestDatabase, video_id: &str, rewatch: bool, became_watched: bool) {
    let plays = SqliteVideoPlayRepository::new(db.database());
    let play = plays
        .insert(&NewVideoPlay {
            video_id: VideoId::new(video_id).unwrap(),
            youtube_id: YoutubeVideoId::new("vid1").unwrap(),
            origin: PlayOrigin::Channel,
            started_at: watched_timestamp() - chrono::Duration::hours(1),
            rewatch,
        })
        .unwrap();
    plays
        .save(&VideoPlay {
            became_watched,
            ..play
        })
        .unwrap();
}

fn rewatch_of(plays: &SqliteVideoPlayRepository, id: i64) -> Option<bool> {
    plays.find(&play_id(id)).unwrap().map(|play| play.rewatch)
}

/// Stores a channel play of `seed_play_video`'s video that got to
/// `furthest_seconds`.
fn seed_play(db: &TestDatabase, furthest_seconds: i64) {
    let plays = SqliteVideoPlayRepository::new(db.database());
    let play = plays
        .insert(&NewVideoPlay {
            video_id: VideoId::new("rec-vid1").unwrap(),
            youtube_id: YoutubeVideoId::new("vid1").unwrap(),
            origin: PlayOrigin::Channel,
            started_at: watched_timestamp(),
            rewatch: false,
        })
        .unwrap();
    plays
        .save(&VideoPlay {
            furthest_position: PlaybackPosition::new(furthest_seconds).unwrap(),
            ..play
        })
        .unwrap();
}

fn progressed_play(furthest_seconds: i64, became_watched: bool) -> VideoPlay {
    VideoPlay {
        furthest_position: PlaybackPosition::new(furthest_seconds).unwrap(),
        became_watched,
        ..stored_play(PlayOrigin::Channel)
    }
}

fn engaged(play: VideoPlay, at: DateTime<Utc>) -> VideoPlay {
    VideoPlay {
        engaged_at: Some(at),
        ..play
    }
}

/// How `rec-vid1` became watched.
fn watched_via(db: &TestDatabase) -> Option<WatchedVia> {
    SqliteVideoRepository::new(db.database())
        .find(&VideoId::new("rec-vid1").unwrap())
        .unwrap()
        .and_then(|video| video.watch.watched_via)
}

/// What happened to a published video before the home is listed.
#[derive(Clone, Copy, PartialEq)]
enum Watch {
    No,
    Started,
    Played,
}

/// A video of `handle`'s published `age_hours` before the home is listed,
/// known as `youtube_id`. `Watch::Played` watches it an hour after it was
/// published.
fn publish(
    db: &TestDatabase,
    handle: &str,
    youtube_id: &str,
    age_hours: i64,
    watch: Watch,
) -> Video {
    let published_at = watched_timestamp() - chrono::Duration::hours(age_hours);
    let video = downloaded_video(youtube_id, youtube_id, None, published_at.timestamp());
    let video = match watch {
        Watch::No => video,
        Watch::Started => Video {
            watch: WatchState {
                position: PlaybackPosition::new(600).unwrap(),
                last_played_at: Some(published_at),
                ..WatchState::unwatched()
            },
            ..video
        },
        Watch::Played => video.mark_watched(
            published_at + chrono::Duration::hours(1),
            WatchedVia::Playback,
        ),
    };
    save_published(db, handle, &video, published_at);
    video
}

/// `video` tracked by `handle`, its metadata saying when it was published.
fn save_published(db: &TestDatabase, handle: &str, video: &Video, published_at: DateTime<Utc>) {
    let channel_repository = SqliteChannelRepository::new(db.database());
    if channel_repository
        .find(&ChannelHandle::new(handle).unwrap())
        .unwrap()
        .is_none()
    {
        channel_repository.insert(&channel(handle, None)).unwrap();
    }
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        handle,
        video,
        0,
    );
    let video_dir = tempfile::tempdir().unwrap();
    SqliteVideoMetadataRepository::new(db.database())
        .save(
            &video.id,
            &VideoMetadata {
                published_at,
                ..video_metadata()
            },
            &EpisodeNumber::from_columns(2024, 10101).unwrap(),
            &video_dir.path().join("video.nfo"),
        )
        .unwrap();
}

/// Five videos of `handle`'s published 10 to 14 days ago, the first
/// `watched` of them played to the end.
fn history(db: &TestDatabase, handle: &str, watched: i64) {
    (0..5).for_each(|i| {
        let watch = if i < watched {
            Watch::Played
        } else {
            Watch::No
        };
        publish(
            db,
            handle,
            &format!("{handle}-old{i}"),
            (10 + i) * 24,
            watch,
        );
    });
}

fn follow(db: &TestDatabase, handle: &str) {
    history(db, handle, 5);
}

/// Affinity below followed, but not never watched.
fn rarely_watch(db: &TestDatabase, handle: &str) {
    history(db, handle, 1);
}

fn ignore_source(db: &TestDatabase, handle: &str) {
    history(db, handle, 0);
}

/// `video` seen on the home page in `visits` visits an hour apart, the last
/// an hour ago.
fn show_in_visits(db: &TestDatabase, video: &Video, visits: i64) {
    let visit_repository = SqliteHomeVisitRepository::new(db.database());
    let impression_repository = SqliteHomeImpressionRepository::new(db.database());
    (1..=visits).rev().for_each(|hours| {
        let seen_at = watched_timestamp() - chrono::Duration::hours(hours);
        let visit = visit_repository.insert(seen_at).unwrap();
        impression_repository
            .insert(&HomeImpression {
                spot: HomeSpot {
                    visit_id: visit.id,
                    row: HomeRow::Latest,
                    position: RowPosition::new(0).unwrap(),
                },
                youtube_id: video.youtube_id.clone(),
                video_id: video.id.clone(),
                seen_at,
            })
            .unwrap();
    });
}

/// Video ids of "New for you", in order.
async fn new_for_you_ids(db: &TestDatabase) -> Vec<String> {
    home(home_video_searcher(db))
        .await
        .unwrap()
        .new_for_you
        .into_iter()
        .map(|video| video.youtube_id)
        .collect()
}

/// Five videos of `handle`'s published 10 to 14 days ago, all marked watched
/// through `via`, `apart_seconds` apart.
fn marked_history(db: &TestDatabase, handle: &str, via: Option<WatchedVia>, apart_seconds: i64) {
    (0..5).for_each(|i| {
        let published_at = watched_timestamp() - chrono::Duration::days(10 + i);
        let marked_at = watched_timestamp() - chrono::Duration::seconds(3600 + apart_seconds * i);
        let youtube_id = format!("{handle}-old{i}");
        let video = downloaded_video(&youtube_id, &youtube_id, None, published_at.timestamp());
        let video = Video {
            watch: WatchState {
                watched_at: Some(marked_at),
                watched_via: via,
                ..WatchState::unwatched()
            },
            ..video
        };
        save_published(db, handle, &video, published_at);
    });
}

/// Ten videos watched 6 to 10 weeks ago, then ten of the past 3 weeks left
/// unwatched.
fn faded_source(db: &TestDatabase, handle: &str) {
    (0..10).for_each(|i| {
        let kept_up = format!("{handle}-kept{i}");
        publish(db, handle, &kept_up, (42 + 3 * i) * 24, Watch::Played);
        let ignored = format!("{handle}-ignored{i}");
        publish(db, handle, &ignored, (8 + i) * 24, Watch::No);
    });
}

/// A followed source with fresh videos `pick1`, `pick2`, … published that
/// many hours ago.
fn followed_with_fresh(db: &TestDatabase, count: i64) {
    follow(db, "@followed");
    (1..=count).for_each(|i| {
        publish(db, "@followed", &format!("pick{i}"), i, Watch::No);
    });
}

async fn new_for_you_reasons(db: &TestDatabase) -> Vec<NewForYouReasonResponse> {
    home(home_video_searcher(db))
        .await
        .unwrap()
        .new_for_you
        .into_iter()
        .map(|video| video.reason)
        .collect()
}

/// A downloaded video of `duration_seconds`, synced at `created_at`.
fn lasting(youtube_id: &str, duration_seconds: i64, created_at: DateTime<Utc>) -> Video {
    new_video(
        YoutubeVideoId::new(youtube_id).unwrap(),
        youtube_id,
        created_at,
    )
    .mark_downloaded(
        Quality::High,
        format!("{youtube_id}.mp4"),
        None,
        Some(duration_seconds),
        created_at,
    )
}

/// A 10-minute video of `handle`'s published and synced `age_hours` before
/// the home is listed.
fn publish_quick(db: &TestDatabase, handle: &str, youtube_id: &str, age_hours: i64) -> Video {
    let published_at = watched_timestamp() - chrono::Duration::hours(age_hours);
    let video = lasting(youtube_id, 600, published_at);
    save_published(db, handle, &video, published_at);
    video
}

/// A category called `name` having `handle`'s videos.
fn categorize_channel(db: &TestDatabase, name: &str, handle: &str) {
    let category = named_category(name, &[channel_member(handle)]);
    SqliteCategoryRepository::new(db.database())
        .insert(&category)
        .unwrap();
    categorize_source(db, &channel_member(handle), &[&category]);
}

/// Video ids of each home row, in order.
#[derive(Debug, Default, PartialEq)]
struct HomeIds {
    new_for_you: Vec<String>,
    continue_watching: Vec<String>,
    categories: Vec<(String, Vec<String>)>,
    quick_watches: Vec<String>,
    latest: Vec<String>,
    listen: Vec<String>,
    focus: Vec<String>,
}

async fn home_ids(db: &TestDatabase) -> HomeIds {
    let home = home(home_video_searcher(db)).await.unwrap();
    let ids = |videos: Vec<HomeVideoResponse>| {
        videos
            .into_iter()
            .map(|video| video.youtube_id)
            .collect::<Vec<String>>()
    };
    let mood_ids = |videos: Vec<crate::application::http::videos::dto::MoodVideoResponse>| {
        videos
            .into_iter()
            .map(|video| video.youtube_id)
            .collect::<Vec<String>>()
    };
    HomeIds {
        listen: mood_ids(home.listen),
        focus: mood_ids(home.focus),
        new_for_you: home
            .new_for_you
            .into_iter()
            .map(|video| video.youtube_id)
            .collect(),
        continue_watching: ids(home.continue_watching),
        categories: home
            .categories
            .into_iter()
            .map(|category| (category.name, ids(category.videos)))
            .collect(),
        quick_watches: ids(home.quick_watches),
        latest: ids(home.latest),
    }
}

/// A video stopped 10 minutes in, last played `days_ago`.
fn save_started(db: &TestDatabase, youtube_id: &str, days_ago: i64) -> Video {
    let video = started_video(
        youtube_id,
        youtube_id,
        600,
        watched_timestamp() - chrono::Duration::days(days_ago),
    );
    save_published(db, "@somechannel", &video, fixed_timestamp());
    video
}

fn ids(youtube_ids: &[&str]) -> Vec<String> {
    youtube_ids.iter().map(|id| id.to_string()).collect()
}

fn ai_on_preferences() -> Preferences {
    Preferences {
        ai_enabled: true,
        ollama_url: Some(OllamaUrl::new("http://localhost:11434").unwrap()),
        ..Preferences::default()
    }
}

fn ai_on(db: &TestDatabase) {
    save_preferences(db, ai_on_preferences());
}

/// AI on and "New for you" off, so the mood rows get every candidate.
fn ai_on_without_new_for_you(db: &TestDatabase) {
    save_preferences(
        db,
        Preferences {
            home_show_new_for_you: false,
            ..ai_on_preferences()
        },
    );
}

fn seed_channel(db: &TestDatabase, handle: &str) {
    SqliteChannelRepository::new(db.database())
        .insert(&channel(handle, None))
        .unwrap();
}

fn seed_video_of(db: &TestDatabase, handle: &str, video: &Video, position: i64) {
    save_channel_video(
        &SqliteVideoRepository::new(db.database()),
        &SqliteChannelVideoRepository::new(db.database()),
        handle,
        video,
        position,
    );
}

fn seed_tagged(
    db: &TestDatabase,
    handle: &str,
    video: &Video,
    position: i64,
    mood: Option<Mood>,
    topics: &[&str],
) {
    seed_video_of(db, handle, video, position);
    SqliteVideoTagsRepository::new(db.database())
        .save(&VideoTags {
            video_id: video.id.clone(),
            mood,
            topics: topics
                .iter()
                .map(|topic| Topic::new(*topic).unwrap())
                .collect(),
            decided_by: TagAuthor::Ai,
            model: "qwen3:4b".to_string(),
            tagged_at: fixed_timestamp(),
        })
        .unwrap();
}

/// A downloaded, unwatched video of `handle` tagged with `mood`.
fn seed_mood_video(db: &TestDatabase, handle: &str, youtube_id: &str, position: i64, mood: Mood) {
    let video = downloaded_video(youtube_id, youtube_id, None, position);
    seed_tagged(db, handle, &video, position, Some(mood), &[]);
}

/// A tagged video of `@talks` published at `published_at`.
fn seed_published(
    db: &TestDatabase,
    youtube_id: &str,
    position: i64,
    published_at: DateTime<Utc>,
    mood: Option<Mood>,
    topics: &[&str],
) {
    let video = downloaded_video(youtube_id, youtube_id, None, position);
    seed_tagged(db, "@talks", &video, position, mood, topics);
    save_published_at(db, &video, published_at, position);
}

/// A video of `@talks` published two weeks ago, watched by playing it or not.
fn seed_history_video(
    db: &TestDatabase,
    youtube_id: &str,
    position: i64,
    watched: bool,
    topics: &[&str],
) {
    let published_at = watched_timestamp() - Duration::days(14);
    let video = downloaded_video(youtube_id, youtube_id, None, position);
    let video = match watched {
        true => video.mark_watched(
            published_at + Duration::hours(position),
            WatchedVia::Playback,
        ),
        false => video,
    };
    seed_tagged(db, "@talks", &video, position, None, topics);
    save_published_at(db, &video, published_at, position);
}

/// `@talks` with 6 watched chess videos and 6 unwatched cooking ones.
fn seed_topic_history(db: &TestDatabase) {
    seed_channel(db, "@talks");
    (10..16).for_each(|i| seed_history_video(db, &format!("chess{i}"), i, true, &["chess"]));
    (20..26).for_each(|i| seed_history_video(db, &format!("cooking{i}"), i, false, &["cooking"]));
}

fn save_published_at(db: &TestDatabase, video: &Video, published_at: DateTime<Utc>, index: i64) {
    let tempdir = tempfile::tempdir().unwrap();
    SqliteVideoMetadataRepository::new(db.database())
        .save(
            &video.id,
            &VideoMetadata {
                published_at,
                ..video_metadata()
            },
            &EpisodeNumber::from_columns(2027, 10_100 + index as u32).unwrap(),
            &tempdir.path().join("video.nfo"),
        )
        .unwrap();
}

/// A "Chess" category of two videos and `@talks` with one short video.
fn seed_category_and_quick_watch(db: &TestDatabase) {
    save_category_channel(db, "Chess", "@chess", 1..3);
    seed_channel(db, "@talks");
    let short = Video {
        id: VideoId::new("rec-short").unwrap(),
        ..downloaded_video("short", "short", None, 0)
    };
    let short = short.mark_downloaded(
        Quality::High,
        "short.mp4",
        None,
        Some(60),
        DateTime::<Utc>::from_timestamp(0, 0).unwrap(),
    );
    seed_video_of(db, "@talks", &short, 0);
}
