use crate::infrastructure::client::ytdlp_updater::{RealYtdlpUpdater, YtdlpUpdater};
use crate::infrastructure::repositories::anthropic_llm_server_repository::{
    AnthropicConfig, AnthropicLlmServerRepository,
};
use crate::infrastructure::repositories::filesystem_channel_avatar_repository::{
    ChannelAvatarRepository, FilesystemChannelAvatarRepository,
};
use crate::infrastructure::repositories::filesystem_directory_repository::{
    DirectoryRepository, FilesystemDirectoryRepository,
};
use crate::infrastructure::repositories::filesystem_show_file_repository::{
    FilesystemShowFileRepository, ShowFileRepository,
};
use crate::infrastructure::repositories::filesystem_video_file_repository::{
    FilesystemVideoFileRepository, VideoFileRepository,
};
use crate::infrastructure::repositories::llm_server_repository::{
    LlmServerRepository, RoutingLlmServerRepository,
};
use crate::infrastructure::repositories::ollama_llm_server_repository::OllamaLlmServerRepository;
use crate::infrastructure::repositories::sqlite_category_playlist_repository::{
    CategoryPlaylistRepository, SqliteCategoryPlaylistRepository,
};
use crate::infrastructure::repositories::sqlite_category_repository::{
    CategoryRepository, SqliteCategoryRepository,
};
use crate::infrastructure::repositories::sqlite_channel_repository::{
    ChannelRepository, SqliteChannelRepository,
};
use crate::infrastructure::repositories::sqlite_channel_video_repository::{
    ChannelVideoRepository, SqliteChannelVideoRepository,
};
use crate::infrastructure::repositories::sqlite_discarded_video_repository::{
    DiscardedVideoRepository, SqliteDiscardedVideoRepository,
};
use crate::infrastructure::repositories::sqlite_episode_labels_repository::{
    EpisodeLabelsRepository, SqliteEpisodeLabelsRepository,
};
use crate::infrastructure::repositories::sqlite_episode_watch_repository::{
    EpisodeWatchRepository, SqliteEpisodeWatchRepository,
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
use crate::infrastructure::repositories::sqlite_plex_sync_run_repository::{
    PlexSyncRunRepository, SqlitePlexSyncRunRepository,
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
use crate::infrastructure::repositories::sqlite_video_transcript_repository::{
    SqliteVideoTranscriptRepository, VideoTranscriptRepository,
};
use crate::infrastructure::repositories::youtube_caption_repository::{
    CaptionRepository, YtDlpCaptionRepository,
};
use crate::infrastructure::repositories::youtube_channel_repository::{
    YoutubeApiChannelRepository, YoutubeChannelRepository,
};
use crate::infrastructure::repositories::youtube_channel_videos_repository::{
    ChannelVideosRepository, YtDlpChannelVideosRepository,
};
use crate::infrastructure::repositories::youtube_chapter_repository::{
    ChapterRepository, YtDlpChapterRepository,
};
use crate::infrastructure::repositories::youtube_metadata_repository::{
    YoutubeApiMetadataRepository, YoutubeMetadataRepository,
};
use crate::infrastructure::repositories::youtube_playlist_items_repository::{
    YoutubeApiPlaylistItemsRepository, YoutubePlaylistItemsRepository,
};
use crate::infrastructure::repositories::youtube_playlist_repository::{
    YoutubeApiPlaylistRepository, YoutubePlaylistRepository,
};
use crate::infrastructure::repositories::youtube_thumbnail_repository::{
    ThumbnailRepository, YtDlpThumbnailRepository,
};
use crate::infrastructure::repositories::youtube_video_downloader_repository::{
    VideoDownloaderRepository, YtDlpVideoDownloaderRepository,
};
use crate::infrastructure::shared::category_lock::CategoryLock;
use crate::infrastructure::shared::domain_events::event_publisher::{
    EventPublisher, SqliteEventPublisher,
};
use crate::infrastructure::shared::domain_events::event_repository::{
    EventRepository, SqliteEventRepository,
};
use crate::infrastructure::shared::show_locks::ShowLocks;
use crate::infrastructure::shared::sqlite_connection;
use crate::infrastructure::shared::staging_area::StagingArea;
use crate::infrastructure::shared::system_clock::{Clock, SystemClock};
use anyhow::Result;
use std::path::PathBuf;
use std::sync::Arc;

/// Where the adapters that touch the outside world point at.
pub struct InfrastructureSettings {
    pub db_path: PathBuf,
    pub youtube_api_key: String,
    /// The YouTube Data API's root, e.g. `https://www.googleapis.com/youtube/v3`.
    pub youtube_api_url: String,
    pub videos_path: PathBuf,
    pub avatars_path: PathBuf,
    pub ytdlp_path: PathBuf,
    /// `None` without an Anthropic key: Anthropic is unavailable.
    pub anthropic: Option<AnthropicConfig>,
}

/// One production instance of every port implementation, shared by every
/// domain service built from it. Every SQLite-backed repository shares one
/// `Database` (a single write connection plus a read connection), so the
/// schema must already be migrated.
pub struct InfrastructureContainer {
    pub clock: Arc<dyn Clock>,
    pub playlist_repository: Arc<dyn PlaylistRepository>,
    pub channel_repository: Arc<dyn ChannelRepository>,
    pub category_repository: Arc<dyn CategoryRepository>,
    pub video_repository: Arc<dyn VideoRepository>,
    pub video_categories_repository: Arc<dyn VideoCategoriesRepository>,
    pub video_category_verdict_repository: Arc<dyn VideoCategoryVerdictRepository>,
    pub playlist_video_repository: Arc<dyn PlaylistVideoRepository>,
    pub channel_video_repository: Arc<dyn ChannelVideoRepository>,
    pub video_metadata_repository: Arc<dyn VideoMetadataRepository>,
    pub video_transcript_repository: Arc<dyn VideoTranscriptRepository>,
    pub video_summary_repository: Arc<dyn VideoSummaryRepository>,
    pub video_tags_repository: Arc<dyn VideoTagsRepository>,
    pub discarded_video_repository: Arc<dyn DiscardedVideoRepository>,
    pub episode_labels_repository: Arc<dyn EpisodeLabelsRepository>,
    pub home_visit_repository: Arc<dyn HomeVisitRepository>,
    pub home_impression_repository: Arc<dyn HomeImpressionRepository>,
    pub video_play_repository: Arc<dyn VideoPlayRepository>,
    pub episode_watch_repository: Arc<dyn EpisodeWatchRepository>,
    pub plex_sync_run_repository: Arc<dyn PlexSyncRunRepository>,
    pub category_playlist_repository: Arc<dyn CategoryPlaylistRepository>,
    pub preferences_repository: Arc<dyn PreferencesRepository>,
    pub llm_server_repository: Arc<dyn LlmServerRepository>,
    /// Whether the daemon has an Anthropic key.
    pub anthropic_available: bool,
    pub task_repository: Arc<dyn TaskRepository>,
    pub event_publisher: Arc<dyn EventPublisher>,
    pub event_repository: Arc<dyn EventRepository>,
    pub youtube_playlist_repository: Arc<dyn YoutubePlaylistRepository>,
    pub youtube_playlist_items_repository: Arc<dyn YoutubePlaylistItemsRepository>,
    pub youtube_metadata_repository: Arc<dyn YoutubeMetadataRepository>,
    pub youtube_channel_repository: Arc<dyn YoutubeChannelRepository>,
    pub channel_videos_repository: Arc<dyn ChannelVideosRepository>,
    pub video_downloader_repository: Arc<dyn VideoDownloaderRepository>,
    pub thumbnail_repository: Arc<dyn ThumbnailRepository>,
    pub caption_repository: Arc<dyn CaptionRepository>,
    pub chapter_repository: Arc<dyn ChapterRepository>,
    pub video_file_repository: Arc<dyn VideoFileRepository>,
    pub show_file_repository: Arc<dyn ShowFileRepository>,
    pub channel_avatar_repository: Arc<dyn ChannelAvatarRepository>,
    pub directory_repository: Arc<dyn DirectoryRepository>,
    pub ytdlp_updater: Arc<dyn YtdlpUpdater>,
    /// The one registry every move and reconcile locks its show in.
    pub show_locks: Arc<ShowLocks>,
    /// The one lock every video categories write takes.
    pub category_lock: Arc<CategoryLock>,
    /// The one staging root every download and fetch stages into.
    pub staging_area: Arc<StagingArea>,
}

impl InfrastructureContainer {
    pub fn new(settings: InfrastructureSettings) -> Result<Self> {
        let db_path = settings.db_path.as_path();
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);

        // One shared Database for the whole process: a single write connection
        // (all writes serialize through its mutex, so SQLite never sees two
        // concurrent writers and can never return "database is locked" against
        // itself) plus a read connection that, being distinct, reads
        // concurrently with an in-progress write under WAL.
        let db = sqlite_connection::Database::open(db_path)?;
        let video_file_repository: Arc<dyn VideoFileRepository> =
            Arc::new(FilesystemVideoFileRepository);
        let staging_area = Arc::new(StagingArea::new(
            video_file_repository.clone(),
            settings.videos_path.to_string_lossy(),
        ));

        Ok(Self {
            playlist_repository: Arc::new(SqlitePlaylistRepository::new(db.clone())),
            channel_repository: Arc::new(SqliteChannelRepository::new(db.clone())),
            category_repository: Arc::new(SqliteCategoryRepository::new(db.clone())),
            video_repository: Arc::new(SqliteVideoRepository::new(db.clone())),
            video_categories_repository: Arc::new(SqliteVideoCategoriesRepository::new(db.clone())),
            video_category_verdict_repository: Arc::new(SqliteVideoCategoryVerdictRepository::new(
                db.clone(),
            )),
            playlist_video_repository: Arc::new(SqlitePlaylistVideoRepository::new(db.clone())),
            channel_video_repository: Arc::new(SqliteChannelVideoRepository::new(db.clone())),
            video_metadata_repository: Arc::new(SqliteVideoMetadataRepository::new(db.clone())),
            video_transcript_repository: Arc::new(SqliteVideoTranscriptRepository::new(db.clone())),
            video_summary_repository: Arc::new(SqliteVideoSummaryRepository::new(db.clone())),
            video_tags_repository: Arc::new(SqliteVideoTagsRepository::new(db.clone())),
            discarded_video_repository: Arc::new(SqliteDiscardedVideoRepository::new(db.clone())),
            episode_labels_repository: Arc::new(SqliteEpisodeLabelsRepository::new(db.clone())),
            home_visit_repository: Arc::new(SqliteHomeVisitRepository::new(db.clone())),
            home_impression_repository: Arc::new(SqliteHomeImpressionRepository::new(db.clone())),
            video_play_repository: Arc::new(SqliteVideoPlayRepository::new(db.clone())),
            episode_watch_repository: Arc::new(SqliteEpisodeWatchRepository::new(db.clone())),
            plex_sync_run_repository: Arc::new(SqlitePlexSyncRunRepository::new(db.clone())),
            category_playlist_repository: Arc::new(SqliteCategoryPlaylistRepository::new(
                db.clone(),
            )),
            preferences_repository: Arc::new(SqlitePreferencesRepository::new(db.clone())),
            anthropic_available: settings.anthropic.is_some(),
            llm_server_repository: Arc::new(RoutingLlmServerRepository::new(
                OllamaLlmServerRepository::new(),
                settings.anthropic.map(AnthropicLlmServerRepository::new),
            )),
            task_repository: Arc::new(SqliteTaskRepository::new(db.clone(), clock.clone())),
            event_publisher: Arc::new(SqliteEventPublisher::new(db.clone(), clock.clone())),
            event_repository: Arc::new(SqliteEventRepository::new(db.clone(), clock.clone())),
            youtube_playlist_repository: Arc::new(YoutubeApiPlaylistRepository::new(
                settings.youtube_api_key.clone(),
                settings.youtube_api_url.clone(),
            )),
            youtube_playlist_items_repository: Arc::new(YoutubeApiPlaylistItemsRepository::new(
                settings.youtube_api_key.clone(),
                settings.youtube_api_url.clone(),
            )),
            youtube_metadata_repository: Arc::new(YoutubeApiMetadataRepository::new(
                settings.youtube_api_key.clone(),
                settings.youtube_api_url.clone(),
            )),
            youtube_channel_repository: Arc::new(YoutubeApiChannelRepository::new(
                settings.youtube_api_key,
                settings.youtube_api_url,
            )),
            channel_videos_repository: Arc::new(YtDlpChannelVideosRepository::new(
                settings.ytdlp_path.clone(),
            )),
            video_downloader_repository: Arc::new(YtDlpVideoDownloaderRepository::new(
                settings.ytdlp_path.clone(),
            )),
            thumbnail_repository: Arc::new(YtDlpThumbnailRepository::new(
                settings.ytdlp_path.clone(),
            )),
            caption_repository: Arc::new(YtDlpCaptionRepository::new(settings.ytdlp_path.clone())),
            chapter_repository: Arc::new(YtDlpChapterRepository::new(settings.ytdlp_path)),
            video_file_repository,
            show_file_repository: Arc::new(FilesystemShowFileRepository),
            channel_avatar_repository: Arc::new(FilesystemChannelAvatarRepository::new(
                settings.avatars_path,
            )),
            directory_repository: Arc::new(FilesystemDirectoryRepository::new(
                settings.videos_path,
            )),
            ytdlp_updater: Arc::new(RealYtdlpUpdater),
            show_locks: Arc::new(ShowLocks::default()),
            category_lock: Arc::new(CategoryLock::default()),
            staging_area,
            clock,
        })
    }
}
