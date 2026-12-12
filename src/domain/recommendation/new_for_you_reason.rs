/// Why a "New for you" card is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewForYouReason {
    HighAffinity { watched_share_percent: u32 },
    FreshFromFollowed,
    Wildcard,
}
