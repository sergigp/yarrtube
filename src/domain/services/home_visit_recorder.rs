use crate::domain::home_visit::{
    HomeImpression, HomeSpot, HomeVisit, OpenHomeVisitError, RecordImpressionError,
};
use crate::domain::video::{Video, VideoId};
use crate::infrastructure::repositories::sqlite_home_impression_repository::HomeImpressionRepository;
use crate::infrastructure::repositories::sqlite_home_visit_repository::HomeVisitRepository;
use crate::infrastructure::repositories::sqlite_video_play_repository::VideoPlayRepository;
use crate::infrastructure::repositories::sqlite_video_repository::VideoRepository;
use crate::infrastructure::shared::system_clock::Clock;
use chrono::{DateTime, Duration, Utc};
use std::sync::Arc;

/// How long visits, impressions and plays are kept.
const SIGNAL_RETENTION: Duration = Duration::days(180);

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
        self.visit_at(now).map_err(OpenHomeVisitError::Repository)
    }

    fn record_impression(
        &self,
        video_id: &VideoId,
        spot: HomeSpot,
    ) -> Result<(), RecordImpressionError> {
        self.ensure_visit_exists(&spot)?;
        let video = self.find_video(video_id)?;
        self.home_impression_repository
            .insert(&HomeImpression {
                spot,
                youtube_id: video.youtube_id,
                video_id: video.id,
                seen_at: self.clock.now(),
            })
            .map_err(RecordImpressionError::Repository)
    }
}

impl HomeVisitRecorder {
    fn visit_at(&self, now: DateTime<Utc>) -> anyhow::Result<HomeVisit> {
        match self.home_visit_repository.find_latest()? {
            Some(latest) if latest.continues_at(now) => self.extend(latest, now),
            _ => self.start(now),
        }
    }

    fn extend(&self, visit: HomeVisit, now: DateTime<Utc>) -> anyhow::Result<HomeVisit> {
        let seen = visit.with_last_seen_at(now);
        self.home_visit_repository.save(&seen)?;
        Ok(seen)
    }

    fn start(&self, now: DateTime<Utc>) -> anyhow::Result<HomeVisit> {
        let visit = self.home_visit_repository.insert(now)?;
        let cutoff = now - SIGNAL_RETENTION;
        self.home_visit_repository.delete_started_before(cutoff)?;
        self.home_impression_repository.delete_seen_before(cutoff)?;
        self.video_play_repository.delete_started_before(cutoff)?;
        Ok(visit)
    }

    fn ensure_visit_exists(&self, spot: &HomeSpot) -> Result<(), RecordImpressionError> {
        self.home_visit_repository
            .find(&spot.visit_id)
            .map_err(RecordImpressionError::Repository)?
            .map(drop)
            .ok_or(RecordImpressionError::VisitNotFound(spot.visit_id))
    }

    fn find_video(&self, video_id: &VideoId) -> Result<Video, RecordImpressionError> {
        self.video_repository
            .find(video_id)
            .map_err(RecordImpressionError::Repository)?
            .ok_or_else(|| RecordImpressionError::VideoNotFound(video_id.clone()))
    }
}
