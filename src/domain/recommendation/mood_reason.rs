/// Why a video is in a mood row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoodReason {
    TopicAffinity,
    HighAffinity { watched_share_percent: u32 },
    Mood,
}
