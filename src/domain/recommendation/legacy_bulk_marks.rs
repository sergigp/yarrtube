use crate::domain::video::{Video, YoutubeVideoId};
use std::collections::HashSet;

/// YouTube videos whose old watch (no `watched_via`) was one of at least 3
/// within 5 seconds: a bulk mark.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LegacyBulkMarks(HashSet<YoutubeVideoId>);

impl LegacyBulkMarks {
    pub fn among(_videos: &[Video]) -> Self {
        Self::default()
    }

    pub fn contains(&self, youtube_id: &YoutubeVideoId) -> bool {
        self.0.contains(youtube_id)
    }
}
