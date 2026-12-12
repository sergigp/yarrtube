use crate::domain::home_visit::HomeImpression;
use crate::domain::recommendation::{
    AffinityEvidence, HomeSignals, LegacyBulkMarks, SourceAffinity, TopicAffinity, VideoFatigue,
    VideoOutcome,
};
use crate::domain::show::ShowKey;
use crate::domain::video::{SourcedVideo, Video, VideoId, YoutubeVideoId};
use crate::domain::video_tags::{SourceMoods, Topic, VideoTags};
use crate::infrastructure::repositories::sqlite_discarded_video_repository::DiscardedVideoRepository;
use crate::infrastructure::repositories::sqlite_home_impression_repository::HomeImpressionRepository;
use crate::infrastructure::repositories::sqlite_home_visit_repository::HomeVisitRepository;
use crate::infrastructure::repositories::sqlite_preferences_repository::PreferencesRepository;
use crate::infrastructure::repositories::sqlite_video_metadata_repository::VideoMetadataRepository;
use crate::infrastructure::repositories::sqlite_video_tags_repository::VideoTagsRepository;
use crate::infrastructure::shared::system_clock::Clock;
use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::sync::Arc;

const IMPRESSIONS_REMEMBERED: Duration = Duration::days(30);

/// Each source's videos that say something about it.
type Evidence = HashMap<ShowKey, Vec<(VideoId, AffinityEvidence)>>;

#[derive(Clone)]
pub struct HomeSignalsReader {
    video_metadata_repository: Arc<dyn VideoMetadataRepository>,
    discarded_video_repository: Arc<dyn DiscardedVideoRepository>,
    home_impression_repository: Arc<dyn HomeImpressionRepository>,
    home_visit_repository: Arc<dyn HomeVisitRepository>,
    video_tags_repository: Arc<dyn VideoTagsRepository>,
    preferences_repository: Arc<dyn PreferencesRepository>,
    clock: Arc<dyn Clock>,
}

impl HomeSignalsReader {
    pub fn new(
        video_metadata_repository: Arc<dyn VideoMetadataRepository>,
        discarded_video_repository: Arc<dyn DiscardedVideoRepository>,
        home_impression_repository: Arc<dyn HomeImpressionRepository>,
        home_visit_repository: Arc<dyn HomeVisitRepository>,
        video_tags_repository: Arc<dyn VideoTagsRepository>,
        preferences_repository: Arc<dyn PreferencesRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            video_metadata_repository,
            discarded_video_repository,
            home_impression_repository,
            home_visit_repository,
            video_tags_repository,
            preferences_repository,
            clock,
        }
    }
}

pub trait HomeSignalsReaderApi: Send + Sync {
    /// Affinity of every source of `videos`, fatigue and publish date of each
    /// YouTube video, latest visit. While tagging is available, the videos'
    /// tags, the affinity of each (source, topic) pair and each source's moods.
    fn read(&self, videos: &[SourcedVideo]) -> anyhow::Result<HomeSignals>;
}

impl HomeSignalsReaderApi for HomeSignalsReader {
    fn read(&self, videos: &[SourcedVideo]) -> anyhow::Result<HomeSignals> {
        let now = self.clock.now();
        let published_at = self.published_at(videos)?;
        let evidence = Self::evidence(videos, &published_at, now);
        let tagged = self.tags(videos)?;
        Ok(HomeSignals {
            affinities: self.affinities(&evidence, now)?,
            topic_affinities: Self::topic_affinities(&evidence, &tagged, now),
            tagged_shares: Self::tagged_shares(&evidence, &tagged, now),
            source_moods: Self::source_moods(videos, &tagged),
            tags: tagged,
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

    /// The videos' tags, while tagging is available.
    fn tags(&self, videos: &[SourcedVideo]) -> anyhow::Result<HashMap<VideoId, VideoTags>> {
        let preferences = self.preferences_repository.find()?.unwrap_or_default();
        if !preferences.tagging_available() {
            return Ok(HashMap::new());
        }
        let ids: Vec<VideoId> = videos
            .iter()
            .map(|sourced| sourced.video.id.clone())
            .collect();
        Ok(self
            .video_tags_repository
            .find_many(&ids)?
            .into_iter()
            .map(|tags| (tags.video_id.clone(), tags))
            .collect())
    }

    /// Each source's videos of known publish date, with each video's id.
    fn evidence(
        videos: &[SourcedVideo],
        published_at: &HashMap<YoutubeVideoId, DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Evidence {
        let all: Vec<Video> = videos.iter().map(|sourced| sourced.video.clone()).collect();
        let legacy_bulk = LegacyBulkMarks::among(&all);
        videos
            .iter()
            .fold(Evidence::new(), |mut evidence, sourced| {
                let of_source = evidence.entry(sourced.source.show_key()).or_default();
                of_source.extend(
                    published_at
                        .get(&sourced.video.youtube_id)
                        .map(|published_at| {
                            (
                                sourced.video.id.clone(),
                                AffinityEvidence::Video {
                                    published_at: *published_at,
                                    outcome: VideoOutcome::of(&sourced.video, &legacy_bulk, now),
                                    favorite: sourced.video.favorited_at.is_some(),
                                },
                            )
                        }),
                );
                evidence
            })
    }

    /// From each source's videos of known publish date and its discards.
    fn affinities(
        &self,
        evidence: &Evidence,
        now: DateTime<Utc>,
    ) -> anyhow::Result<HashMap<ShowKey, SourceAffinity>> {
        evidence
            .iter()
            .map(|(source, videos)| {
                let discards = self.discarded_video_repository.list(source)?;
                let evidence: Vec<AffinityEvidence> = videos
                    .iter()
                    .map(|(_, evidence)| *evidence)
                    .chain(
                        discards
                            .into_iter()
                            .map(|discarded| AffinityEvidence::Discard {
                                discarded_at: discarded.created_at,
                            }),
                    )
                    .collect();
                Ok((source.clone(), SourceAffinity::of(&evidence, now)))
            })
            .collect()
    }

    fn topic_affinities(
        evidence: &Evidence,
        tags: &HashMap<VideoId, VideoTags>,
        now: DateTime<Utc>,
    ) -> HashMap<(ShowKey, Topic), TopicAffinity> {
        evidence
            .iter()
            .flat_map(|(source, videos)| {
                videos.iter().flat_map(move |(id, evidence)| {
                    tags.get(id)
                        .into_iter()
                        .flat_map(|tags| &tags.topics)
                        .map(move |topic| ((source.clone(), topic.clone()), *evidence))
                })
            })
            .fold(
                HashMap::<(ShowKey, Topic), Vec<AffinityEvidence>>::new(),
                |mut pairs, (pair, evidence)| {
                    pairs.entry(pair).or_default().push(evidence);
                    pairs
                },
            )
            .into_iter()
            .map(|(pair, evidence)| (pair, TopicAffinity::of(&evidence, now)))
            .collect()
    }

    /// Each source's watched share over its evaluated videos that have tags.
    fn tagged_shares(
        evidence: &Evidence,
        tags: &HashMap<VideoId, VideoTags>,
        now: DateTime<Utc>,
    ) -> HashMap<ShowKey, TopicAffinity> {
        evidence
            .iter()
            .filter(|_| !tags.is_empty())
            .map(|(source, videos)| {
                let all: Vec<AffinityEvidence> =
                    videos.iter().map(|(_, evidence)| *evidence).collect();
                let evaluated = SourceAffinity::evaluated_evidence(&all, now);
                let tagged: Vec<AffinityEvidence> = videos
                    .iter()
                    .filter(|(id, evidence)| tags.contains_key(id) && evaluated.contains(evidence))
                    .map(|(_, evidence)| *evidence)
                    .collect();
                (source.clone(), TopicAffinity::of(&tagged, now))
            })
            .collect()
    }

    fn source_moods(
        videos: &[SourcedVideo],
        tags: &HashMap<VideoId, VideoTags>,
    ) -> HashMap<ShowKey, SourceMoods> {
        videos
            .iter()
            .filter_map(|sourced| {
                tags.get(&sourced.video.id)
                    .map(|tags| (sourced.source.show_key(), tags.clone()))
            })
            .fold(
                HashMap::<ShowKey, Vec<VideoTags>>::new(),
                |mut sources, (source, tags)| {
                    sources.entry(source).or_default().push(tags);
                    sources
                },
            )
            .into_iter()
            .map(|(source, tags)| (source, SourceMoods::of(&tags)))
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
