use crate::domain::video::{PlaybackPosition, Video, VideoId};
use crate::domain::video_play::{
    NewVideoPlay, PlayOrigin, PlayProgress, RecordPlayError, VideoPlay,
};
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
        progress: PlayProgress,
        position: PlaybackPosition,
        duration_seconds: Option<i64>,
        became_watched: bool,
    ) -> Result<(), RecordPlayError>;
}

impl VideoPlayRecorderApi for VideoPlayRecorder {
    fn start(&self, video_id: &VideoId, origin: PlayOrigin) -> Result<VideoPlay, RecordPlayError> {
        let video = self.find_video(video_id)?;
        self.ensure_visit_exists(&origin)?;
        let rewatch = self.is_rewatch(&video)?;
        self.video_play_repository
            .insert(&NewVideoPlay {
                video_id: video.id,
                youtube_id: video.youtube_id,
                origin,
                started_at: self.clock.now(),
                rewatch,
            })
            .map_err(RecordPlayError::Repository)
    }

    fn record_progress(
        &self,
        progress: PlayProgress,
        position: PlaybackPosition,
        duration_seconds: Option<i64>,
        became_watched: bool,
    ) -> Result<(), RecordPlayError> {
        self.video_play_repository
            .find(&progress.play_id)
            .map_err(RecordPlayError::Repository)?
            .map_or(Ok(()), |play| {
                self.video_play_repository
                    .save(&play.record_progress(
                        position,
                        progress.played,
                        duration_seconds,
                        became_watched,
                        self.clock.now(),
                    ))
                    .map_err(RecordPlayError::Repository)
            })
    }
}

impl VideoPlayRecorder {
    fn find_video(&self, video_id: &VideoId) -> Result<Video, RecordPlayError> {
        self.video_repository
            .find(video_id)
            .map_err(RecordPlayError::Repository)?
            .ok_or_else(|| RecordPlayError::VideoNotFound(video_id.clone()))
    }

    /// The video is watched, or the latest play of its YouTube video left a
    /// rewatch unfinished.
    fn is_rewatch(&self, video: &Video) -> Result<bool, RecordPlayError> {
        if video.watch.is_watched() {
            return Ok(true);
        }
        Ok(self
            .video_play_repository
            .find_latest_of(&video.youtube_id)
            .map_err(RecordPlayError::Repository)?
            .is_some_and(|play| play.leaves_a_rewatch_unfinished()))
    }

    fn ensure_visit_exists(&self, origin: &PlayOrigin) -> Result<(), RecordPlayError> {
        let Some(spot) = origin.home_spot() else {
            return Ok(());
        };
        self.home_visit_repository
            .find(&spot.visit_id)
            .map_err(RecordPlayError::Repository)?
            .map(drop)
            .ok_or(RecordPlayError::VisitNotFound(spot.visit_id))
    }
}
