use crate::domain::category::CategoryId;
use crate::domain::home_visit::{HomeRow, HomeSpot, HomeVisitId, RowPosition};
use crate::domain::video::{PlaybackPosition, VideoId, YoutubeVideoId};
use crate::domain::video_play::{NewVideoPlay, PlayOrigin, PlayedSeconds, VideoPlay, VideoPlayId};
use crate::infrastructure::shared::sqlite_connection::Database;
use anyhow::Context;
use chrono::{DateTime, Utc};
use rusqlite::{OptionalExtension, Row, params};

/// A `video_plays` row as read, before its values are parsed.
struct PlayRow {
    id: i64,
    video_id: String,
    youtube_id: String,
    started_at: String,
    origin: String,
    visit_id: Option<i64>,
    row_kind: Option<String>,
    category_id: Option<String>,
    position: Option<i64>,
    furthest_position_seconds: i64,
    became_watched: bool,
    played_seconds: i64,
    engaged_at: Option<String>,
    rewatch: bool,
}

pub trait VideoPlayRepository: Send + Sync {
    /// Allocates the next id.
    fn insert(&self, play: &NewVideoPlay) -> anyhow::Result<VideoPlay>;
    fn find(&self, id: &VideoPlayId) -> anyhow::Result<Option<VideoPlay>>;
    /// Writes how far the play got.
    fn save(&self, play: &VideoPlay) -> anyhow::Result<()>;
    fn delete_started_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()>;
    fn list_started_since(&self, since: DateTime<Utc>) -> anyhow::Result<Vec<VideoPlay>>;
    /// The play of this YouTube video started last (highest id among equal
    /// starts).
    fn find_latest_of(&self, youtube_id: &YoutubeVideoId) -> anyhow::Result<Option<VideoPlay>>;
}

pub struct SqliteVideoPlayRepository {
    db: Database,
}

impl SqliteVideoPlayRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl VideoPlayRepository for SqliteVideoPlayRepository {
    fn insert(&self, play: &NewVideoPlay) -> anyhow::Result<VideoPlay> {
        let spot = play.origin.home_spot();
        let conn = self.db.write()?;
        conn.execute(
            "INSERT INTO video_plays
             (video_id, youtube_id, started_at, origin, visit_id, row_kind, category_id, position,
              rewatch)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                play.video_id.as_str(),
                play.youtube_id.as_str(),
                play.started_at.to_rfc3339(),
                play.origin.kind(),
                spot.map(|spot| spot.visit_id.value()),
                spot.map(|spot| spot.row.as_str()),
                spot.and_then(|spot| spot.row.category_id())
                    .map(|id| id.as_str()),
                spot.map(|spot| spot.position.value()),
                play.rewatch,
            ],
        )
        .inspect_err(|e| tracing::error!(error = %e, "failed to insert video play"))
        .context("failed to insert video play")?;
        Ok(VideoPlay {
            id: VideoPlayId::new(conn.last_insert_rowid())?,
            video_id: play.video_id.clone(),
            youtube_id: play.youtube_id.clone(),
            origin: play.origin.clone(),
            started_at: play.started_at,
            furthest_position: PlaybackPosition::start(),
            became_watched: false,
            played: PlayedSeconds::none(),
            engaged_at: None,
            rewatch: play.rewatch,
        })
    }

    fn find(&self, id: &VideoPlayId) -> anyhow::Result<Option<VideoPlay>> {
        let conn = self.db.read()?;
        conn.query_row(
            "SELECT id, video_id, youtube_id, started_at, origin, visit_id, row_kind,
                    category_id, position, furthest_position_seconds, became_watched,
                    played_seconds, engaged_at, rewatch
             FROM video_plays WHERE id = ?1",
            params![id.value()],
            Self::read_row,
        )
        .optional()
        .context("failed to find video play")?
        .map(Self::row_to_play)
        .transpose()
    }

    fn save(&self, play: &VideoPlay) -> anyhow::Result<()> {
        self.db
            .write()?
            .execute(
                "UPDATE video_plays
                 SET furthest_position_seconds = ?2, became_watched = ?3, engaged_at = ?4, played_seconds = ?5
                 WHERE id = ?1",
                params![
                    play.id.value(),
                    play.furthest_position.seconds(),
                    play.became_watched,
                    play.engaged_at.map(|at| at.to_rfc3339()),
                    play.played.seconds(),
                ],
            )
            .context("failed to save video play")?;
        Ok(())
    }

    fn delete_started_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()> {
        self.db
            .write()?
            .execute(
                "DELETE FROM video_plays WHERE started_at < ?1",
                params![cutoff.to_rfc3339()],
            )
            .context("failed to delete old video plays")?;
        Ok(())
    }

    fn list_started_since(&self, since: DateTime<Utc>) -> anyhow::Result<Vec<VideoPlay>> {
        let conn = self.db.read()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, video_id, youtube_id, started_at, origin, visit_id, row_kind,
                        category_id, position, furthest_position_seconds, became_watched,
                        played_seconds, engaged_at, rewatch
                 FROM video_plays WHERE started_at >= ?1 ORDER BY id",
            )
            .context("failed to prepare list video plays")?;
        stmt.query_map(params![since.to_rfc3339()], Self::read_row)
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .inspect_err(|e| tracing::error!(error = %e, "failed to list video plays"))
            .context("failed to list video plays")?
            .into_iter()
            .map(Self::row_to_play)
            .collect()
    }

    fn find_latest_of(&self, youtube_id: &YoutubeVideoId) -> anyhow::Result<Option<VideoPlay>> {
        let conn = self.db.read()?;
        conn.query_row(
            "SELECT id, video_id, youtube_id, started_at, origin, visit_id, row_kind,
                    category_id, position, furthest_position_seconds, became_watched,
                    played_seconds, engaged_at, rewatch
             FROM video_plays WHERE youtube_id = ?1 ORDER BY started_at DESC, id DESC LIMIT 1",
            params![youtube_id.as_str()],
            Self::read_row,
        )
        .optional()
        .context("failed to find latest video play")?
        .map(Self::row_to_play)
        .transpose()
    }
}

impl SqliteVideoPlayRepository {
    fn read_row(row: &Row<'_>) -> rusqlite::Result<PlayRow> {
        Ok(PlayRow {
            id: row.get(0)?,
            video_id: row.get(1)?,
            youtube_id: row.get(2)?,
            started_at: row.get(3)?,
            origin: row.get(4)?,
            visit_id: row.get(5)?,
            row_kind: row.get(6)?,
            category_id: row.get(7)?,
            position: row.get(8)?,
            furthest_position_seconds: row.get(9)?,
            became_watched: row.get(10)?,
            played_seconds: row.get(11)?,
            engaged_at: row.get(12)?,
            rewatch: row.get(13)?,
        })
    }

    fn row_to_play(row: PlayRow) -> anyhow::Result<VideoPlay> {
        let spot = match (row.visit_id, row.row_kind, row.position) {
            (Some(visit_id), Some(row_kind), Some(position)) => Some(HomeSpot {
                visit_id: HomeVisitId::new(visit_id)?,
                row: HomeRow::new(&row_kind, row.category_id.map(CategoryId::new).transpose()?)?,
                position: RowPosition::new(position)?,
            }),
            _ => None,
        };
        Ok(VideoPlay {
            id: VideoPlayId::new(row.id)?,
            video_id: VideoId::new(row.video_id)?,
            youtube_id: YoutubeVideoId::new(row.youtube_id)?,
            origin: PlayOrigin::new(&row.origin, spot)?,
            started_at: DateTime::parse_from_rfc3339(&row.started_at)?.with_timezone(&Utc),
            furthest_position: PlaybackPosition::new(row.furthest_position_seconds)?,
            became_watched: row.became_watched,
            played: PlayedSeconds::new(row.played_seconds)?,
            engaged_at: row
                .engaged_at
                .map(|at| DateTime::parse_from_rfc3339(&at))
                .transpose()?
                .map(|at| at.with_timezone(&Utc)),
            rewatch: row.rewatch,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::shared::sqlite_connection::TestDatabase;

    #[test]
    fn it_should_round_trip_a_home_play() {
        let (_db, repository) = repo();
        let spot = HomeSpot {
            visit_id: HomeVisitId::new(1).unwrap(),
            row: HomeRow::Category(CategoryId::new("chess").unwrap()),
            position: RowPosition::new(2).unwrap(),
        };

        let play = repository
            .insert(&new_play(PlayOrigin::Home(spot), 1))
            .unwrap();

        assert_eq!(repository.find(&play.id).unwrap(), Some(play));
    }

    #[test]
    fn it_should_round_trip_a_channel_play() {
        let (_db, repository) = repo();

        let play = repository
            .insert(&new_play(PlayOrigin::Channel, 1))
            .unwrap();

        assert_eq!(repository.find(&play.id).unwrap(), Some(play));
    }

    #[test]
    fn it_should_save_play_progress() {
        let (_db, repository) = repo();
        let play = repository
            .insert(&new_play(PlayOrigin::Search, 1))
            .unwrap()
            .record_progress(
                PlaybackPosition::new(90).unwrap(),
                PlayedSeconds::new(60).unwrap(),
                None,
                true,
                time(2),
            );

        repository.save(&play).unwrap();

        assert_eq!(repository.find(&play.id).unwrap(), Some(play));
    }

    #[test]
    fn it_should_round_trip_an_engaged_rewatch() {
        let (_db, repository) = repo();
        let new = NewVideoPlay {
            rewatch: true,
            ..new_play(PlayOrigin::Search, 1)
        };
        let play = VideoPlay {
            played: PlayedSeconds::new(60).unwrap(),
            engaged_at: Some(time(90)),
            ..repository.insert(&new).unwrap()
        };

        repository.save(&play).unwrap();

        assert_eq!(repository.find(&play.id).unwrap(), Some(play));
    }

    #[test]
    fn it_should_list_plays_started_since() {
        let (_db, repository) = repo();
        repository.insert(&new_play(PlayOrigin::Queue, 1)).unwrap();
        let recent = repository.insert(&new_play(PlayOrigin::Queue, 2)).unwrap();

        assert_eq!(
            repository.list_started_since(time(2)).unwrap(),
            vec![recent]
        );
    }

    #[test]
    fn it_should_find_the_latest_play_of_a_youtube_video() {
        let (_db, repository) = repo();
        repository.insert(&new_play(PlayOrigin::Queue, 2)).unwrap();
        let latest = repository.insert(&new_play(PlayOrigin::Search, 2)).unwrap();
        repository
            .insert(&NewVideoPlay {
                youtube_id: YoutubeVideoId::new("vid2").unwrap(),
                ..new_play(PlayOrigin::Queue, 3)
            })
            .unwrap();
        repository.insert(&new_play(PlayOrigin::Queue, 1)).unwrap();

        assert_eq!(
            repository
                .find_latest_of(&YoutubeVideoId::new("vid1").unwrap())
                .unwrap(),
            Some(latest)
        );
    }

    #[test]
    fn it_should_find_no_latest_play_of_an_unplayed_youtube_video() {
        let (_db, repository) = repo();
        repository.insert(&new_play(PlayOrigin::Queue, 1)).unwrap();

        assert_eq!(
            repository
                .find_latest_of(&YoutubeVideoId::new("vid2").unwrap())
                .unwrap(),
            None
        );
    }

    #[test]
    fn it_should_delete_plays_started_before_the_cutoff() {
        let (_db, repository) = repo();
        let old = repository.insert(&new_play(PlayOrigin::Queue, 1)).unwrap();
        let kept = repository.insert(&new_play(PlayOrigin::Queue, 2)).unwrap();

        repository.delete_started_before(time(2)).unwrap();

        assert_eq!(
            [old, kept.clone()].map(|play| repository.find(&play.id).unwrap()),
            [None, Some(kept)]
        );
    }

    fn repo() -> (TestDatabase, SqliteVideoPlayRepository) {
        let db = TestDatabase::new();
        let repository = SqliteVideoPlayRepository::new(db.database());
        (db, repository)
    }

    fn time(seconds: i64) -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(seconds, 0).unwrap()
    }

    fn new_play(origin: PlayOrigin, started: i64) -> NewVideoPlay {
        NewVideoPlay {
            video_id: VideoId::new("video").unwrap(),
            youtube_id: YoutubeVideoId::new("vid1").unwrap(),
            origin,
            started_at: time(started),
            rewatch: false,
        }
    }
}
