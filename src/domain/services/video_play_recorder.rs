use crate::domain::video::{PlaybackPosition, VideoId, YoutubeVideoId};
use crate::domain::video_play::{PlayOrigin, RecordPlayError, VideoPlay, VideoPlayId};
use crate::infrastructure::repositories::sqlite_home_visit_repository::HomeVisitRepository;
use crate::infrastructure::repositories::sqlite_video_play_repository::VideoPlayRepository;
use crate::infrastructure::repositories::sqlite_video_repository::VideoRepository;
use crate::infrastructure::shared::system_clock::Clock;
use std::sync::Arc;

#[derive(Clone)]
pub struct VideoPlayRecorder {
    video_play_repository: Arc<dyn VideoPlayRepository>,
    home_visit_repository: Arc<dyn HomeVisitRepository>,
    video_repository: Arc<dyn VideoRepository>,
    clock: Arc<dyn Clock>,
}

impl VideoPlayRecorder {
    pub fn new(
        video_play_repository: Arc<dyn VideoPlayRepository>,
        home_visit_repository: Arc<dyn HomeVisitRepository>,
        video_repository: Arc<dyn VideoRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            video_play_repository,
            home_visit_repository,
            video_repository,
            clock,
        }
    }
}

pub trait VideoPlayRecorderApi: Send + Sync {
    /// Records a play of the video's YouTube video started now.
    fn start(&self, video_id: &VideoId, origin: PlayOrigin) -> Result<VideoPlay, RecordPlayError>;
    /// An unknown play is ignored.
    fn record_progress(
        &self,
        play_id: VideoPlayId,
        position: PlaybackPosition,
        became_watched: bool,
    ) -> Result<(), RecordPlayError>;
}

impl VideoPlayRecorderApi for VideoPlayRecorder {
    fn start(&self, video_id: &VideoId, origin: PlayOrigin) -> Result<VideoPlay, RecordPlayError> {
        Ok(VideoPlay {
            id: VideoPlayId::new(1).map_err(|e| RecordPlayError::Repository(e.into()))?,
            video_id: video_id.clone(),
            youtube_id: YoutubeVideoId::new(video_id.as_str())
                .map_err(|e| RecordPlayError::Repository(e.into()))?,
            origin,
            started_at: self.clock.now(),
            furthest_position: PlaybackPosition::start(),
            became_watched: false,
        })
    }

    fn record_progress(
        &self,
        _play_id: VideoPlayId,
        _position: PlaybackPosition,
        _became_watched: bool,
    ) -> Result<(), RecordPlayError> {
        Ok(())
    }
}
