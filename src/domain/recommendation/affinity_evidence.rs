use super::video_outcome::VideoOutcome;
use chrono::{DateTime, Utc};

/// One thing a source's affinity is computed from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AffinityEvidence {
    Video {
        published_at: DateTime<Utc>,
        outcome: VideoOutcome,
        favorite: bool,
    },
    Discard {
        discarded_at: DateTime<Utc>,
    },
}
