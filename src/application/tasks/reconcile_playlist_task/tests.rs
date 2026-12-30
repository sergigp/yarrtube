use super::*;
use crate::application::tasks::log_capture::captured_info_lines;
use crate::domain::category::CategoryId;
use crate::domain::event::{DomainEvent, ScheduledEvent};
use crate::domain::playlist::{Playlist, PlaylistKind, PlaylistName, PlaylistPath};
use crate::domain::playlist_video::PlaylistVideo;
use crate::domain::playlist_video::{VideoAddedToPlaylist, VideoRemovedFromPlaylist};
use crate::domain::preferences::SummaryModel;
use crate::domain::services::InternalVideoReconciler;
use crate::domain::video::Chapters;
use crate::domain::video::DownloadedQuality;

use crate::domain::services::ShowFileWriter;

use crate::domain::services::VideoCategoryAssigner;

use crate::domain::shared::{Quality, ReconcileInterval};
use crate::domain::show::ShowKey;
use crate::domain::task::{ScheduledTask, TaskStatus};
use crate::domain::video::Video;
use crate::domain::video::{
    DiscardedVideo, DownloadFailure, EpisodeNumber, FetchedThumbnail, PlaylistEpisodeNumber,
    VideoId, YoutubeVideoId,
};
use crate::domain::video_category::{
    Verdict, VerdictAuthor, VideoCategories, VideoCategoryVerdict,
};
use crate::domain::video_summary::{SummaryText, VideoSummary};
use crate::domain::video_transcript::{
    CaptionLanguage, CaptionSource, CaptionTrack, TranscriptText, VideoTranscript,
};
use crate::infrastructure::repositories::filesystem_channel_avatar_repository::FakeChannelAvatarRepository;
use crate::infrastructure::repositories::filesystem_show_file_repository::FakeShowFileRepository;
use crate::infrastructure::repositories::filesystem_video_file_repository::FakeVideoFileRepository;

use crate::infrastructure::repositories::sqlite_category_repository::SqliteCategoryRepository;

use crate::infrastructure::repositories::sqlite_channel_video_repository::SqliteChannelVideoRepository;
use crate::infrastructure::repositories::sqlite_discarded_video_repository::{
    DiscardedVideoRepository, SqliteDiscardedVideoRepository,
};
use crate::infrastructure::repositories::sqlite_playlist_repository::{
    PlaylistRepository, SqlitePlaylistRepository,
};
use crate::infrastructure::repositories::sqlite_playlist_video_repository::{
    PlaylistVideoRepository, SqlitePlaylistVideoRepository,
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

use crate::infrastructure::repositories::sqlite_video_repository::{
    SqliteVideoRepository, VideoRepository,
};
use crate::infrastructure::repositories::sqlite_video_summary_repository::{
    SqliteVideoSummaryRepository, VideoSummaryRepository,
};
use crate::infrastructure::repositories::sqlite_video_transcript_repository::{
    SqliteVideoTranscriptRepository, VideoTranscriptRepository,
};

use crate::infrastructure::repositories::youtube_playlist_items_repository::{
    FakeYoutubePlaylistItemsRepository, YoutubePlaylistItem,
};
use crate::infrastructure::repositories::youtube_thumbnail_repository::FakeThumbnailRepository;
use crate::infrastructure::shared::category_lock::CategoryLock;
use crate::infrastructure::shared::domain_events::event_publisher::{
    EventPublisher, SqliteEventPublisher,
};
use crate::infrastructure::shared::domain_events::event_repository::{
    EventRepository, SqliteEventRepository,
};
use crate::infrastructure::shared::show_locks::ShowLocks;
use crate::infrastructure::shared::sqlite_connection::TestDatabase;
use crate::infrastructure::shared::system_clock::FixedClock;

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn it_should_skip_if_playlist_is_gone() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        Vec::new(),
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL404"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![]);
    assert_eq!(task_repository.list_non_completed().unwrap(), vec![]);
    assert_eq!(event_repository.list_eligible().unwrap(), vec![]);
}

#[test]
fn it_should_skip_if_invalid_playlist_id_provided() {
    let result = run(&any_task(), &task_for(""));

    assert_eq!(result, Ok(TaskOutcome::Done));
}

#[test]
fn it_should_fail_if_handed_another_task() {
    let result = run(&any_task(), &Task::UpdateYtdlp);

    assert_eq!(
        result,
        Err("unexpected update_ytdlp task for this handler".to_string())
    );
}

#[test]
fn it_should_log_a_pass_summary() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository {
        delete_result: std::sync::Mutex::new(Some(Ok(true))),
        ..FakeVideoFileRepository::with_listing(vec!["stray.mkv".to_string()])
    });
    playlist_repository.insert(&playlist("PL1")).unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &Video::create(
            YoutubeVideoId::new("vid_old").unwrap(),
            "Old",
            fixed_timestamp(),
        ),
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository,
        playlist_video_repository,
        vec![playlist_item("vid_new", "New", 0)],
        task_repository,
        video_file_repository,
    ));

    let mut result = Err(String::new());
    let logs = captured_info_lines(|| result = run(&task, &task_for("PL1")));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        pass_lines(&logs),
        vec![
            "INFO reconciling playlist playlist_id=PL1 kind=youtube_linked",
            "INFO reconciled playlist playlist_id=PL1 kind=youtube_linked listed=1 added=1 removed=1 syncs_requested=1 orphans_deleted=1 listing_seconds=0.0 duration_seconds=0.0",
        ]
    );
}

#[test]
fn it_should_add_new_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![playlist_item("vid1", "One", 0)],
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    let videos = video_repository.list().unwrap();
    let video_id = videos[0].id.clone();
    assert_eq!(
        videos,
        vec![Video {
            id: video_id.clone(),
            ..playlist_episode("vid1", "One", 1)
        }]
    );
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![PlaylistVideo {
            id: 1,
            ..PlaylistVideo::create(playlist_id(), video_id.clone(), 0, fixed_timestamp())
        }]
    );
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![sync_video_task(1, &video_id), next_reconcile(2)]
    );
    assert_eq!(
        event_repository.list_eligible().unwrap(),
        vec![pending_event(
            1,
            DomainEvent::VideoAddedToPlaylist(VideoAddedToPlaylist {
                playlist_id: "PL1".to_string(),
                video_id: video_id.as_str().to_string(),
            })
        )]
    );
}

#[test]
fn it_should_store_a_video_listed_twice_once() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![
            playlist_item("vid1", "One", 0),
            playlist_item("vid1", "One", 2),
        ],
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    let videos = video_repository.list().unwrap();
    let video_id = videos[0].id.clone();
    assert_eq!(
        videos,
        vec![Video {
            id: video_id.clone(),
            ..playlist_episode("vid1", "One", 1)
        }]
    );
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![PlaylistVideo {
            id: 1,
            ..PlaylistVideo::create(playlist_id(), video_id.clone(), 2, fixed_timestamp())
        }]
    );
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![sync_video_task(1, &video_id), next_reconcile(2)]
    );
    assert_eq!(
        event_repository.list_eligible().unwrap(),
        vec![pending_event(
            1,
            DomainEvent::VideoAddedToPlaylist(VideoAddedToPlaylist {
                playlist_id: "PL1".to_string(),
                video_id: video_id.as_str().to_string(),
            })
        )]
    );
}

#[test]
fn it_should_refresh_title_of_existing_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let existing = Video::create(
        YoutubeVideoId::new("vid1").unwrap(),
        "Original",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp());
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &existing,
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![playlist_item("vid1", "Renamed", 0)],
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            title: "Renamed".to_string(),
            ..existing
        }]
    );
    assert_eq!(event_repository.list_eligible().unwrap(), vec![]);
}

#[test]
fn it_should_refresh_position_of_existing_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let existing = Video::create(
        YoutubeVideoId::new("vid1").unwrap(),
        "One",
        fixed_timestamp(),
    );
    let existing_playlist_video = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &existing,
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![playlist_item("vid1", "One", 2)],
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![PlaylistVideo {
            position: 2,
            ..existing_playlist_video
        }]
    );
}

#[test]
fn it_should_number_a_video_added_to_the_playlist_after_the_last_one() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let numbered_playlist = Playlist {
        last_episode: Some(PlaylistEpisodeNumber::new(5).unwrap()),
        ..playlist("PL1")
    };
    playlist_repository.insert(&numbered_playlist).unwrap();
    let existing = playlist_episode("vid1", "One", 5);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &existing,
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![
            playlist_item("vid2", "Two", 0),
            playlist_item("vid1", "One", 1),
        ],
        task_repository.clone(),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    let videos = video_repository.list().unwrap();
    let added_id = videos[1].id.clone();
    assert_eq!(
        videos,
        vec![
            existing,
            Video {
                id: added_id,
                ..playlist_episode("vid2", "Two", 6)
            },
        ]
    );
    assert_eq!(
        playlist_repository.find(&playlist_id()).unwrap(),
        Some(Playlist {
            last_episode: Some(PlaylistEpisodeNumber::new(6).unwrap()),
            last_synced_at: Some(fixed_timestamp()),
            ..numbered_playlist
        })
    );
}

#[test]
fn it_should_not_reuse_the_number_of_a_removed_video() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let playlist_after_removal = Playlist {
        last_episode: Some(PlaylistEpisodeNumber::new(6).unwrap()),
        ..playlist("PL1")
    };
    playlist_repository.insert(&playlist_after_removal).unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        vec![playlist_item("vid7", "Seven", 0)],
        task_repository.clone(),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    let videos = video_repository.list().unwrap();
    let added_id = videos[0].id.clone();
    assert_eq!(
        videos,
        vec![Video {
            id: added_id,
            ..playlist_episode("vid7", "Seven", 7)
        }]
    );
    assert_eq!(
        playlist_repository.find(&playlist_id()).unwrap(),
        Some(Playlist {
            last_episode: Some(PlaylistEpisodeNumber::new(7).unwrap()),
            last_synced_at: Some(fixed_timestamp()),
            ..playlist_after_removal
        })
    );
}

#[test]
fn it_should_keep_episode_numbers_when_the_playlist_is_reordered() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::with_listing(vec![
        "Season 1/S01E001 - One.mp4".to_string(),
        "Season 1/S01E001 - One.jpg".to_string(),
        "Season 1/S01E002 - Two.mp4".to_string(),
        "Season 1/S01E002 - Two.jpg".to_string(),
    ]));
    playlist_repository
        .insert(&Playlist {
            last_episode: Some(PlaylistEpisodeNumber::new(2).unwrap()),
            ..playlist("PL1")
        })
        .unwrap();
    let one = downloaded_playlist_episode("vid1", "One", 1);
    let two = downloaded_playlist_episode("vid2", "Two", 2);
    let one_playlist_video = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &one,
        0,
    );
    let two_playlist_video = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &two,
        1,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![
            playlist_item("vid2", "Two", 0),
            playlist_item("vid1", "One", 1),
        ],
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![one, two]);
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![
            PlaylistVideo {
                position: 0,
                ..two_playlist_video
            },
            PlaylistVideo {
                position: 1,
                ..one_playlist_video
            },
        ]
    );
    assert_eq!(*video_file_repository.moved.lock().unwrap(), vec![]);
    assert_eq!(*video_file_repository.deleted_calls.lock().unwrap(), vec![]);
}

#[test]
fn it_should_delete_the_transcript_of_a_removed_video() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video_transcript_repository = Arc::new(SqliteVideoTranscriptRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = downloaded_playlist_episode("vid1", "Song", 1);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &video,
        0,
    );
    video_transcript_repository
        .save(&VideoTranscript::create(
            video.id.clone(),
            &CaptionTrack {
                key: "en".to_string(),
                language: CaptionLanguage::new("en").unwrap(),
                source: CaptionSource::Manual,
            },
            TranscriptText::new("Hello there"),
            fixed_timestamp(),
        ))
        .unwrap();
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository.clone(),
        video_repository.clone(),
        video_transcript_repository.clone(),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        playlist_video_repository.clone(),
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(Vec::new())),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            video_file_repository.clone(),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![]);
    assert_eq!(video_transcript_repository.find(&video.id).unwrap(), None);
}

#[test]
fn it_should_delete_the_summary_of_a_video_removed_from_the_playlist() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video_transcript_repository = Arc::new(SqliteVideoTranscriptRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = downloaded_playlist_episode("vid1", "Song", 1);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &video,
        0,
    );
    video_transcript_repository
        .save(&VideoTranscript::create(
            video.id.clone(),
            &CaptionTrack {
                key: "en".to_string(),
                language: CaptionLanguage::new("en").unwrap(),
                source: CaptionSource::Manual,
            },
            TranscriptText::new("Hello there"),
            fixed_timestamp(),
        ))
        .unwrap();
    let video_summary_repository = Arc::new(SqliteVideoSummaryRepository::new(db.database()));
    video_summary_repository
        .save(&VideoSummary::create(
            video.id.clone(),
            SummaryText::new("Three games."),
            &SummaryModel::default(),
            fixed_timestamp(),
        ))
        .unwrap();
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository.clone(),
        video_repository.clone(),
        video_transcript_repository.clone(),
        video_summary_repository.clone(),
        playlist_video_repository.clone(),
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(Vec::new())),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            video_file_repository.clone(),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![]);
    assert_eq!(video_summary_repository.find(&video.id).unwrap(), None);
}

#[test]
fn it_should_delete_a_removed_playlist_videos_verdicts() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let video_transcript_repository = Arc::new(SqliteVideoTranscriptRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = downloaded_playlist_episode("vid1", "Song", 1);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &video,
        0,
    );
    let verdict_repository = Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database()));
    verdict_repository
        .save(&VideoCategoryVerdict {
            video_id: video.id.clone(),
            category_id: CategoryId::new("sicilian").unwrap(),
            verdict: Verdict::Yes,
            decided_by: VerdictAuthor::Ai,
            model: Some("qwen3:4b".to_string()),
            reason: Some("A Sicilian game.".to_string()),
            decided_at: fixed_timestamp(),
        })
        .unwrap();
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository.clone(),
        video_repository.clone(),
        video_transcript_repository.clone(),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        playlist_video_repository.clone(),
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(Vec::new())),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            video_file_repository.clone(),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        verdict_repository.clone(),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![]);
    assert_eq!(
        verdict_repository
            .find_many(std::slice::from_ref(&video.id))
            .unwrap(),
        vec![]
    );
}

#[test]
fn it_should_remove_videos_gone_from_youtube() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let _stale = Video::create(
        YoutubeVideoId::new("vid1").unwrap(),
        "Stale",
        fixed_timestamp(),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &_stale,
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        Vec::new(),
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![]);
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![]
    );
}

#[test]
fn it_should_delete_the_categories_of_a_removed_video() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let video_categories_repository = Arc::new(SqliteVideoCategoriesRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let removed = my_video();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &removed,
        0,
    );
    video_categories_repository
        .save_many(&[VideoCategories::new(
            removed.id.clone(),
            vec![CategoryId::new("classified").unwrap()],
        )])
        .unwrap();
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let event_publisher = Arc::new(SqliteEventPublisher::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let _video_category_assigner = VideoCategoryAssigner::new(
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        video_categories_repository.clone(),
        Arc::new(SqliteCategoryRepository::new(db.database())),
        Arc::new(SqliteChannelVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        event_publisher.clone(),
        Arc::new(CategoryLock::default()),
    );
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository.clone(),
        video_repository.clone().clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        playlist_video_repository,
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(Vec::new())),
        event_publisher,
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone().clone(),
            Arc::new(FakeVideoFileRepository::default()),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        video_categories_repository.clone(),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![]);
    assert_eq!(
        video_categories_repository
            .find_many(std::slice::from_ref(&removed.id))
            .unwrap(),
        vec![VideoCategories::none(removed.id.clone())]
    );
}

#[test]
fn it_should_flag_downloaded_state_on_video_removed_events() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let downloaded = Video::create(
        YoutubeVideoId::new("vid1").unwrap(),
        "Downloaded Video",
        fixed_timestamp(),
    )
    .start_download(fixed_timestamp())
    .mark_downloaded(
        Quality::High,
        "Downloaded Video.mp4",
        Some("Downloaded Video.jpg".to_string()),
        None,
        fixed_timestamp(),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &downloaded,
        0,
    );
    let pending = Video::create(
        YoutubeVideoId::new("vid2").unwrap(),
        "Pending Video",
        fixed_timestamp(),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &pending,
        1,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        Vec::new(),
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        event_repository.list_eligible().unwrap(),
        vec![
            pending_event(
                1,
                DomainEvent::VideoRemovedFromPlaylist(VideoRemovedFromPlaylist {
                    playlist_id: "PL1".to_string(),
                    video_id: downloaded.id.as_str().to_string(),
                    title: "Downloaded Video".to_string(),
                    filename: Some("Downloaded Video.mp4".to_string()),
                    thumbnail_filename: Some("Downloaded Video.jpg".to_string()),
                    subtitle_filename: None,
                    was_downloaded: true,
                })
            ),
            pending_event(
                2,
                DomainEvent::VideoRemovedFromPlaylist(VideoRemovedFromPlaylist {
                    playlist_id: "PL1".to_string(),
                    video_id: pending.id.as_str().to_string(),
                    title: "Pending Video".to_string(),
                    filename: None,
                    thumbnail_filename: None,
                    subtitle_filename: None,
                    was_downloaded: false,
                })
            ),
        ]
    );
}

#[test]
fn it_should_record_when_the_playlist_was_synced() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let previously_synced =
        playlist("PL1").with_last_synced_at(fixed_timestamp() - chrono::Duration::hours(3));
    playlist_repository.insert(&previously_synced).unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Vec::new(),
        task_repository,
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        playlist_repository.list().unwrap(),
        vec![previously_synced.with_last_synced_at(fixed_timestamp())]
    );
}

#[test]
fn it_should_keep_the_last_sync_if_listing_fails() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let previously_synced =
        playlist("PL1").with_last_synced_at(fixed_timestamp() - chrono::Duration::hours(3));
    playlist_repository.insert(&previously_synced).unwrap();
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository.clone(),
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FakeYoutubePlaylistItemsRepository::failing()),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository,
            Arc::new(FakeVideoFileRepository::default()),
            task_repository,
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(playlist_repository.list().unwrap(), vec![previously_synced]);
}

#[test]
fn it_should_always_schedule_the_next_reconcile() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        Vec::new(),
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![next_reconcile(1)]
    );
}

#[test]
fn it_should_schedule_the_next_reconcile_after_the_playlists_interval() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    playlist_repository
        .insert(&playlist("PL1").with_reconcile_interval(ReconcileInterval::new(720).unwrap()))
        .unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Vec::new(),
        task_repository.clone(),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![pending_task(
            1,
            &Task::ReconcilePlaylist {
                playlist_id: "PL1".to_string(),
            },
            fixed_timestamp() + chrono::Duration::minutes(720),
        )]
    );
}

#[test]
fn it_should_not_schedule_the_next_reconcile_if_one_is_already_pending() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let pending_reconcile = Task::ReconcilePlaylist {
        playlist_id: "PL1".to_string(),
    };
    task_repository
        .schedule(
            &pending_reconcile,
            fixed_timestamp() + chrono::Duration::minutes(5),
        )
        .unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        Arc::new(SqliteVideoRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Vec::new(),
        task_repository.clone(),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![pending_task(
            1,
            &pending_reconcile,
            fixed_timestamp() + chrono::Duration::minutes(5),
        )]
    );
}

#[test]
fn it_should_not_schedule_the_next_reconcile_if_playlist_deleted_during_the_pass() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository.clone(),
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(
            FakeYoutubePlaylistItemsRepository::deleting_the_playlist_from(
                playlist_repository.clone(),
            ),
        ),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            Arc::new(FakeVideoFileRepository::default()),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(playlist_repository.list().unwrap(), vec![]);
    assert_eq!(task_repository.list_non_completed().unwrap(), vec![]);
}

#[test]
fn it_should_schedule_a_sync_of_every_stored_video() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let first = my_video();
    let second = Video::create(
        YoutubeVideoId::new("vid2").unwrap(),
        "Other Video",
        fixed_timestamp(),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &first,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &second,
        1,
    );
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository,
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        playlist_video_repository,
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(vec![
            playlist_item("vid1", "My Video", 0),
            playlist_item("vid2", "Other Video", 1),
        ])),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            Arc::new(FakeVideoFileRepository::default()),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![first.clone(), second.clone()]
    );
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![
            sync_video_task(1, &first.id),
            sync_video_task(2, &second.id),
            next_reconcile(3),
        ]
    );
}

#[test]
fn it_should_keep_videos_if_listing_fails() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let existing = my_video();
    let existing_playlist_video = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &existing,
        0,
    );
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository,
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        playlist_video_repository.clone(),
        Arc::new(FakeYoutubePlaylistItemsRepository::failing()),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            Arc::new(FakeVideoFileRepository::with_listing(Vec::new())),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![existing.clone()]);
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![existing_playlist_video]
    );
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![sync_video_task(1, &existing.id), next_reconcile(2)]
    );
    assert_eq!(event_repository.list_eligible().unwrap(), vec![]);
}

#[test]
fn it_should_not_sweep_show_files_season_folders_or_episode_files_of_recorded_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::with_listing(vec![
        "tvshow.nfo".to_string(),
        "poster.jpg".to_string(),
        "Season 2026".to_string(),
        "Season 2026/S2026E031501 - My Video.mp4".to_string(),
        "Season 2026/S2026E031501 - My Video.jpg".to_string(),
        "Season 2026/S2026E031501 - My Video.nfo".to_string(),
        "Season 2026/stray.mp4".to_string(),
    ]));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = episode_video();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &video,
        0,
    );
    video_repository.update(&video).unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![member_playlist_item()],
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            ..video
        }]
    );
    assert_eq!(
        *video_file_repository.deleted_calls.lock().unwrap(),
        vec![(
            PathBuf::from("/videos/my-playlist"),
            "Season 2026/stray.mp4".to_string()
        )]
    );
}

#[test]
fn it_should_protect_files_sharing_the_base_name_of_an_in_progress_numbered_video() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::with_listing(vec![
        "Season 2026".to_string(),
        "Season 2026/S2026E031501 - My Video.nfo".to_string(),
    ]));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let video = my_video()
        .start_download(fixed_timestamp())
        .with_episode_number(
            EpisodeNumber::from_columns(2026, 31501).unwrap(),
            fixed_timestamp(),
        );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &video,
        0,
    );
    video_repository.update(&video).unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![member_playlist_item()],
        task_repository.clone(),
        video_file_repository.clone(),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        video_repository.list().unwrap(),
        vec![Video {
            version: 1,
            ..video
        }]
    );
    assert_eq!(*video_file_repository.deleted_calls.lock().unwrap(), vec![]);
}

#[test]
fn it_should_not_fetch_thumbnails_when_adding_new_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let thumbnail_repository = Arc::new(FakeThumbnailRepository::with_result(Some(
        fetched_thumbnail(),
    )));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository,
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        playlist_video_repository,
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(vec![
            playlist_item("vid1", "One", 0),
            playlist_item("vid2", "Two", 1),
        ])),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            Arc::new(FakeVideoFileRepository::default()),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    let videos = video_repository.list().unwrap();
    let (first_id, second_id) = (videos[0].id.clone(), videos[1].id.clone());
    assert_eq!(
        videos,
        vec![
            Video {
                id: first_id.clone(),
                ..playlist_episode("vid1", "One", 1)
            },
            Video {
                id: second_id.clone(),
                ..playlist_episode("vid2", "Two", 2)
            },
        ]
    );
    assert_eq!(*thumbnail_repository.calls.lock().unwrap(), vec![]);
    assert_eq!(
        event_repository.list_eligible().unwrap(),
        vec![
            pending_event(
                1,
                DomainEvent::VideoAddedToPlaylist(VideoAddedToPlaylist {
                    playlist_id: "PL1".to_string(),
                    video_id: first_id.as_str().to_string(),
                })
            ),
            pending_event(
                2,
                DomainEvent::VideoAddedToPlaylist(VideoAddedToPlaylist {
                    playlist_id: "PL1".to_string(),
                    video_id: second_id.as_str().to_string(),
                })
            ),
        ]
    );
}

#[test]
fn it_should_schedule_one_sync_of_a_video_added_by_the_pass() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![playlist_item("vid1", "One", 0)],
        task_repository.clone(),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    let added = video_repository.list().unwrap()[0].id.clone();
    assert_eq!(
        task_repository.list_non_completed().unwrap(),
        vec![sync_video_task(1, &added), next_reconcile(2)]
    );
}

#[test]
fn it_should_wait_for_a_move_before_reconciling() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let show_file_repository = Arc::new(FakeShowFileRepository::default());
    let show_locks = Arc::new(ShowLocks::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository.clone(),
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(Vec::new())),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            Arc::new(FakeVideoFileRepository::default()),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            show_file_repository.clone(),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        show_locks.clone(),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = std::thread::scope(|scope| {
        let moving = show_locks.lock(ShowKey::Playlist(playlist_id()));
        let reconciling = scope.spawn(|| run(&task, &task_for("PL1")));
        // Gives a reconcile that doesn't wait every chance to run first.
        std::thread::sleep(std::time::Duration::from_millis(100));
        playlist_repository
            .update(&playlist("PL1").with_path(PlaylistPath::new("archive/my-playlist").unwrap()))
            .unwrap();
        drop(moving);
        reconciling.join().unwrap()
    });

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        *show_file_repository.show_nfos.lock().unwrap(),
        vec![(
            PathBuf::from("/videos/archive/my-playlist"),
            concat!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                "<tvshow><title>My Playlist</title><studio>My Playlist</studio>",
                r#"<uniqueid type="youtube">PL1</uniqueid><status>Continuing</status></tvshow>"#,
            )
            .to_string()
        )]
    );
}

#[test]
fn it_should_not_re_add_a_discarded_video_returning_to_the_playlist() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let kept = playlist_episode("vidA", "A", 1);
    let discarded = playlist_episode("vidB", "B", 2)
        .discard(fixed_timestamp())
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &kept,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &discarded,
        1,
    );
    let leaving = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![playlist_item("vidA", "A", 0)],
        task_repository.clone(),
        video_file_repository.clone(),
    ));
    run(&leaving, &task_for("PL1")).unwrap();
    let returning = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository,
        vec![playlist_item("vidA", "A", 0), playlist_item("vidB", "B", 1)],
        task_repository,
        video_file_repository,
    ));

    let result = run(&returning, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![kept]);
}

#[test]
fn it_should_keep_a_favorite_removed_from_the_playlist() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository
        .insert(&Playlist {
            last_episode: Some(PlaylistEpisodeNumber::new(4).unwrap()),
            ..playlist("PL1")
        })
        .unwrap();
    let listed = playlist_episode("vidA", "A", 3);
    let removed = favorite(downloaded_playlist_episode("vidD", "D", 4));
    let stored = [
        save_playlist_video(
            video_repository.as_ref(),
            playlist_video_repository.as_ref(),
            &listed,
            0,
        ),
        save_playlist_video(
            video_repository.as_ref(),
            playlist_video_repository.as_ref(),
            &removed,
            1,
        ),
    ];
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![playlist_item("vidA", "A", 0)],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![listed, removed]);
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![
            stored[0].clone(),
            PlaylistVideo {
                kept: true,
                ..stored[1].clone()
            }
        ]
    );
    assert_eq!(event_repository.list_eligible().unwrap(), vec![]);
}

#[test]
fn it_should_remove_an_unavailable_favorite_from_the_playlist() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let unavailable = favorite(playlist_episode("vidU", "Taken down", 1).mark_unavailable(
        &DownloadFailure::new("This video has been removed for a copyright claim."),
        fixed_timestamp(),
    ));
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &unavailable,
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.find(&unavailable.id).unwrap(), None);
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![]
    );
}

#[test]
fn it_should_not_reuse_the_episode_number_of_a_kept_favorite() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    playlist_repository
        .insert(&Playlist {
            last_episode: Some(PlaylistEpisodeNumber::new(6).unwrap()),
            ..playlist("PL1")
        })
        .unwrap();
    let kept = favorite(playlist_episode("vidK", "Kept", 6));
    let stored = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &kept,
        0,
    );
    playlist_video_repository
        .save(&PlaylistVideo {
            kept: true,
            ..stored
        })
        .unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository,
        vec![playlist_item("vidN", "New", 0)],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    let videos = video_repository.list().unwrap();
    let added_id = videos[1].id.clone();
    assert_eq!(
        videos,
        vec![
            kept,
            Video {
                id: added_id,
                ..playlist_episode("vidN", "New", 7)
            }
        ]
    );
}

#[test]
fn it_should_place_kept_videos_after_the_listed_ones_in_a_playlist() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    playlist_repository
        .insert(&Playlist {
            last_episode: Some(PlaylistEpisodeNumber::new(1).unwrap()),
            ..playlist("PL1")
        })
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &favorite(playlist_episode("vidD", "D", 1)),
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![
            playlist_item("vidA", "A", 0),
            playlist_item("vidB", "B", 1),
            playlist_item("vidC", "C", 2),
        ],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        playlist_youtube_ids(&video_repository, &playlist_video_repository),
        vec![
            ("vidA".to_string(), 0, false),
            ("vidB".to_string(), 1, false),
            ("vidC".to_string(), 2, false),
            ("vidD".to_string(), 3, true)
        ]
    );
}

#[test]
fn it_should_stop_keeping_a_video_re_added_to_the_playlist() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    playlist_repository
        .insert(&Playlist {
            last_episode: Some(PlaylistEpisodeNumber::new(2).unwrap()),
            ..playlist("PL1")
        })
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &playlist_episode("vidA", "A", 1),
        0,
    );
    let kept = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &favorite(playlist_episode("vidK", "Kept", 2)),
        1,
    );
    playlist_video_repository
        .save(&PlaylistVideo { kept: true, ..kept })
        .unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![
            playlist_item("vidA", "A", 0),
            playlist_item("vidK", "Kept", 1),
        ],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        playlist_youtube_ids(&video_repository, &playlist_video_repository),
        vec![
            ("vidA".to_string(), 0, false),
            ("vidK".to_string(), 1, false)
        ]
    );
}

#[test]
fn it_should_remove_a_kept_video_once_unfavorited_from_the_playlist() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let unfavorited = downloaded_playlist_episode("vidK", "Kept", 4);
    let stored = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &unfavorited,
        0,
    );
    playlist_video_repository
        .save(&PlaylistVideo {
            kept: true,
            ..stored
        })
        .unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        playlist_video_repository,
        vec![],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![]);
    assert_eq!(
        event_repository.list_eligible().unwrap(),
        vec![pending_event(
            1,
            DomainEvent::VideoRemovedFromPlaylist(VideoRemovedFromPlaylist {
                playlist_id: "PL1".to_string(),
                video_id: unfavorited.id.as_str().to_string(),
                title: "Kept".to_string(),
                filename: Some("Season 1/S01E004 - Kept.mp4".to_string()),
                thumbnail_filename: Some("Season 1/S01E004 - Kept.jpg".to_string()),
                subtitle_filename: None,
                was_downloaded: true,
            })
        )]
    );
}

#[test]
fn it_should_keep_a_video_favorited_during_the_playlist_listing() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let removed = playlist_episode("vidK", "Kept", 1);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &removed,
        0,
    );
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository,
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        playlist_video_repository.clone(),
        Arc::new(
            FakeYoutubePlaylistItemsRepository::favoriting_during_the_listing(
                vec![],
                video_repository.clone(),
                removed.id.clone(),
                fixed_timestamp(),
            ),
        ),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            video_file_repository,
            task_repository,
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        playlist_youtube_ids(&video_repository, &playlist_video_repository),
        vec![("vidK".to_string(), 0, true)]
    );
}

#[test]
fn it_should_keep_a_video_favorited_while_new_playlist_items_are_added() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        db.database(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    let video_file_repository = Arc::new(FakeVideoFileRepository::default());
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let removed = playlist_episode("vidK", "Kept", 1);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &removed,
        0,
    );
    let task = ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        playlist_repository,
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        playlist_video_repository.clone(),
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(vec![
            playlist_item("vidN", "New", 1),
        ])),
        Arc::new(FavoritingOnPublish {
            publisher: SqliteEventPublisher::new(
                db.database(),
                Arc::new(FixedClock(fixed_timestamp())),
            ),
            video_repository: video_repository.clone(),
            video_id: removed.id.clone(),
            now: fixed_timestamp(),
        }),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            video_file_repository,
            task_repository,
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        playlist_youtube_ids(&video_repository, &playlist_video_repository),
        vec![
            ("vidN".to_string(), 1, false),
            ("vidK".to_string(), 2, true)
        ]
    );
}

#[test]
fn it_should_store_a_new_playlist_copy_of_a_favorite_as_a_favorite() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    playlist_repository.insert(&playlist("PL1")).unwrap();
    let favorited_at = fixed_timestamp() - chrono::Duration::days(1);
    video_repository
        .insert(&Video {
            favorited_at: Some(favorited_at),
            ..my_video()
        })
        .unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository,
        video_repository.clone(),
        Arc::new(SqlitePlaylistVideoRepository::new(db.database())),
        vec![member_playlist_item()],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(
        video_repository
            .find_by_youtube_id(&YoutubeVideoId::new("vid1").unwrap())
            .unwrap()
            .into_iter()
            .map(|copy| copy.favorited_at)
            .collect::<Vec<_>>(),
        vec![Some(favorited_at), Some(favorited_at)]
    );
}

#[test]
fn it_should_keep_a_downloaded_video_removed_from_a_playlist_keeping_removed_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository.insert(&keeping_playlist(4)).unwrap();
    let listed = playlist_episode("vidA", "A", 3);
    let removed = downloaded_playlist_episode("vidD", "D", 4);
    let stored = [
        save_playlist_video(
            video_repository.as_ref(),
            playlist_video_repository.as_ref(),
            &listed,
            0,
        ),
        save_playlist_video(
            video_repository.as_ref(),
            playlist_video_repository.as_ref(),
            &removed,
            1,
        ),
    ];
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![playlist_item("vidA", "A", 0)],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![listed, removed]);
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![
            stored[0].clone(),
            PlaylistVideo {
                kept: true,
                ..stored[1].clone()
            }
        ]
    );
    assert_eq!(event_repository.list_eligible().unwrap(), vec![]);
}

#[test]
fn it_should_keep_a_video_kept_by_the_playlist_across_later_passes() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository.insert(&keeping_playlist(4)).unwrap();
    let removed = downloaded_playlist_episode("vidD", "D", 4);
    let stored = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &removed,
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));
    run(&task, &task_for("PL1")).unwrap();
    let after_first_pass = playlist_video_repository
        .list_for_playlist(&playlist_id())
        .unwrap();

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![removed]);
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        after_first_pass
    );
    assert_eq!(
        after_first_pass,
        vec![PlaylistVideo {
            kept: true,
            ..stored
        }]
    );
    assert_eq!(event_repository.list_eligible().unwrap(), vec![]);
}

#[test]
fn it_should_list_a_video_kept_by_the_playlist_again_once_back_on_youtube() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository.insert(&keeping_playlist(4)).unwrap();
    let kept = downloaded_playlist_episode("vidK", "Kept", 4);
    let stored = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &kept,
        3,
    );
    playlist_video_repository
        .save(&PlaylistVideo {
            kept: true,
            ..stored
        })
        .unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![playlist_item("vidK", "Kept", 1)],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![kept]);
    assert_eq!(
        playlist_youtube_ids(&video_repository, &playlist_video_repository),
        vec![("vidK".to_string(), 1, false)]
    );
    assert_eq!(event_repository.list_eligible().unwrap(), vec![]);
}

#[test]
fn it_should_keep_an_unfavorited_downloaded_video_if_playlist_keeps_removed_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository.insert(&keeping_playlist(4)).unwrap();
    let unfavorited = downloaded_playlist_episode("vidK", "Kept", 4);
    let stored = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &unfavorited,
        0,
    );
    playlist_video_repository
        .save(&PlaylistVideo {
            kept: true,
            ..stored
        })
        .unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![unfavorited]);
    assert_eq!(
        playlist_youtube_ids(&video_repository, &playlist_video_repository),
        vec![("vidK".to_string(), 0, true)]
    );
    assert_eq!(event_repository.list_eligible().unwrap(), vec![]);
}

#[test]
fn it_should_keep_a_downloaded_video_that_became_private_if_playlist_keeps_removed_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository.insert(&keeping_playlist(2)).unwrap();
    // The listing leaves private items out, so `vidB` just stops being listed.
    let listed = downloaded_playlist_episode("vidA", "A", 1);
    let private = downloaded_playlist_episode("vidB", "B", 2);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &listed,
        0,
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &private,
        1,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![playlist_item("vidA", "A", 0)],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![listed, private]);
    assert_eq!(
        playlist_youtube_ids(&video_repository, &playlist_video_repository),
        vec![
            ("vidA".to_string(), 0, false),
            ("vidB".to_string(), 1, true)
        ]
    );
    assert_eq!(event_repository.list_eligible().unwrap(), vec![]);
}

#[test]
fn it_should_remove_a_video_not_downloaded_yet_if_playlist_keeps_removed_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository.insert(&keeping_playlist(1)).unwrap();
    let pending = playlist_episode("vidP", "Pending", 1);
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &pending,
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![]);
    assert_eq!(
        event_repository.list_eligible().unwrap(),
        vec![pending_event(
            1,
            DomainEvent::VideoRemovedFromPlaylist(VideoRemovedFromPlaylist {
                playlist_id: "PL1".to_string(),
                video_id: pending.id.as_str().to_string(),
                title: "Pending".to_string(),
                filename: None,
                thumbnail_filename: None,
                subtitle_filename: None,
                was_downloaded: false,
            })
        )]
    );
}

#[test]
fn it_should_remove_an_unavailable_video_if_playlist_keeps_removed_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository.insert(&keeping_playlist(1)).unwrap();
    let unavailable = playlist_episode("vidU", "Taken down", 1).mark_unavailable(
        &DownloadFailure::new("This video has been removed for a copyright claim."),
        fixed_timestamp(),
    );
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &unavailable,
        0,
    );
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.find(&unavailable.id).unwrap(), None);
    assert_eq!(
        playlist_video_repository
            .list_for_playlist(&playlist_id())
            .unwrap(),
        vec![]
    );
    assert_eq!(
        event_repository.list_eligible().unwrap(),
        vec![pending_event(
            1,
            DomainEvent::VideoRemovedFromPlaylist(VideoRemovedFromPlaylist {
                playlist_id: "PL1".to_string(),
                video_id: unavailable.id.as_str().to_string(),
                title: "Taken down".to_string(),
                filename: None,
                thumbnail_filename: None,
                subtitle_filename: None,
                was_downloaded: false,
            })
        )]
    );
}

#[test]
fn it_should_remove_and_remember_a_discarded_video_if_playlist_keeps_removed_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    let discarded_video_repository = SqliteDiscardedVideoRepository::new(db.database());
    playlist_repository.insert(&keeping_playlist(2)).unwrap();
    let discarded = downloaded_playlist_episode("vidX", "X", 1)
        .discard(fixed_timestamp())
        .unwrap();
    let kept_then_discarded = downloaded_playlist_episode("vidY", "Y", 2)
        .discard(fixed_timestamp())
        .unwrap();
    save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &discarded,
        0,
    );
    let stored = save_playlist_video(
        video_repository.as_ref(),
        playlist_video_repository.as_ref(),
        &kept_then_discarded,
        1,
    );
    playlist_video_repository
        .save(&PlaylistVideo {
            kept: true,
            ..stored
        })
        .unwrap();
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![]);
    assert_eq!(
        discarded_video_repository
            .list(&ShowKey::Playlist(playlist_id()))
            .unwrap(),
        ["vidX", "vidY"]
            .map(|youtube_id| DiscardedVideo::new(
                ShowKey::Playlist(playlist_id()),
                YoutubeVideoId::new(youtube_id).unwrap(),
                fixed_timestamp(),
            ))
            .to_vec()
    );
    assert_eq!(
        event_repository.list_eligible().unwrap(),
        vec![
            pending_event(
                1,
                DomainEvent::VideoRemovedFromPlaylist(VideoRemovedFromPlaylist {
                    playlist_id: "PL1".to_string(),
                    video_id: discarded.id.as_str().to_string(),
                    title: "X".to_string(),
                    filename: None,
                    thumbnail_filename: None,
                    subtitle_filename: None,
                    was_downloaded: false,
                })
            ),
            pending_event(
                2,
                DomainEvent::VideoRemovedFromPlaylist(VideoRemovedFromPlaylist {
                    playlist_id: "PL1".to_string(),
                    video_id: kept_then_discarded.id.as_str().to_string(),
                    title: "Y".to_string(),
                    filename: None,
                    thumbnail_filename: None,
                    subtitle_filename: None,
                    was_downloaded: false,
                })
            )
        ]
    );
}

#[test]
fn it_should_remove_kept_videos_not_favorite_once_playlist_stops_keeping_removed_videos() {
    let db = TestDatabase::new();
    let playlist_repository = Arc::new(SqlitePlaylistRepository::new(db.database()));
    let video_repository = Arc::new(SqliteVideoRepository::new(db.database()));
    let playlist_video_repository = Arc::new(SqlitePlaylistVideoRepository::new(db.database()));
    let event_repository =
        SqliteEventRepository::new(db.database(), Arc::new(FixedClock(fixed_timestamp())));
    playlist_repository
        .insert(&Playlist {
            last_episode: Some(PlaylistEpisodeNumber::new(2).unwrap()),
            ..playlist("PL1")
        })
        .unwrap();
    let released = downloaded_playlist_episode("vidA", "A", 1);
    let favorite_kept = favorite(downloaded_playlist_episode("vidB", "B", 2));
    for (position, video) in [(0, &released), (1, &favorite_kept)] {
        let stored = save_playlist_video(
            video_repository.as_ref(),
            playlist_video_repository.as_ref(),
            video,
            position,
        );
        playlist_video_repository
            .save(&PlaylistVideo {
                kept: true,
                ..stored
            })
            .unwrap();
    }
    let task = ReconcilePlaylistTask::new(playlist_video_reconciler(
        &db,
        playlist_repository.clone(),
        video_repository.clone(),
        playlist_video_repository.clone(),
        vec![],
        Arc::new(SqliteTaskRepository::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        Arc::new(FakeVideoFileRepository::default()),
    ));

    let result = run(&task, &task_for("PL1"));

    assert_eq!(result, Ok(TaskOutcome::Done));
    assert_eq!(video_repository.list().unwrap(), vec![favorite_kept]);
    assert_eq!(
        playlist_youtube_ids(&video_repository, &playlist_video_repository),
        vec![("vidB".to_string(), 0, true)]
    );
    assert_eq!(
        event_repository.list_eligible().unwrap(),
        vec![pending_event(
            1,
            DomainEvent::VideoRemovedFromPlaylist(VideoRemovedFromPlaylist {
                playlist_id: "PL1".to_string(),
                video_id: released.id.as_str().to_string(),
                title: "A".to_string(),
                filename: Some("Season 1/S01E001 - A.mp4".to_string()),
                thumbnail_filename: Some("Season 1/S01E001 - A.jpg".to_string()),
                subtitle_filename: None,
                was_downloaded: true,
            })
        )]
    );
}

/// A playlist keeping its downloaded videos once YouTube no longer lists
/// them, that has numbered up to `last_episode`.
fn keeping_playlist(last_episode: u32) -> Playlist {
    Playlist {
        last_episode: Some(PlaylistEpisodeNumber::new(last_episode).unwrap()),
        ..playlist("PL1").with_keep_removed_videos(true)
    }
}

/// Builds a reconciler around the repositories and fakes a test seeds,
/// configures or asserts; the remaining ports (YouTube metadata, video
/// metadata, thumbnails) are ones these tests don't observe — the ones
/// that do build the reconciler inline. Events go to `db`'s outbox table.
fn playlist_video_reconciler(
    db: &TestDatabase,
    playlist_repository: Arc<SqlitePlaylistRepository>,
    video_repository: Arc<SqliteVideoRepository>,
    playlist_video_repository: Arc<SqlitePlaylistVideoRepository>,
    playlist_items: Vec<YoutubePlaylistItem>,
    task_repository: Arc<SqliteTaskRepository>,
    video_file_repository: Arc<FakeVideoFileRepository>,
) -> PlaylistVideoReconciler {
    PlaylistVideoReconciler::new(
        playlist_repository,
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(db.database())),
        Arc::new(SqliteVideoSummaryRepository::new(db.database())),
        playlist_video_repository,
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(
            playlist_items,
        )),
        Arc::new(SqliteEventPublisher::new(
            db.database(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            video_file_repository.clone(),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(db.database())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(db.database())),
        Arc::new(SqliteDiscardedVideoRepository::new(db.database())),
    )
}

/// A task for tests whose payload is rejected before reaching the
/// reconciler. Its repositories sit on an unmigrated in-memory database,
/// so a payload that wrongly got through would fail loudly instead of
/// passing.
fn any_task() -> ReconcilePlaylistTask {
    let video_repository = Arc::new(SqliteVideoRepository::new(unused_connection()));
    let task_repository = Arc::new(SqliteTaskRepository::new(
        unused_connection(),
        Arc::new(FixedClock(fixed_timestamp())),
    ));
    ReconcilePlaylistTask::new(PlaylistVideoReconciler::new(
        Arc::new(SqlitePlaylistRepository::new(unused_connection())),
        video_repository.clone(),
        Arc::new(SqliteVideoTranscriptRepository::new(unused_connection())),
        Arc::new(SqliteVideoSummaryRepository::new(unused_connection())),
        Arc::new(SqlitePlaylistVideoRepository::new(unused_connection())),
        Arc::new(FakeYoutubePlaylistItemsRepository::with_videos(Vec::new())),
        Arc::new(SqliteEventPublisher::new(
            unused_connection(),
            Arc::new(FixedClock(fixed_timestamp())),
        )),
        task_repository.clone(),
        Arc::new(InternalVideoReconciler::new(
            video_repository.clone(),
            Arc::new(FakeVideoFileRepository::default()),
            task_repository.clone(),
            Arc::new(FixedClock(fixed_timestamp())),
            "/videos",
        )),
        Arc::new(ShowFileWriter::new(
            Arc::new(FakeShowFileRepository::default()),
            Arc::new(FakeChannelAvatarRepository::default()),
            "/videos",
        )),
        Arc::new(FixedClock(fixed_timestamp())),
        Arc::new(ShowLocks::default()),
        Arc::new(SqliteVideoCategoriesRepository::new(unused_connection())),
        Arc::new(SqliteVideoCategoryVerdictRepository::new(
            unused_connection(),
        )),
        Arc::new(SqliteDiscardedVideoRepository::new(unused_connection())),
    ))
}

fn unused_connection() -> crate::infrastructure::shared::sqlite_connection::Database {
    crate::infrastructure::shared::sqlite_connection::Database::single(
        Connection::open_in_memory().unwrap(),
    )
}

/// Saves a video and its `PL1` membership at `position`, returning the
/// membership as stored (with its storage-assigned `id`).
fn save_playlist_video(
    video_repository: &dyn VideoRepository,
    playlist_video_repository: &dyn PlaylistVideoRepository,
    video: &Video,
    position: i64,
) -> PlaylistVideo {
    video_repository.insert(video).unwrap();
    playlist_video_repository
        .save(&PlaylistVideo::create(
            playlist_id(),
            video.id.clone(),
            position,
            fixed_timestamp(),
        ))
        .unwrap();
    playlist_video_repository
        .find_by_video(&video.id)
        .unwrap()
        .unwrap()
}

/// `video` favorited at `fixed_timestamp()`.
fn favorite(video: Video) -> Video {
    Video {
        favorited_at: Some(fixed_timestamp()),
        ..video
    }
}

fn playlist(id: &str) -> Playlist {
    Playlist::create(
        PlaylistId::new(id).unwrap(),
        PlaylistName::new("My Playlist").unwrap(),
        PlaylistPath::new("my-playlist").unwrap(),
        Quality::High,
        PlaylistKind::YoutubeLinked,
        false,
        ReconcileInterval::default_interval(),
        fixed_timestamp(),
    )
}

fn playlist_id() -> PlaylistId {
    PlaylistId::new("PL1").unwrap()
}

fn my_video() -> Video {
    Video::create(
        YoutubeVideoId::new("vid1").unwrap(),
        "My Video",
        fixed_timestamp(),
    )
}

/// Its chapters and quality settled, so a sync schedules no chapters fetch or
/// quality check.
fn downloaded_video(filename: &str, thumbnail_filename: Option<&str>) -> Video {
    Video {
        chapters: Chapters {
            found: Some(vec![]),
            ..Chapters::done_at(None)
        },
        downloaded_quality: DownloadedQuality::done_at(None),
        ..my_video()
            .start_download(fixed_timestamp())
            .mark_downloaded(
                Quality::High,
                filename,
                thumbnail_filename.map(str::to_string),
                None,
                fixed_timestamp(),
            )
            .with_chapters(vec![], fixed_timestamp())
    }
}

/// `my_video()` downloaded in the TV-show layout as the first episode of
/// 2026-03-15.
fn episode_video() -> Video {
    downloaded_video(
        "Season 2026/S2026E031501 - My Video.mp4",
        Some("Season 2026/S2026E031501 - My Video.jpg"),
    )
    .with_episode_number(
        EpisodeNumber::from_columns(2026, 31501).unwrap(),
        fixed_timestamp(),
    )
}

/// A newly stored playlist video numbered `episode`.
fn playlist_episode(youtube_id: &str, title: &str, episode: u32) -> Video {
    Video::create(
        YoutubeVideoId::new(youtube_id).unwrap(),
        title,
        fixed_timestamp(),
    )
    .with_episode_number(
        PlaylistEpisodeNumber::new(episode).unwrap().into(),
        fixed_timestamp(),
    )
}

/// A playlist video numbered `episode`, downloaded in the TV-show layout,
/// with its chapters and quality settled so a sync schedules no chapters
/// fetch or quality check.
fn downloaded_playlist_episode(youtube_id: &str, title: &str, episode: u32) -> Video {
    let base = format!("Season 1/S01E{episode:03} - {title}");
    Video {
        chapters: Chapters {
            found: Some(vec![]),
            ..Chapters::done_at(None)
        },
        downloaded_quality: DownloadedQuality::done_at(None),
        ..playlist_episode(youtube_id, title, episode)
            .start_download(fixed_timestamp())
            .mark_downloaded(
                Quality::High,
                format!("{base}.mp4"),
                Some(format!("{base}.jpg")),
                None,
                fixed_timestamp(),
            )
            .with_chapters(vec![], fixed_timestamp())
    }
}

fn playlist_item(youtube_id: &str, title: &str, position: i64) -> YoutubePlaylistItem {
    YoutubePlaylistItem {
        youtube_id: youtube_id.to_string(),
        title: title.to_string(),
        position,
    }
}

/// How `my_video()` looks on YouTube, so membership sync leaves a seeded
/// `my_video()` member alone instead of treating it as removed.
fn member_playlist_item() -> YoutubePlaylistItem {
    playlist_item("vid1", "My Video", 0)
}

/// The thumbnail the fake downloader reports for `my_video()`.
fn fetched_thumbnail() -> FetchedThumbnail {
    FetchedThumbnail {
        path: std::path::PathBuf::from("My Video.jpg"),
        published_at: None,
    }
}

fn next_reconcile(id: i64) -> ScheduledTask {
    pending_task(
        id,
        &Task::ReconcilePlaylist {
            playlist_id: "PL1".to_string(),
        },
        fixed_timestamp() + chrono::Duration::minutes(180),
    )
}

fn sync_video_task(id: i64, video_id: &VideoId) -> ScheduledTask {
    pending_task(
        id,
        &Task::SyncVideo {
            video_id: video_id.as_str().to_string(),
        },
        fixed_timestamp(),
    )
}

fn pending_task(id: i64, task: &Task, run_at: DateTime<Utc>) -> ScheduledTask {
    ScheduledTask {
        id,
        task: task.clone(),
        status: TaskStatus::Pending,
        retries: 0,
        run_at,
        created_at: fixed_timestamp(),
        updated_at: fixed_timestamp(),
        last_error: None,
    }
}

/// The outbox row `SqliteEventPublisher` writes for `event`, as read back
/// before the consumer has dispatched it.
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

fn fixed_timestamp() -> DateTime<Utc> {
    DateTime::<Utc>::from_timestamp(1_700_000_000, 0).unwrap()
}

fn task_for(playlist_id: &str) -> Task {
    Task::ReconcilePlaylist {
        playlist_id: playlist_id.to_string(),
    }
}

/// The pass's start and summary lines among captured lines.
fn pass_lines(logs: &[String]) -> Vec<&str> {
    logs.iter()
        .map(String::as_str)
        .filter(|line| {
            line.starts_with("INFO reconciling playlist ")
                || line.starts_with("INFO reconciled playlist ")
        })
        .collect()
}

fn run(task: &ReconcilePlaylistTask, queued: &Task) -> Result<TaskOutcome, String> {
    task.handle(queued).map_err(|e| e.to_string())
}

/// The playlist's videos in order: each YouTube id with its position and
/// whether it is kept.
fn playlist_youtube_ids(
    video_repository: &SqliteVideoRepository,
    playlist_video_repository: &SqlitePlaylistVideoRepository,
) -> Vec<(String, i64, bool)> {
    playlist_video_repository
        .list_for_playlist(&playlist_id())
        .unwrap()
        .into_iter()
        .map(|pv| {
            let video = video_repository.find(&pv.video_id).unwrap().unwrap();
            (video.youtube_id.as_str().to_string(), pv.position, pv.kept)
        })
        .collect()
}

/// Publishes through the real outbox, then favorites `video_id`: a video
/// favorited while the pass adds the playlist's new items.
struct FavoritingOnPublish {
    publisher: SqliteEventPublisher,
    video_repository: Arc<SqliteVideoRepository>,
    video_id: VideoId,
    now: DateTime<Utc>,
}

impl EventPublisher for FavoritingOnPublish {
    fn publish(&self, event: &DomainEvent) -> anyhow::Result<()> {
        self.publisher.publish(event)?;
        match self
            .video_repository
            .find(&self.video_id)?
            .and_then(|video| video.favorite(self.now))
        {
            Some(favorited) => self.video_repository.update(&favorited),
            None => Ok(()),
        }
    }
}
