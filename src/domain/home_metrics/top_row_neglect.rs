use crate::domain::home_visit::HomeImpression;
use crate::domain::video_play::VideoPlay;

/// How much of "New for you" is seen over and over without being played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopRowNeglect {
    pub seen: u32,
    pub ignored: u32,
}

impl TopRowNeglect {
    /// YouTube videos seen in new_for_you or wildcard; ignored: seen there in
    /// at least 3 visits, no play since first seen there.
    pub fn of(impressions: &[HomeImpression], plays: &[VideoPlay]) -> Self {
        Self {
            seen: 0,
            ignored: 0,
        }
    }
}
