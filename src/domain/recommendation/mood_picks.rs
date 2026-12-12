use super::mood_pick::MoodPick;

/// The two mood rows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoodPicks {
    pub listen: Vec<MoodPick>,
    pub focus: Vec<MoodPick>,
}

impl MoodPicks {
    pub fn is_empty(&self) -> bool {
        self.listen.is_empty() && self.focus.is_empty()
    }
}
