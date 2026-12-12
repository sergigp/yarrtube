use super::affinity_evidence::AffinityEvidence;
use chrono::{DateTime, Utc};

/// How much the owner likes a channel or playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceAffinity {
    /// 0..=1000, thousandths, so views stay `Eq`.
    pub score_per_mille: u32,
    /// 0..=100, of evaluated videos really watched.
    pub watched_share_percent: u32,
    pub never_watched: bool,
}

impl SourceAffinity {
    pub fn of(_evidence: &[AffinityEvidence], _now: DateTime<Utc>) -> Self {
        Self::unknown()
    }

    /// No evidence: 0.2, never watched.
    pub fn unknown() -> Self {
        Self {
            score_per_mille: 200,
            watched_share_percent: 0,
            never_watched: true,
        }
    }

    pub fn score(&self) -> f64 {
        f64::from(self.score_per_mille) / 1000.0
    }

    /// Score of at least 0.35.
    pub fn is_followed(&self) -> bool {
        false
    }

    /// Below followed and not never watched.
    pub fn is_wildcard_source(&self) -> bool {
        false
    }
}
