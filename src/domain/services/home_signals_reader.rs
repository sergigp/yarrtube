use crate::domain::recommendation::HomeSignals;
use crate::domain::video::SourcedVideo;
use crate::infrastructure::repositories::sqlite_discarded_video_repository::DiscardedVideoRepository;
use crate::infrastructure::repositories::sqlite_home_impression_repository::HomeImpressionRepository;
use crate::infrastructure::repositories::sqlite_home_visit_repository::HomeVisitRepository;
use crate::infrastructure::repositories::sqlite_video_metadata_repository::VideoMetadataRepository;
use crate::infrastructure::shared::system_clock::Clock;
use std::sync::Arc;

#[derive(Clone)]
pub struct HomeSignalsReader {
    video_metadata_repository: Arc<dyn VideoMetadataRepository>,
    discarded_video_repository: Arc<dyn DiscardedVideoRepository>,
    home_impression_repository: Arc<dyn HomeImpressionRepository>,
    home_visit_repository: Arc<dyn HomeVisitRepository>,
    clock: Arc<dyn Clock>,
}

impl HomeSignalsReader {
    pub fn new(
        video_metadata_repository: Arc<dyn VideoMetadataRepository>,
        discarded_video_repository: Arc<dyn DiscardedVideoRepository>,
        home_impression_repository: Arc<dyn HomeImpressionRepository>,
        home_visit_repository: Arc<dyn HomeVisitRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            video_metadata_repository,
            discarded_video_repository,
            home_impression_repository,
            home_visit_repository,
            clock,
        }
    }
}

pub trait HomeSignalsReaderApi: Send + Sync {
    /// Affinity of every source of `videos`, fatigue and publish date of each
    /// YouTube video, latest visit.
    fn read(&self, videos: &[SourcedVideo]) -> anyhow::Result<HomeSignals>;
}

impl HomeSignalsReaderApi for HomeSignalsReader {
    fn read(&self, _videos: &[SourcedVideo]) -> anyhow::Result<HomeSignals> {
        Ok(HomeSignals::default())
    }
}
