use crate::domain::recommendation::{MoodReason, NewForYouReason};
use crate::domain::video::{
    CategoryVideoView, Download, HomeCategorySection, HomeVideoView, HomeVideos, MoodVideoView,
    NewForYouVideoView, StepState, StepStatus, Video, VideoChapter, VideoSource, VideoStatus,
    VideoView,
};
use crate::domain::video_category::{VideoCategoryChoice, VideoCategoryChoices};
use crate::domain::video_play::VideoPlay;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const INVALID_BELONGS: &str = "belongs must be true or false";

#[derive(Debug, Deserialize)]
pub struct RecordProgressRequest {
    #[serde(default)]
    pub position_seconds: Option<i64>,
    #[serde(default)]
    pub duration_seconds: Option<i64>,
    #[serde(default)]
    pub was_watched: Option<bool>,
    #[serde(default)]
    pub play_id: Option<i64>,
    #[serde(default)]
    pub played_seconds: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct StartPlayRequest {
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub visit_id: Option<i64>,
    #[serde(default)]
    pub row: Option<String>,
    #[serde(default)]
    pub position: Option<i64>,
    #[serde(default)]
    pub category_id: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct StartPlayResponse {
    pub id: i64,
}

impl From<VideoPlay> for StartPlayResponse {
    fn from(play: VideoPlay) -> Self {
        Self {
            id: play.id.value(),
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct RecordProgressResponse {
    pub watched: bool,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct VideoResponse {
    pub id: String,
    pub youtube_id: String,
    pub title: String,
    pub status: String,
    pub steps: VideoStepsResponse,
    pub quality: Option<String>,
    pub filename: Option<String>,
    pub thumbnail_filename: Option<String>,
    pub duration_seconds: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub watched: bool,
    pub position_seconds: i64,
    pub in_progress: bool,
    pub synced_at: Option<DateTime<Utc>>,
    pub published_at: Option<DateTime<Utc>>,
    pub channel_name: Option<String>,
    pub subtitle_language: Option<String>,
    pub chapters: Vec<ChapterResponse>,
    pub summary: Option<String>,
    /// The video's episode number within its show (the `<nnn>` of a
    /// playlist's `S01E<nnn>`, a channel's `MMDDii`); `None` until assigned.
    pub episode: Option<u32>,
    pub favorite: bool,
    /// A favorite its channel or playlist keeps though it no longer lists it.
    pub kept: bool,
}

/// Where each of a video's steps stands — see the `video-listing`
/// capability.
#[derive(Debug, Serialize, PartialEq)]
pub struct VideoStepsResponse {
    pub download: StepResponse,
    pub thumbnail: StepResponse,
    pub subtitles: StepResponse,
    pub chapters: StepResponse,
    pub quality: StepResponse,
    pub summary: StepResponse,
    pub categorization: StepResponse,
}

/// One step's status (`PENDING`, `RETRYING`, `DONE`, `UNAVAILABLE`,
/// `FAILED`; the download also `IN_PROGRESS`), its consecutive failed
/// attempts, when its next attempt is due (only while Retrying) and its last
/// failure reason (download only, while Retrying or Failed).
#[derive(Debug, Serialize, PartialEq)]
pub struct StepResponse {
    pub status: String,
    pub failed_attempts: u32,
    pub next_attempt_at: Option<DateTime<Utc>>,
    pub failure: Option<String>,
}

impl From<&Video> for VideoStepsResponse {
    fn from(video: &Video) -> Self {
        Self {
            download: StepResponse::download(&video.download),
            thumbnail: StepResponse::from(video.thumbnail.state),
            subtitles: StepResponse::from(video.subtitles.state),
            chapters: StepResponse::from(video.chapters.state),
            quality: StepResponse::from(video.downloaded_quality.state),
            summary: StepResponse::from(video.summary),
            categorization: StepResponse::from(video.categorization),
        }
    }
}

impl From<StepState> for StepResponse {
    fn from(state: StepState) -> Self {
        Self {
            status: state.status.as_str().to_string(),
            failed_attempts: state.attempts.failed,
            next_attempt_at: state.next_attempt_at(),
            failure: None,
        }
    }
}

impl StepResponse {
    fn download(download: &Download) -> Self {
        let status = match download.status() {
            VideoStatus::Downloaded => StepStatus::Done.as_str(),
            other => other.as_str(),
        };
        let failing = matches!(
            download.status(),
            VideoStatus::Retrying | VideoStatus::Failed
        );
        Self {
            status: status.to_string(),
            failed_attempts: download.state.attempts.failed,
            next_attempt_at: download.next_attempt_at(),
            failure: download.failure.clone().filter(|_| failing),
        }
    }
}

/// One of a video's chapters, in whole seconds from the start of the video.
#[derive(Debug, Serialize, PartialEq)]
pub struct ChapterResponse {
    pub start_seconds: i64,
    pub end_seconds: i64,
    pub title: String,
}

impl From<VideoChapter> for ChapterResponse {
    fn from(chapter: VideoChapter) -> Self {
        Self {
            start_seconds: chapter.start_seconds,
            end_seconds: chapter.end_seconds,
            title: chapter.title,
        }
    }
}

impl From<VideoView> for VideoResponse {
    fn from(view: VideoView) -> Self {
        let video = view.video;
        let file = video.download.file.clone();
        let summary = view
            .summary
            .map(|summary| summary.text.as_str().to_string());
        let (published_at, channel_name) = match view.metadata {
            Some(metadata) => (Some(metadata.published_at), Some(metadata.studio)),
            None => (None, None),
        };
        Self {
            steps: VideoStepsResponse::from(&video),
            subtitle_language: video.subtitles.language(),
            watched: video.watch.is_watched(),
            position_seconds: video.watch.position.seconds(),
            in_progress: video.watch_progress().is_in_progress(),
            favorite: video.is_favorite(),
            id: video.id.as_str().to_string(),
            youtube_id: video.youtube_id.as_str().to_string(),
            title: video.title,
            status: video.download.status().as_str().to_string(),
            quality: file.as_ref().map(|file| file.quality.as_str().to_string()),
            filename: file.as_ref().map(|file| file.filename.clone()),
            thumbnail_filename: video.thumbnail.filename,
            duration_seconds: file.and_then(|file| file.duration_seconds),
            created_at: video.created_at,
            updated_at: video.updated_at,
            synced_at: video.synced_at,
            episode: video.episode_number.map(|number| number.episode()),
            kept: view.kept,
            published_at,
            channel_name,
            chapters: video
                .chapters
                .found
                .unwrap_or_default()
                .into_iter()
                .map(ChapterResponse::from)
                .collect(),
            summary,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HomeVideoSourceResponse {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub path: String,
    pub avatar_filename: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchVideosQuery {
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SearchVideosResponse {
    pub videos: Vec<HomeVideoResponse>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HomeVideoResponse {
    pub id: String,
    pub youtube_id: String,
    pub title: String,
    pub thumbnail_filename: Option<String>,
    pub duration_seconds: Option<i64>,
    pub watched: bool,
    pub position_seconds: i64,
    pub in_progress: bool,
    pub published_at: Option<DateTime<Utc>>,
    pub source: HomeVideoSourceResponse,
    pub category_ids: Vec<String>,
    pub favorite: bool,
}

impl From<VideoSource> for HomeVideoSourceResponse {
    fn from(source: VideoSource) -> Self {
        match source {
            VideoSource::Playlist { id, name, path } => Self {
                kind: "playlist".to_string(),
                id: id.as_str().to_string(),
                name: name.as_str().to_string(),
                path: path.as_str().to_string(),
                avatar_filename: None,
            },
            VideoSource::Channel {
                handle,
                name,
                path,
                avatar_filename,
            } => Self {
                kind: "channel".to_string(),
                id: handle.as_str().to_string(),
                name,
                path: path.as_str().to_string(),
                avatar_filename,
            },
        }
    }
}

impl From<HomeVideoView> for HomeVideoResponse {
    fn from(view: HomeVideoView) -> Self {
        let source = HomeVideoSourceResponse::from(view.source);
        Self {
            id: view.id.as_str().to_string(),
            youtube_id: view.youtube_id.as_str().to_string(),
            title: view.title,
            thumbnail_filename: view.thumbnail_filename,
            duration_seconds: view.duration_seconds,
            watched: view.watched,
            position_seconds: view.position_seconds,
            in_progress: view.in_progress,
            published_at: view.published_at,
            favorite: view.favorite,
            source,
            category_ids: view
                .category_ids
                .iter()
                .map(|id| id.as_str().to_string())
                .collect(),
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct CategoryVideoResponse {
    pub id: String,
    pub youtube_id: String,
    pub title: String,
    pub status: String,
    pub steps: VideoStepsResponse,
    pub quality: Option<String>,
    pub filename: Option<String>,
    pub thumbnail_filename: Option<String>,
    pub duration_seconds: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub watched: bool,
    pub position_seconds: i64,
    pub in_progress: bool,
    pub synced_at: Option<DateTime<Utc>>,
    pub published_at: Option<DateTime<Utc>>,
    pub channel_name: Option<String>,
    pub subtitle_language: Option<String>,
    pub chapters: Vec<ChapterResponse>,
    pub summary: Option<String>,
    pub episode: Option<u32>,
    pub favorite: bool,
    pub source: HomeVideoSourceResponse,
    pub category_ids: Vec<String>,
}

impl From<CategoryVideoView> for CategoryVideoResponse {
    fn from(view: CategoryVideoView) -> Self {
        // The same fields, mapped the same way, as a source's video listing.
        let video = VideoResponse::from(VideoView {
            video: view.video,
            metadata: view.metadata,
            summary: view.summary,
            kept: false,
        });
        Self {
            id: video.id,
            youtube_id: video.youtube_id,
            title: video.title,
            status: video.status,
            steps: video.steps,
            quality: video.quality,
            filename: video.filename,
            thumbnail_filename: video.thumbnail_filename,
            duration_seconds: video.duration_seconds,
            created_at: video.created_at,
            updated_at: video.updated_at,
            watched: video.watched,
            position_seconds: video.position_seconds,
            in_progress: video.in_progress,
            synced_at: video.synced_at,
            published_at: video.published_at,
            channel_name: video.channel_name,
            subtitle_language: video.subtitle_language,
            chapters: video.chapters,
            summary: video.summary,
            episode: video.episode,
            favorite: video.favorite,
            source: HomeVideoSourceResponse::from(view.source),
            category_ids: view
                .category_ids
                .iter()
                .map(|id| id.as_str().to_string())
                .collect(),
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct HomeResponse {
    pub new_for_you: Vec<NewForYouVideoResponse>,
    pub continue_watching: Vec<HomeVideoResponse>,
    pub categories: Vec<HomeCategorySectionResponse>,
    pub quick_watches: Vec<HomeVideoResponse>,
    pub latest: Vec<HomeVideoResponse>,
    pub listen: Vec<MoodVideoResponse>,
    pub focus: Vec<MoodVideoResponse>,
}

impl From<HomeVideos> for HomeResponse {
    fn from(home: HomeVideos) -> Self {
        Self {
            new_for_you: home
                .new_for_you
                .into_iter()
                .map(NewForYouVideoResponse::from)
                .collect(),
            continue_watching: cards(home.continue_watching),
            categories: home.categories.into_iter().map(Into::into).collect(),
            quick_watches: cards(home.quick_watches),
            latest: cards(home.latest),
            listen: home.listen.into_iter().map(Into::into).collect(),
            focus: home.focus.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct HomeCategorySectionResponse {
    pub id: String,
    pub name: String,
    pub color: String,
    pub videos: Vec<HomeVideoResponse>,
}

impl From<HomeCategorySection> for HomeCategorySectionResponse {
    fn from(section: HomeCategorySection) -> Self {
        Self {
            id: section.id.as_str().to_string(),
            name: section.name.as_str().to_string(),
            color: section.color.as_str().to_string(),
            videos: cards(section.videos),
        }
    }
}

fn cards(videos: Vec<HomeVideoView>) -> Vec<HomeVideoResponse> {
    videos.into_iter().map(HomeVideoResponse::from).collect()
}

#[derive(Debug, Deserialize)]
pub struct SetVideoCategoryRequest {
    /// Anything but a boolean is rejected with `INVALID_BELONGS`.
    #[serde(default)]
    pub belongs: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct VideoCategoryChoiceResponse {
    pub id: String,
    pub name: String,
    pub color: String,
    pub belongs: bool,
    pub from: Option<String>,
    pub verdict: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct VideoCategoriesResponse {
    pub categorization_enabled: bool,
    pub categories: Vec<VideoCategoryChoiceResponse>,
}

impl From<VideoCategoryChoice> for VideoCategoryChoiceResponse {
    fn from(choice: VideoCategoryChoice) -> Self {
        Self {
            id: choice.category.id.as_str().to_string(),
            name: choice.category.name.as_str().to_string(),
            color: choice.category.color.as_str().to_string(),
            belongs: choice.belongs,
            from: choice.from.map(|from| from.as_str().to_string()),
            verdict: choice
                .verdict
                .map(|verdict| verdict.as_str().to_lowercase()),
        }
    }
}

impl From<VideoCategoryChoices> for VideoCategoriesResponse {
    fn from(choices: VideoCategoryChoices) -> Self {
        Self {
            categorization_enabled: choices.categorization_enabled,
            categories: choices
                .choices
                .into_iter()
                .map(VideoCategoryChoiceResponse::from)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NewForYouReasonResponse {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watched_share: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NewForYouVideoResponse {
    pub id: String,
    pub youtube_id: String,
    pub title: String,
    pub thumbnail_filename: Option<String>,
    pub duration_seconds: Option<i64>,
    pub watched: bool,
    pub position_seconds: i64,
    pub in_progress: bool,
    pub published_at: Option<DateTime<Utc>>,
    pub source: HomeVideoSourceResponse,
    pub category_ids: Vec<String>,
    pub favorite: bool,
    pub reason: NewForYouReasonResponse,
}

impl From<NewForYouReason> for NewForYouReasonResponse {
    fn from(reason: NewForYouReason) -> Self {
        let (kind, watched_share) = match reason {
            NewForYouReason::HighAffinity {
                watched_share_percent,
            } => (
                "high_affinity",
                Some(f64::from(watched_share_percent) / 100.0),
            ),
            NewForYouReason::FreshFromFollowed => ("fresh_from_followed", None),
            NewForYouReason::Wildcard => ("wildcard", None),
        };
        Self {
            kind: kind.to_string(),
            watched_share,
        }
    }
}

impl From<NewForYouVideoView> for NewForYouVideoResponse {
    fn from(view: NewForYouVideoView) -> Self {
        let card = HomeVideoResponse::from(view.video);
        Self {
            reason: NewForYouReasonResponse::from(view.reason),
            id: card.id,
            youtube_id: card.youtube_id,
            title: card.title,
            thumbnail_filename: card.thumbnail_filename,
            duration_seconds: card.duration_seconds,
            watched: card.watched,
            position_seconds: card.position_seconds,
            in_progress: card.in_progress,
            published_at: card.published_at,
            source: card.source,
            category_ids: card.category_ids,
            favorite: card.favorite,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MoodReasonResponse {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watched_share: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MoodVideoResponse {
    pub id: String,
    pub youtube_id: String,
    pub title: String,
    pub thumbnail_filename: Option<String>,
    pub duration_seconds: Option<i64>,
    pub watched: bool,
    pub position_seconds: i64,
    pub in_progress: bool,
    pub published_at: Option<DateTime<Utc>>,
    pub source: HomeVideoSourceResponse,
    pub category_ids: Vec<String>,
    pub favorite: bool,
    pub reason: MoodReasonResponse,
}

impl From<MoodReason> for MoodReasonResponse {
    fn from(reason: MoodReason) -> Self {
        let (kind, watched_share) = match reason {
            MoodReason::TopicAffinity => ("topic_affinity", None),
            MoodReason::HighAffinity {
                watched_share_percent,
            } => (
                "high_affinity",
                Some(f64::from(watched_share_percent) / 100.0),
            ),
            MoodReason::Mood => ("mood", None),
        };
        Self {
            kind: kind.to_string(),
            watched_share,
        }
    }
}

impl From<MoodVideoView> for MoodVideoResponse {
    fn from(view: MoodVideoView) -> Self {
        let card = HomeVideoResponse::from(view.video);
        Self {
            reason: MoodReasonResponse::from(view.reason),
            id: card.id,
            youtube_id: card.youtube_id,
            title: card.title,
            thumbnail_filename: card.thumbnail_filename,
            duration_seconds: card.duration_seconds,
            watched: card.watched,
            position_seconds: card.position_seconds,
            in_progress: card.in_progress,
            published_at: card.published_at,
            source: card.source,
            category_ids: card.category_ids,
            favorite: card.favorite,
        }
    }
}
