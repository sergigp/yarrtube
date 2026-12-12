use super::source_affinity::SourceAffinity;
use super::topic_affinity::TopicAffinity;
use super::video_affinity::VideoAffinity;
use super::video_fatigue::VideoFatigue;
use crate::domain::home_visit::HomeVisitId;
use crate::domain::show::ShowKey;
use crate::domain::video::{SourcedVideo, Video, VideoId, VideoSource, YoutubeVideoId};
use crate::domain::video_tags::{Mood, SourceMoods, Topic, VideoTags};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// What the home ranks by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HomeSignals {
    pub affinities: HashMap<ShowKey, SourceAffinity>,
    pub fatigue: HashMap<YoutubeVideoId, VideoFatigue>,
    pub published_at: HashMap<YoutubeVideoId, DateTime<Utc>>,
    pub latest_visit: Option<HomeVisitId>,
    /// Empty unless tagging is available, as are the three below.
    pub tags: HashMap<VideoId, VideoTags>,
    pub topic_affinities: HashMap<(ShowKey, Topic), TopicAffinity>,
    /// Each source's watched share over its tagged evaluated videos.
    pub tagged_shares: HashMap<ShowKey, TopicAffinity>,
    pub source_moods: HashMap<ShowKey, SourceMoods>,
}

impl HomeSignals {
    pub fn affinity_of(&self, source: &VideoSource) -> SourceAffinity {
        self.affinities
            .get(&source.show_key())
            .copied()
            .unwrap_or_else(SourceAffinity::unknown)
    }

    /// The source's affinity, moved by the video's most telling topic.
    pub fn video_affinity_of(&self, video: &SourcedVideo) -> VideoAffinity {
        let source = self.affinity_of(&video.source);
        let key = video.source.show_key();
        let Some(tags) = self.tags.get(&video.video.id) else {
            return VideoAffinity::of_source(source);
        };
        let Some(tagged_share) = self.tagged_shares.get(&key) else {
            return VideoAffinity::of_source(source);
        };
        let topics: Vec<TopicAffinity> = tags
            .topics
            .iter()
            .filter_map(|topic| self.topic_affinities.get(&(key.clone(), topic.clone())))
            .copied()
            .collect();
        VideoAffinity::of(source, *tagged_share, &topics)
    }

    pub fn own_mood_of(&self, video: &Video) -> Option<Mood> {
        self.tags.get(&video.id).and_then(|tags| tags.mood)
    }

    /// The video's own mood, else its source's dominant one.
    pub fn mood_of(&self, video: &SourcedVideo) -> Option<Mood> {
        self.own_mood_of(&video.video).or_else(|| {
            self.source_moods
                .get(&video.source.show_key())
                .and_then(SourceMoods::dominant)
        })
    }

    pub fn fatigue_of(&self, youtube_id: &YoutubeVideoId) -> VideoFatigue {
        self.fatigue
            .get(youtube_id)
            .copied()
            .unwrap_or_else(VideoFatigue::none)
    }

    /// Fatigued out or abandoned: out of every ranked row and Continue
    /// watching.
    pub fn is_held_back(&self, video: &Video, now: DateTime<Utc>) -> bool {
        self.fatigue_of(&video.youtube_id).is_fatigued_out() || video.is_abandoned(now)
    }
}
