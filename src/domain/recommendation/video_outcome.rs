use super::legacy_bulk_marks::LegacyBulkMarks;
use crate::domain::video::Video;
use chrono::{DateTime, Utc};

/// What a video says about its source's affinity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoOutcome {
    ReallyWatched { at: DateTime<Utc> },
    Abandoned,
    NotWatched,
}

impl VideoOutcome {
    pub fn of(video: &Video, _legacy_bulk: &LegacyBulkMarks, _now: DateTime<Utc>) -> Self {
        match video.watch.watched_at {
            Some(at) => Self::ReallyWatched { at },
            None => Self::NotWatched,
        }
    }
}
