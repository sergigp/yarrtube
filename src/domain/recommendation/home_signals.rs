use super::source_affinity::SourceAffinity;
use super::video_fatigue::VideoFatigue;
use crate::domain::home_visit::HomeVisitId;
use crate::domain::show::ShowKey;
use crate::domain::video::{Video, VideoSource, YoutubeVideoId};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// What the home ranks by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HomeSignals {
    pub affinities: HashMap<ShowKey, SourceAffinity>,
    pub fatigue: HashMap<YoutubeVideoId, VideoFatigue>,
    pub published_at: HashMap<YoutubeVideoId, DateTime<Utc>>,
    pub latest_visit: Option<HomeVisitId>,
}

impl HomeSignals {
    pub fn affinity_of(&self, source: &VideoSource) -> SourceAffinity {
        self.affinities
            .get(&source.show_key())
            .copied()
            .unwrap_or_else(SourceAffinity::unknown)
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
