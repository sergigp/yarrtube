use crate::domain::video::{Video, YoutubeVideoId};
use chrono::{DateTime, Duration, Utc};
use std::collections::{HashMap, HashSet};

const BULK_WINDOW: Duration = Duration::seconds(5);
const BULK_SIZE: usize = 3;

/// YouTube videos whose old watch (no `watched_via`) was one of at least 3
/// within 5 seconds: a bulk mark.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LegacyBulkMarks(HashSet<YoutubeVideoId>);

impl LegacyBulkMarks {
    pub fn among(videos: &[Video]) -> Self {
        let watched: HashMap<&YoutubeVideoId, DateTime<Utc>> = videos
            .iter()
            .filter(|video| video.watch.watched_via.is_none())
            .filter_map(|video| video.watch.watched_at.map(|at| (&video.youtube_id, at)))
            .collect();
        let mut times: Vec<DateTime<Utc>> = watched.values().copied().collect();
        times.sort();
        let flagged = watched
            .into_iter()
            .filter(|(_, at)| Self::close_to(&times, *at) >= BULK_SIZE)
            .map(|(youtube_id, _)| youtube_id.clone())
            .collect();
        Self(flagged)
    }

    pub fn contains(&self, youtube_id: &YoutubeVideoId) -> bool {
        self.0.contains(youtube_id)
    }

    /// How many of `sorted_times` are within 5 seconds of `at`.
    fn close_to(sorted_times: &[DateTime<Utc>], at: DateTime<Utc>) -> usize {
        let from = sorted_times.partition_point(|time| *time < at - BULK_WINDOW);
        let to = sorted_times.partition_point(|time| *time <= at + BULK_WINDOW);
        to - from
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::video::{WatchState, WatchedVia};
    use chrono::{DateTime, Utc};

    #[test]
    fn it_should_flag_3_watches_within_5_seconds() {
        let videos = [watched("a", 100), watched("b", 102), watched("c", 105)];

        assert_eq!(LegacyBulkMarks::among(&videos), flagged(&["a", "b", "c"]));
    }

    #[test]
    fn it_should_not_flag_2_close_watches() {
        let videos = [watched("a", 100), watched("b", 103), watched("c", 200)];

        assert_eq!(LegacyBulkMarks::among(&videos), flagged(&[]));
    }

    #[test]
    fn it_should_count_copies_of_one_youtube_video_once() {
        let videos = [watched("a", 100), watched("a", 100), watched("b", 101)];

        assert_eq!(LegacyBulkMarks::among(&videos), flagged(&[]));
    }

    #[test]
    fn it_should_ignore_watches_with_a_known_kind() {
        let manual = |youtube_id: &str| Video {
            watch: WatchState {
                watched_via: Some(WatchedVia::Manual),
                ..watched(youtube_id, 100).watch
            },
            ..watched(youtube_id, 100)
        };
        let videos = [watched("a", 100), watched("b", 100), manual("c")];

        assert_eq!(LegacyBulkMarks::among(&videos), flagged(&[]));
    }

    /// Watched at `at_seconds`, how not recorded.
    fn watched(youtube_id: &str, at_seconds: i64) -> Video {
        let at = DateTime::<Utc>::from_timestamp(at_seconds, 0).unwrap();
        let youtube_id = YoutubeVideoId::new(youtube_id).unwrap();
        Video {
            watch: WatchState {
                watched_at: Some(at),
                ..WatchState::unwatched()
            },
            ..Video::create(youtube_id, "Video", at)
        }
    }

    fn flagged(youtube_ids: &[&str]) -> LegacyBulkMarks {
        LegacyBulkMarks(
            youtube_ids
                .iter()
                .map(|id| YoutubeVideoId::new(*id).unwrap())
                .collect(),
        )
    }
}
