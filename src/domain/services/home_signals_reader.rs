use crate::domain::home_visit::HomeImpression;
use crate::domain::recommendation::{
    AffinityEvidence, HomeSignals, LegacyBulkMarks, SourceAffinity, VideoFatigue, VideoOutcome,
};
use crate::domain::show::ShowKey;
use crate::domain::video::{SourcedVideo, Video, YoutubeVideoId};
use crate::infrastructure::repositories::sqlite_discarded_video_repository::DiscardedVideoRepository;
use crate::infrastructure::repositories::sqlite_home_impression_repository::HomeImpressionRepository;
use crate::infrastructure::repositories::sqlite_home_visit_repository::HomeVisitRepository;
use crate::infrastructure::repositories::sqlite_video_metadata_repository::VideoMetadataRepository;
use crate::infrastructure::shared::system_clock::Clock;
use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::sync::Arc;

const IMPRESSIONS_REMEMBERED: Duration = Duration::days(30);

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
    fn read(&self, videos: &[SourcedVideo]) -> anyhow::Result<HomeSignals> {
        let now = self.clock.now();
        let published_at = self.published_at(videos)?;
        Ok(HomeSignals {
            affinities: self.affinities(videos, &published_at, now)?,
            fatigue: self.fatigue(videos, now)?,
            published_at,
            latest_visit: self
                .home_visit_repository
                .find_latest()?
                .map(|visit| visit.id),
        })
    }
}

impl HomeSignalsReader {
    fn published_at(
        &self,
        videos: &[SourcedVideo],
    ) -> anyhow::Result<HashMap<YoutubeVideoId, DateTime<Utc>>> {
        videos
            .iter()
            .filter_map(|sourced| {
                self.video_metadata_repository
                    .find(&sourced.video.id)
                    .map(|metadata| {
                        metadata.map(|metadata| {
                            (sourced.video.youtube_id.clone(), metadata.published_at)
                        })
                    })
                    .transpose()
            })
            .collect()
    }

    /// From each source's videos of known publish date and its discards.
    fn affinities(
        &self,
        videos: &[SourcedVideo],
        published_at: &HashMap<YoutubeVideoId, DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> anyhow::Result<HashMap<ShowKey, SourceAffinity>> {
        let all: Vec<Video> = videos.iter().map(|sourced| sourced.video.clone()).collect();
        let legacy_bulk = LegacyBulkMarks::among(&all);
        let evidence =
            videos.iter().fold(
                HashMap::<ShowKey, Vec<AffinityEvidence>>::new(),
                |mut evidence, sourced| {
                    let of_source = evidence.entry(sourced.source.show_key()).or_default();
                    of_source.extend(published_at.get(&sourced.video.youtube_id).map(
                        |published_at| AffinityEvidence::Video {
                            published_at: *published_at,
                            outcome: VideoOutcome::of(&sourced.video, &legacy_bulk, now),
                            favorite: sourced.video.favorited_at.is_some(),
                        },
                    ));
                    evidence
                },
            );
        evidence
            .into_iter()
            .map(|(source, mut evidence)| {
                evidence.extend(
                    self.discarded_video_repository
                        .list(&source)?
                        .into_iter()
                        .map(|discarded| AffinityEvidence::Discard {
                            discarded_at: discarded.created_at,
                        }),
                );
                Ok((source, SourceAffinity::of(&evidence, now)))
            })
            .collect()
    }

    fn fatigue(
        &self,
        videos: &[SourcedVideo],
        now: DateTime<Utc>,
    ) -> anyhow::Result<HashMap<YoutubeVideoId, VideoFatigue>> {
        let impressions = self
            .home_impression_repository
            .list_seen_since(now - IMPRESSIONS_REMEMBERED)?
            .into_iter()
            .fold(
                HashMap::<YoutubeVideoId, Vec<HomeImpression>>::new(),
                |mut impressions, impression| {
                    impressions
                        .entry(impression.youtube_id.clone())
                        .or_default()
                        .push(impression);
                    impressions
                },
            );
        Ok(videos
            .iter()
            .filter_map(|sourced| {
                impressions.get(&sourced.video.youtube_id).map(|seen| {
                    (
                        sourced.video.youtube_id.clone(),
                        VideoFatigue::of(seen, sourced.video.watch.last_played_at, now),
                    )
                })
            })
            .collect())
    }
}
