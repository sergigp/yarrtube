use crate::domain::recommendation::HomeSignals;
use crate::domain::video::SourcedVideo;
use chrono::{DateTime, Utc};

/// How long a source's videos take to be watched after publication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceCatchUp {
    pub source_name: String,
    pub watched: u32,
    pub median_delay_minutes: i64,
}

impl SourceCatchUp {
    /// Top 5 sources by affinity with a video really watched since `since`;
    /// median publish to watched.
    pub fn of(
        videos: &[SourcedVideo],
        signals: &HomeSignals,
        since: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Vec<Self> {
        Vec::new()
    }
}
