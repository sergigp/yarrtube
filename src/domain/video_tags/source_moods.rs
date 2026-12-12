use super::{Mood, VideoTags};

const MIN_TAGGED: usize = 5;
const DOMINANT_PERCENT: usize = 70;

/// How many of a source's tagged videos have each mood.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SourceMoods {
    pub listen: usize,
    pub focus: usize,
    pub light: usize,
}

impl SourceMoods {
    pub fn of(tags: &[VideoTags]) -> Self {
        let count = |mood| tags.iter().filter(|tags| tags.mood == Some(mood)).count();
        Self {
            listen: count(Mood::Listen),
            focus: count(Mood::Focus),
            light: count(Mood::Light),
        }
    }

    /// The mood of at least 70% of at least 5 videos with a mood.
    pub fn dominant(&self) -> Option<Mood> {
        let total = self.listen + self.focus + self.light;
        [
            (Mood::Listen, self.listen),
            (Mood::Focus, self.focus),
            (Mood::Light, self.light),
        ]
        .into_iter()
        .find(|(_, count)| total >= MIN_TAGGED && count * 100 >= total * DOMINANT_PERCENT)
        .map(|(mood, _)| mood)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_find_the_mood_of_70_percent() {
        assert_eq!(moods(7, 3).dominant(), Some(Mood::Listen));
    }

    #[test]
    fn it_should_count_every_mood_in_the_total() {
        let moods = SourceMoods {
            listen: 7,
            focus: 0,
            light: 3,
        };

        assert_eq!(moods.dominant(), Some(Mood::Listen));
    }

    #[test]
    fn it_should_find_no_mood_if_mixed() {
        assert_eq!(moods(5, 5).dominant(), None);
    }

    #[test]
    fn it_should_find_no_mood_with_fewer_than_5() {
        assert_eq!(moods(4, 0).dominant(), None);
    }

    fn moods(listen: usize, focus: usize) -> SourceMoods {
        SourceMoods {
            listen,
            focus,
            light: 0,
        }
    }
}
