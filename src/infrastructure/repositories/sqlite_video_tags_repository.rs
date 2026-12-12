use crate::domain::category::CategoryMember;
use crate::domain::video::VideoId;
use crate::domain::video_tags::{Mood, TagAuthor, Topic, VideoTags};
use crate::infrastructure::shared::sqlite_connection::Database;
use anyhow::Context;
use chrono::{DateTime, Utc};
use rusqlite::{Connection, Params, params};

/// Stores each video's AI tags, at most one set per video. A video's tags
/// are deleted with it.
pub trait VideoTagsRepository: Send + Sync {
    /// Replaces the video's tags and topics.
    fn save(&self, tags: &VideoTags) -> anyhow::Result<()>;
    fn find_many(&self, video_ids: &[VideoId]) -> anyhow::Result<Vec<VideoTags>>;
    /// Every video's tags, by video id.
    fn list(&self) -> anyhow::Result<Vec<VideoTags>>;
    /// The tags of the videos of a channel or playlist.
    fn list_for_source(&self, source: &CategoryMember) -> anyhow::Result<Vec<VideoTags>>;
}

pub struct SqliteVideoTagsRepository {
    db: Database,
}

impl SqliteVideoTagsRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl VideoTagsRepository for SqliteVideoTagsRepository {
    fn save(&self, tags: &VideoTags) -> anyhow::Result<()> {
        let mut conn = self.db.write()?;
        Self::replace(&mut conn, tags)
            .inspect_err(
                |e| tracing::error!(video_id = %tags.video_id, error = %e, "failed to save video tags"),
            )
            .context("failed to save video tags")
    }

    fn find_many(&self, video_ids: &[VideoId]) -> anyhow::Result<Vec<VideoTags>> {
        let ids = serde_json::to_string(&video_ids.iter().map(VideoId::as_str).collect::<Vec<_>>())
            .context("failed to serialize video ids")?;
        self.select(
            "WHERE t.video_id IN (SELECT value FROM json_each(?1))",
            params![ids],
        )
    }

    fn list(&self) -> anyhow::Result<Vec<VideoTags>> {
        self.select("", [])
    }

    fn list_for_source(&self, source: &CategoryMember) -> anyhow::Result<Vec<VideoTags>> {
        match source {
            CategoryMember::Channel(id) => self.select(
                "WHERE t.video_id IN (SELECT video_id FROM channel_videos WHERE channel_id = ?1)",
                params![id.as_str()],
            ),
            CategoryMember::Playlist(id) => self.select(
                "WHERE t.video_id IN (SELECT video_id FROM playlist_videos WHERE playlist_id = ?1)",
                params![id.as_str()],
            ),
        }
    }
}

/// A `video_tags` row joined with one of its topics, if any.
struct TagRow {
    video_id: String,
    mood: Option<String>,
    model: String,
    tagged_at: String,
    topic: Option<String>,
}

impl SqliteVideoTagsRepository {
    fn replace(conn: &mut Connection, tags: &VideoTags) -> anyhow::Result<()> {
        let decided_by = match tags.decided_by {
            TagAuthor::Ai => "AI",
        };
        let transaction = conn.transaction()?;
        transaction.execute(
            "INSERT OR REPLACE INTO video_tags (video_id, mood, decided_by, model, tagged_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                tags.video_id.as_str(),
                tags.mood.map(|mood| mood.as_str()),
                decided_by,
                tags.model,
                tags.tagged_at.to_rfc3339(),
            ],
        )?;
        transaction.execute(
            "DELETE FROM video_topics WHERE video_id = ?1",
            params![tags.video_id.as_str()],
        )?;
        tags.topics
            .iter()
            .enumerate()
            .try_for_each(|(position, topic)| {
                transaction
                    .execute(
                        "INSERT INTO video_topics (video_id, topic, position) VALUES (?1, ?2, ?3)",
                        params![tags.video_id.as_str(), topic.as_str(), position as i64],
                    )
                    .map(drop)
            })?;
        transaction.commit()?;
        Ok(())
    }

    fn select(&self, filter: &str, params: impl Params) -> anyhow::Result<Vec<VideoTags>> {
        let conn = self.db.read()?;
        let rows = conn
            .prepare(&format!(
                "SELECT t.video_id, t.mood, t.model, t.tagged_at, p.topic FROM video_tags t
                 LEFT JOIN video_topics p ON p.video_id = t.video_id
                 {filter} ORDER BY t.video_id, p.position"
            ))
            .and_then(|mut statement| {
                statement
                    .query_map(params, |row| {
                        Ok(TagRow {
                            video_id: row.get(0)?,
                            mood: row.get(1)?,
                            model: row.get(2)?,
                            tagged_at: row.get(3)?,
                            topic: row.get(4)?,
                        })
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .inspect_err(|e| tracing::error!(error = %e, "failed to query video tags"))
            .context("failed to query video tags")?;
        rows.into_iter().try_fold(Vec::new(), Self::with_row)
    }

    /// `tags` with `row` added: a new video's tags, or one more topic of the
    /// last one's.
    fn with_row(mut tags: Vec<VideoTags>, row: TagRow) -> anyhow::Result<Vec<VideoTags>> {
        let video_id = VideoId::new(row.video_id)?;
        let topic = row.topic.map(Topic::new).transpose()?;
        match tags.last_mut() {
            Some(last) if last.video_id == video_id => last.topics.extend(topic),
            _ => tags.push(VideoTags {
                video_id,
                mood: row.mood.as_deref().map(Mood::parse).transpose()?,
                topics: topic.into_iter().collect(),
                decided_by: TagAuthor::Ai,
                model: row.model,
                tagged_at: DateTime::parse_from_rfc3339(&row.tagged_at)
                    .context("invalid tagged_at")?
                    .with_timezone(&Utc),
            }),
        }
        Ok(tags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::channel::ChannelHandle;
    use crate::domain::channel_video::ChannelVideo;
    use crate::domain::playlist::PlaylistId;
    use crate::domain::playlist_video::PlaylistVideo;
    use crate::domain::video::{Video, YoutubeVideoId};
    use crate::infrastructure::repositories::sqlite_channel_video_repository::{
        ChannelVideoRepository, SqliteChannelVideoRepository,
    };
    use crate::infrastructure::repositories::sqlite_playlist_video_repository::{
        PlaylistVideoRepository, SqlitePlaylistVideoRepository,
    };
    use crate::infrastructure::repositories::sqlite_video_repository::{
        SqliteVideoRepository, VideoRepository,
    };
    use crate::infrastructure::shared::sqlite_connection::TestDatabase;

    #[test]
    fn it_should_save_and_find_tags_with_their_topics_in_order() {
        let db = TestDatabase::new();
        let repository = SqliteVideoTagsRepository::new(db.database());
        let tags = tags("v1", Some(Mood::Listen), &["world-championship", "chess"]);

        repository.save(&tags).unwrap();

        assert_eq!(
            repository
                .find_many(std::slice::from_ref(&tags.video_id))
                .unwrap(),
            vec![tags]
        );
    }

    #[test]
    fn it_should_replace_a_videos_tags() {
        let db = TestDatabase::new();
        let repository = SqliteVideoTagsRepository::new(db.database());
        repository
            .save(&tags("v1", Some(Mood::Listen), &["chess", "openings"]))
            .unwrap();
        let replacement = tags("v1", Some(Mood::Focus), &["sourdough"]);

        repository.save(&replacement).unwrap();

        assert_eq!(repository.list().unwrap(), vec![replacement]);
    }

    #[test]
    fn it_should_store_tags_without_a_mood() {
        let db = TestDatabase::new();
        let repository = SqliteVideoTagsRepository::new(db.database());
        let tags = tags("v1", None, &[]);

        repository.save(&tags).unwrap();

        assert_eq!(repository.list().unwrap(), vec![tags]);
    }

    #[test]
    fn it_should_list_the_tags_of_a_channels_videos() {
        let db = TestDatabase::new();
        let repository = SqliteVideoTagsRepository::new(db.database());
        let channel = ChannelHandle::new("@chess").unwrap();
        let video = tags("v1", None, &["chess"]);
        SqliteChannelVideoRepository::new(db.database())
            .save(&ChannelVideo::create(
                channel.clone(),
                video.video_id.clone(),
                0,
                DateTime::from_timestamp(0, 0).unwrap(),
            ))
            .unwrap();
        repository.save(&video).unwrap();
        repository.save(&tags("v2", None, &[])).unwrap();

        assert_eq!(
            repository
                .list_for_source(&CategoryMember::Channel(channel))
                .unwrap(),
            vec![video]
        );
    }

    #[test]
    fn it_should_list_the_tags_of_a_playlists_videos() {
        let db = TestDatabase::new();
        let repository = SqliteVideoTagsRepository::new(db.database());
        let playlist = PlaylistId::new("PL123").unwrap();
        let video = tags("v1", None, &["chess"]);
        SqlitePlaylistVideoRepository::new(db.database())
            .save(&PlaylistVideo::create(
                playlist.clone(),
                video.video_id.clone(),
                1,
                DateTime::from_timestamp(0, 0).unwrap(),
            ))
            .unwrap();
        repository.save(&video).unwrap();
        repository.save(&tags("v2", None, &[])).unwrap();

        assert_eq!(
            repository
                .list_for_source(&CategoryMember::Playlist(playlist))
                .unwrap(),
            vec![video]
        );
    }

    #[test]
    fn it_should_delete_a_videos_tags() {
        let db = TestDatabase::new();
        let repository = SqliteVideoTagsRepository::new(db.database());
        let videos = SqliteVideoRepository::new(db.database());
        let video = Video::create(
            YoutubeVideoId::new("abc").unwrap(),
            "A video",
            DateTime::from_timestamp(0, 0).unwrap(),
        );
        videos.insert(&video).unwrap();
        repository
            .save(&tags(video.id.as_str(), None, &["chess"]))
            .unwrap();

        videos.delete(&video.id).unwrap();

        assert_eq!(repository.list().unwrap(), vec![]);
    }

    fn tags(video_id: &str, mood: Option<Mood>, topics: &[&str]) -> VideoTags {
        VideoTags {
            video_id: VideoId::new(video_id).unwrap(),
            mood,
            topics: topics.iter().map(|raw| Topic::new(*raw).unwrap()).collect(),
            decided_by: TagAuthor::Ai,
            model: "qwen3:4b".to_string(),
            tagged_at: DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        }
    }
}
