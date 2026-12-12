use super::play_origin::PlayOrigin;
use super::video_play_id::VideoPlayId;
use crate::domain::video::{PlaybackPosition, VideoId, YoutubeVideoId};
use chrono::{DateTime, Utc};

/// One playback of a video: where it started and how far it got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPlay {
    pub id: VideoPlayId,
    pub video_id: VideoId,
    pub youtube_id: YoutubeVideoId,
    pub origin: PlayOrigin,
    pub started_at: DateTime<Utc>,
    pub furthest_position: PlaybackPosition,
    pub became_watched: bool,
    /// First time the furthest position reached half the known duration, or
    /// the play made the video watched.
    pub half_watched_at: Option<DateTime<Utc>>,
    pub rewatch: bool,
}

impl VideoPlay {
    /// Furthest position becomes the larger one; once watched through it,
    /// stays so.
    pub fn record_progress(
        self,
        position: PlaybackPosition,
        duration_seconds: Option<i64>,
        became_watched: bool,
        now: DateTime<Utc>,
    ) -> Self {
        let furthest_position = if position.seconds() > self.furthest_position.seconds() {
            position
        } else {
            self.furthest_position
        };
        let halfway =
            duration_seconds.is_some_and(|duration| furthest_position.seconds() * 2 >= duration);
        Self {
            furthest_position,
            became_watched: self.became_watched || became_watched,
            half_watched_at: self
                .half_watched_at
                .or_else(|| (halfway || became_watched).then_some(now)),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn it_should_record_when_half_watched_first() {
        assert_eq!(
            progressed(play(), 50, false, now()).half_watched_at,
            Some(now())
        );
    }

    #[test]
    fn it_should_keep_the_first_half_watched_time() {
        let an_hour_ago = now() - Duration::hours(1);
        let half = progressed(play(), 50, false, an_hour_ago);

        assert_eq!(
            progressed(half, 80, true, now()).half_watched_at,
            Some(an_hour_ago)
        );
    }

    #[test]
    fn it_should_half_watch_once_watched_through() {
        assert_eq!(
            progressed(play(), 10, true, now()).half_watched_at,
            Some(now())
        );
    }

    fn now() -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(1_800_000_000, 0).unwrap()
    }

    fn play() -> VideoPlay {
        VideoPlay {
            id: VideoPlayId::new(1).unwrap(),
            video_id: VideoId::new("video").unwrap(),
            youtube_id: YoutubeVideoId::new("vid1").unwrap(),
            origin: PlayOrigin::Channel,
            started_at: now() - Duration::hours(2),
            furthest_position: PlaybackPosition::start(),
            became_watched: false,
            half_watched_at: None,
            rewatch: false,
        }
    }

    /// `play` of a 100-second video after a report at `seconds`.
    fn progressed(play: VideoPlay, seconds: i64, watched: bool, at: DateTime<Utc>) -> VideoPlay {
        play.record_progress(
            PlaybackPosition::new(seconds).unwrap(),
            Some(100),
            watched,
            at,
        )
    }
}
