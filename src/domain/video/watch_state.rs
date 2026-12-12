use super::playback_position::PlaybackPosition;
use super::watch_progress::WatchProgress;
use super::watched_via::WatchedVia;
use chrono::{DateTime, Duration, Utc};

/// How long after it was last played a started video is still offered to
/// continue watching.
const IN_PROGRESS_WINDOW: Duration = Duration::days(5);

/// How long a video dropped early is left before it counts as abandoned.
const ABANDONED_AFTER: Duration = Duration::days(3);
const ABANDONED_MAX_SHARE_PERCENT: i64 = 10;

const WATCHED_THRESHOLD: f64 = 0.9;

/// Whether a video was watched, how far playback got and when it was last
/// played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchState {
    pub watched_at: Option<DateTime<Utc>>,
    pub position: PlaybackPosition,
    pub last_played_at: Option<DateTime<Utc>>,
    /// `None` while unwatched, and for watches recorded before it was known.
    pub watched_via: Option<WatchedVia>,
}

impl WatchState {
    /// Never watched nor played.
    pub fn unwatched() -> Self {
        Self {
            watched_at: None,
            position: PlaybackPosition::start(),
            last_played_at: None,
            watched_via: None,
        }
    }

    pub fn is_watched(&self) -> bool {
        self.watched_at.is_some()
    }

    /// Unwatched, position started against `duration_seconds` (see
    /// `PlaybackPosition::is_started`) and last played within the past 5
    /// days of `now`: worth offering to continue watching.
    pub fn is_continuable(&self, duration_seconds: Option<i64>, now: DateTime<Utc>) -> bool {
        !self.is_watched()
            && self.position.is_started(duration_seconds)
            && self
                .last_played_at
                .is_some_and(|played_at| now - played_at <= IN_PROGRESS_WINDOW)
    }

    /// Watched ⇒ watched; position started against `duration_seconds` ⇒
    /// in progress; else unplayed: a video only sampled is not worth
    /// resuming.
    pub fn progress(&self, duration_seconds: Option<i64>) -> WatchProgress {
        match (
            self.is_watched(),
            self.position.is_started(duration_seconds),
        ) {
            (true, _) => WatchProgress::Watched,
            (false, true) => WatchProgress::InProgress(self.position),
            (false, false) => WatchProgress::Unplayed,
        }
    }

    /// The latest of when it was watched and when it was last played.
    pub fn changed_at(&self) -> Option<DateTime<Utc>> {
        self.watched_at.max(self.last_played_at)
    }

    /// The state Plex reports, played at `played_at`: watched ⇒ watched and
    /// last played then, position back to the start; in progress ⇒
    /// unwatched at that position, last played then; unplayed ⇒ unwatched
    /// at the start, last played time kept.
    pub fn adopt(self, progress: WatchProgress, played_at: DateTime<Utc>) -> Self {
        match progress {
            WatchProgress::Watched => Self {
                watched_at: Some(played_at),
                position: PlaybackPosition::start(),
                last_played_at: Some(played_at),
                watched_via: Some(WatchedVia::Plex),
            },
            WatchProgress::InProgress(position) => Self {
                watched_at: None,
                position,
                last_played_at: Some(played_at),
                watched_via: None,
            },
            WatchProgress::Unplayed => Self {
                watched_at: None,
                position: PlaybackPosition::start(),
                watched_via: None,
                ..self
            },
        }
    }

    /// Unwatched, last played more than 3 days before `now` and dropped in
    /// the first 10% of `duration_seconds`, the known duration.
    pub fn is_abandoned(&self, duration_seconds: Option<i64>, now: DateTime<Utc>) -> bool {
        !self.is_watched()
            && self
                .last_played_at
                .is_some_and(|played_at| now - played_at > ABANDONED_AFTER)
            && duration_seconds.is_some_and(|duration| {
                self.position.seconds() * 100 <= duration * ABANDONED_MAX_SHARE_PERCENT
            })
    }

    /// Watched `now` through `via`, its position back to the start.
    pub fn mark_watched(self, now: DateTime<Utc>, via: WatchedVia) -> Self {
        Self {
            watched_at: Some(now),
            position: PlaybackPosition::start(),
            watched_via: Some(via),
            ..self
        }
    }

    /// Updates the watch state from how far playback got against
    /// `duration_seconds`, the known duration. An unwatched video becomes
    /// watched at 90%; a watched one becomes unwatched again once a rewatch
    /// counts as started (see `PlaybackPosition::is_started`), as long as it
    /// is still below 90%. With no known duration
    /// an unwatched video only keeps the position. Whatever the outcome, the
    /// video counts as played `now`. A report is stale when its playback
    /// began with the video unwatched (`was_watched` false) but the video is
    /// now watched: it was marked watched since, so the state is returned
    /// unchanged, not even played.
    pub fn record_playback(
        self,
        position: PlaybackPosition,
        duration_seconds: Option<i64>,
        was_watched: bool,
        now: DateTime<Utc>,
    ) -> Self {
        if !was_watched && self.is_watched() {
            return self;
        }
        let progress = duration_seconds.map(|duration| position.seconds() as f64 / duration as f64);
        let updated = match (self.is_watched(), progress) {
            (true, Some(progress))
                if position.is_started(duration_seconds) && progress < WATCHED_THRESHOLD =>
            {
                Self {
                    watched_at: None,
                    position,
                    watched_via: None,
                    ..self
                }
            }
            (true, _) => self,
            (false, Some(progress)) if progress >= WATCHED_THRESHOLD => {
                self.mark_watched(now, WatchedVia::Playback)
            }
            (false, _) => Self { position, ..self },
        };
        Self {
            last_played_at: Some(now),
            ..updated
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_abandon_a_video_dropped_early_3_days_ago() {
        assert!(played(120, 4).is_abandoned(Some(1200), now()));
    }

    #[test]
    fn it_should_not_abandon_a_recently_dropped_video() {
        assert!(!played(120, 2).is_abandoned(Some(1200), now()));
    }

    #[test]
    fn it_should_not_abandon_a_video_dropped_exactly_3_days_ago() {
        assert!(!played(120, 3).is_abandoned(Some(1200), now()));
    }

    #[test]
    fn it_should_not_abandon_a_video_played_past_10_percent() {
        assert!(!played(180, 4).is_abandoned(Some(1200), now()));
    }

    #[test]
    fn it_should_not_abandon_a_never_played_video() {
        assert!(!WatchState::unwatched().is_abandoned(Some(1200), now()));
    }

    #[test]
    fn it_should_not_abandon_a_video_of_unknown_duration() {
        assert!(!played(10, 4).is_abandoned(None, now()));
    }

    #[test]
    fn it_should_continue_only_within_5_days() {
        assert_eq!(
            [5, 6].map(|days_ago| played(600, days_ago).is_continuable(None, now())),
            [true, false]
        );
    }

    fn now() -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap()
    }

    fn played(position_seconds: i64, days_ago: i64) -> WatchState {
        WatchState {
            position: PlaybackPosition::new(position_seconds).unwrap(),
            last_played_at: Some(now() - Duration::days(days_ago)),
            ..WatchState::unwatched()
        }
    }
}
