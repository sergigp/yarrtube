use crate::domain::home_visit::{
    HomeSpot, HomeVisit, HomeVisitId, OpenHomeVisitError, RecordImpressionError,
};
use crate::domain::video::VideoId;
use crate::infrastructure::repositories::sqlite_home_impression_repository::HomeImpressionRepository;
use crate::infrastructure::repositories::sqlite_home_visit_repository::HomeVisitRepository;
use crate::infrastructure::repositories::sqlite_video_play_repository::VideoPlayRepository;
use crate::infrastructure::repositories::sqlite_video_repository::VideoRepository;
use crate::infrastructure::shared::system_clock::Clock;
use std::sync::Arc;

#[derive(Clone)]
pub struct HomeVisitRecorder {
    home_visit_repository: Arc<dyn HomeVisitRepository>,
    home_impression_repository: Arc<dyn HomeImpressionRepository>,
    video_play_repository: Arc<dyn VideoPlayRepository>,
    video_repository: Arc<dyn VideoRepository>,
    clock: Arc<dyn Clock>,
}

impl HomeVisitRecorder {
    pub fn new(
        home_visit_repository: Arc<dyn HomeVisitRepository>,
        home_impression_repository: Arc<dyn HomeImpressionRepository>,
        video_play_repository: Arc<dyn VideoPlayRepository>,
        video_repository: Arc<dyn VideoRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            home_visit_repository,
            home_impression_repository,
            video_play_repository,
            video_repository,
            clock,
        }
    }
}

pub trait HomeVisitRecorderApi: Send + Sync {
    /// Continues the latest visit seen less than 30 minutes ago, else starts
    /// one and prunes signals older than 180 days.
    fn open(&self) -> Result<HomeVisit, OpenHomeVisitError>;
    /// Once per YouTube video per visit; the first is kept.
    fn record_impression(
        &self,
        video_id: &VideoId,
        spot: HomeSpot,
    ) -> Result<(), RecordImpressionError>;
}

impl HomeVisitRecorderApi for HomeVisitRecorder {
    fn open(&self) -> Result<HomeVisit, OpenHomeVisitError> {
        let now = self.clock.now();
        Ok(HomeVisit {
            id: HomeVisitId::new(1).map_err(|e| OpenHomeVisitError::Repository(e.into()))?,
            started_at: now,
            last_seen_at: now,
        })
    }

    fn record_impression(
        &self,
        _video_id: &VideoId,
        _spot: HomeSpot,
    ) -> Result<(), RecordImpressionError> {
        Ok(())
    }
}
