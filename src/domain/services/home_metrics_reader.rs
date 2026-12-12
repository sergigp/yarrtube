use crate::domain::home_metrics::{
    ClickedPosition, HomeMetrics, MetricsWeeks, ReadHomeMetricsError, RowHits, SourceCatchUp,
    TopRowNeglect, WeeklyHits,
};
use crate::domain::services::{
    HomeSignalsReader, HomeSignalsReaderApi, VideoSearcher, VideoSearcherApi,
};
use crate::infrastructure::repositories::sqlite_home_impression_repository::HomeImpressionRepository;
use crate::infrastructure::repositories::sqlite_home_visit_repository::HomeVisitRepository;
use crate::infrastructure::repositories::sqlite_video_play_repository::VideoPlayRepository;
use crate::infrastructure::shared::system_clock::Clock;
use chrono::Duration;
use std::sync::Arc;

#[derive(Clone)]
pub struct HomeMetricsReader {
    home_visit_repository: Arc<dyn HomeVisitRepository>,
    home_impression_repository: Arc<dyn HomeImpressionRepository>,
    video_play_repository: Arc<dyn VideoPlayRepository>,
    video_searcher: VideoSearcher,
    home_signals_reader: HomeSignalsReader,
    clock: Arc<dyn Clock>,
}

impl HomeMetricsReader {
    pub fn new(
        home_visit_repository: Arc<dyn HomeVisitRepository>,
        home_impression_repository: Arc<dyn HomeImpressionRepository>,
        video_play_repository: Arc<dyn VideoPlayRepository>,
        video_searcher: VideoSearcher,
        home_signals_reader: HomeSignalsReader,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            home_visit_repository,
            home_impression_repository,
            video_play_repository,
            video_searcher,
            home_signals_reader,
            clock,
        }
    }
}

pub trait HomeMetricsReaderApi: Send + Sync {
    /// The hit rate per week and the supporting measures over the last
    /// `weeks` x 7 days.
    fn read(&self, weeks: MetricsWeeks) -> Result<HomeMetrics, ReadHomeMetricsError>;
}

impl HomeMetricsReaderApi for HomeMetricsReader {
    fn read(&self, weeks: MetricsWeeks) -> Result<HomeMetrics, ReadHomeMetricsError> {
        let now = self.clock.now();
        let since = now - Duration::days(7) * weeks.value() as i32;
        let visits = self
            .home_visit_repository
            .list_started_since(since)
            .map_err(ReadHomeMetricsError::Repository)?;
        let plays = self
            .video_play_repository
            .list_started_since(since)
            .map_err(ReadHomeMetricsError::Repository)?;
        let impressions = self
            .home_impression_repository
            .list_seen_since(since)
            .map_err(ReadHomeMetricsError::Repository)?;
        let videos = self
            .video_searcher
            .list_downloaded_across_sources()
            .map_err(ReadHomeMetricsError::Videos)?;
        let signals = self
            .home_signals_reader
            .read(&videos)
            .map_err(ReadHomeMetricsError::Repository)?;
        Ok(HomeMetrics {
            weeks: WeeklyHits::of(&visits, &plays, &weeks, now),
            rows: RowHits::of(&impressions, &plays),
            positions: ClickedPosition::of(&plays),
            top_row: TopRowNeglect::of(&impressions, &plays),
            catch_up: SourceCatchUp::of(&videos, &signals, since, now),
        })
    }
}
