use super::channel_handle::ChannelHandle;
use super::video_limit::VideoLimit;
use crate::domain::playlist::PlaylistPath;
use crate::domain::shared::{Quality, ReconcileInterval};
use chrono::{DateTime, Utc};

/// A channel as listed, with its count of downloaded videos not yet watched
/// and whether it has work in progress (so can't be moved yet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelView {
    pub id: ChannelHandle,
    pub name: String,
    pub youtube_channel_id: String,
    pub path: PlaylistPath,
    pub quality: Quality,
    pub video_limit: VideoLimit,
    pub reconcile_interval: ReconcileInterval,
    pub avatar_filename: Option<String>,
    pub summaries_enabled: bool,
    pub categorization_enabled: bool,
    pub unwatched_count: usize,
    pub work_in_progress: bool,
    pub last_synced_at: Option<DateTime<Utc>>,
    /// Favorite videos, Unavailable and Discarded ones not counted.
    pub favorite_count: usize,
}
