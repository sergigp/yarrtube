use crate::domain::video_play::VideoPlay;
use chrono::Duration;

const HIT_WITHIN: Duration = Duration::hours(12);

/// From the home, not a rewatch, half watched within 12 h of starting.
pub fn is_home_hit(play: &VideoPlay) -> bool {
    play.origin.home_spot().is_some()
        && !play.rewatch
        && play
            .half_watched_at
            .is_some_and(|at| at - play.started_at <= HIT_WITHIN)
}
