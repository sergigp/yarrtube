use super::legacy_bulk_marks::LegacyBulkMarks;
use crate::domain::video::{Video, WatchedVia};
use chrono::{DateTime, Utc};

/// What a video says about its source's affinity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoOutcome {
    ReallyWatched { at: DateTime<Utc> },
    Abandoned,
    NotWatched,
}

impl VideoOutcome {
    /// Really watched: watched through playback or marked on its own (an
    /// old watch of unknown kind unless it was part of a bulk mark), or its
    /// saved position at least half of its known duration.
    pub fn of(video: &Video, legacy_bulk: &LegacyBulkMarks, now: DateTime<Utc>) -> Self {
        let marked_at = match video.watch.watched_via {
            Some(WatchedVia::Playback | WatchedVia::Manual) => video.watch.watched_at,
            Some(WatchedVia::Bulk | WatchedVia::Plex) => None,
            None => video
                .watch
                .watched_at
                .filter(|_| !legacy_bulk.contains(&video.youtube_id)),
        };
        let half_watched_at = video
            .watch
            .last_played_at
            .filter(|_| Self::is_half_watched(video));
        match marked_at.or(half_watched_at) {
            Some(at) => Self::ReallyWatched { at },
            None if video.is_abandoned(now) => Self::Abandoned,
            None => Self::NotWatched,
        }
    }

    fn is_half_watched(video: &Video) -> bool {
        video
            .download
            .duration_seconds()
            .filter(|duration| *duration > 0)
            .is_some_and(|duration| video.watch.position.seconds() * 2 >= duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shared::Quality;
    use crate::domain::video::{PlaybackPosition, WatchState, YoutubeVideoId};
    use chrono::Duration;

    #[test]
    fn it_should_count_playback_and_manual_watches_as_real() {
        assert_eq!(
            [WatchedVia::Playback, WatchedVia::Manual]
                .map(|via| outcome(video().mark_watched(an_hour_ago(), via))),
            [VideoOutcome::ReallyWatched { at: an_hour_ago() }; 2]
        );
    }

    #[test]
    fn it_should_count_half_watched_as_real() {
        assert_eq!(
            outcome(played(600, an_hour_ago())),
            VideoOutcome::ReallyWatched { at: an_hour_ago() }
        );
    }

    #[test]
    fn it_should_not_count_a_played_video_as_half_watched_if_duration_zero() {
        let zero_long = Video {
            download: Video::create(YoutubeVideoId::new("vid1").unwrap(), "Video", now())
                .start_download(now())
                .mark_downloaded(Quality::High, "Video.mp4", None, Some(0), now())
                .download,
            ..played(0, an_hour_ago())
        };

        assert_eq!(outcome(zero_long), VideoOutcome::NotWatched);
    }

    #[test]
    fn it_should_not_count_bulk_or_plex_watches() {
        assert_eq!(
            [WatchedVia::Bulk, WatchedVia::Plex]
                .map(|via| outcome(video().mark_watched(an_hour_ago(), via))),
            [VideoOutcome::NotWatched; 2]
        );
    }

    #[test]
    fn it_should_count_an_abandoned_video() {
        assert_eq!(
            outcome(played(60, now() - Duration::days(4))),
            VideoOutcome::Abandoned
        );
    }

    fn now() -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap()
    }

    fn an_hour_ago() -> DateTime<Utc> {
        now() - Duration::hours(1)
    }

    /// 20 minutes long, never played.
    fn video() -> Video {
        Video::create(YoutubeVideoId::new("vid1").unwrap(), "Video", now())
            .start_download(now())
            .mark_downloaded(Quality::High, "Video.mp4", None, Some(1200), now())
    }

    fn played(position_seconds: i64, at: DateTime<Utc>) -> Video {
        Video {
            watch: WatchState {
                position: PlaybackPosition::new(position_seconds).unwrap(),
                last_played_at: Some(at),
                ..WatchState::unwatched()
            },
            ..video()
        }
    }

    fn outcome(video: Video) -> VideoOutcome {
        VideoOutcome::of(&video, &LegacyBulkMarks::default(), now())
    }
}
