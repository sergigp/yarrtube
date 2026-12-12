use super::playback_position::PlaybackPosition;
use super::watch_progress::WatchProgress;
use super::watched_via::WatchedVia;
use chrono::{DateTime, Duration, Utc};

/// How long after it was last played a started video is still offered to
/// continue watching.
const IN_PROGRESS_WINDOW: Duration = Duration::days(7);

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
    /// `PlaybackPosition::is_started`) and last played within the past 7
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

    pub fn is_abandoned(&self, _duration_seconds: Option<i64>, _now: DateTime<Utc>) -> bool {
        false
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
