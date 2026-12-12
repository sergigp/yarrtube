/// What one tagging backfill found and queued.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TagBackfill {
    pub eligible: usize,
    pub queued: usize,
    pub already_tagged: usize,
    pub skipped: usize,
}
