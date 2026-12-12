use crate::domain::category::CategoryId;
use crate::domain::home_visit::{HomeImpression, HomeRow, HomeSpot, HomeVisitId, RowPosition};
use crate::domain::video::{VideoId, YoutubeVideoId};
use crate::infrastructure::shared::sqlite_connection::Database;
use anyhow::Context;
use chrono::{DateTime, Utc};
use rusqlite::{Row, params};

/// A `home_impressions` row as read, before its values are parsed.
struct ImpressionRow {
    visit_id: i64,
    youtube_id: String,
    video_id: String,
    row_kind: String,
    category_id: Option<String>,
    position: i64,
    seen_at: String,
}

pub trait HomeImpressionRepository: Send + Sync {
    /// Idempotent per (visit, YouTube video): the first is kept.
    fn insert(&self, impression: &HomeImpression) -> anyhow::Result<()>;
    fn list_seen_since(&self, since: DateTime<Utc>) -> anyhow::Result<Vec<HomeImpression>>;
    fn delete_seen_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()>;
}

pub struct SqliteHomeImpressionRepository {
    db: Database,
}

impl SqliteHomeImpressionRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl HomeImpressionRepository for SqliteHomeImpressionRepository {
    fn insert(&self, impression: &HomeImpression) -> anyhow::Result<()> {
        let spot = &impression.spot;
        self.db
            .write()?
            .execute(
                "INSERT INTO home_impressions
                 (visit_id, youtube_id, video_id, row_kind, category_id, position, seen_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT (visit_id, youtube_id) DO NOTHING",
                params![
                    spot.visit_id.value(),
                    impression.youtube_id.as_str(),
                    impression.video_id.as_str(),
                    spot.row.as_str(),
                    spot.row.category_id().map(|id| id.as_str()),
                    spot.position.value(),
                    impression.seen_at.to_rfc3339(),
                ],
            )
            .inspect_err(|e| tracing::error!(error = %e, "failed to insert home impression"))
            .context("failed to insert home impression")?;
        Ok(())
    }

    fn list_seen_since(&self, since: DateTime<Utc>) -> anyhow::Result<Vec<HomeImpression>> {
        let conn = self.db.read()?;
        let mut stmt = conn
            .prepare(
                "SELECT visit_id, youtube_id, video_id, row_kind, category_id, position, seen_at
                 FROM home_impressions WHERE seen_at >= ?1 ORDER BY visit_id, rowid",
            )
            .context("failed to prepare list home impressions")?;
        stmt.query_map(params![since.to_rfc3339()], Self::read_row)
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .inspect_err(|e| tracing::error!(error = %e, "failed to list home impressions"))
            .context("failed to list home impressions")?
            .into_iter()
            .map(Self::row_to_impression)
            .collect()
    }

    fn delete_seen_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()> {
        self.db
            .write()?
            .execute(
                "DELETE FROM home_impressions WHERE seen_at < ?1",
                params![cutoff.to_rfc3339()],
            )
            .context("failed to delete old home impressions")?;
        Ok(())
    }
}

impl SqliteHomeImpressionRepository {
    fn read_row(row: &Row<'_>) -> rusqlite::Result<ImpressionRow> {
        Ok(ImpressionRow {
            visit_id: row.get(0)?,
            youtube_id: row.get(1)?,
            video_id: row.get(2)?,
            row_kind: row.get(3)?,
            category_id: row.get(4)?,
            position: row.get(5)?,
            seen_at: row.get(6)?,
        })
    }

    fn row_to_impression(row: ImpressionRow) -> anyhow::Result<HomeImpression> {
        let category_id = row.category_id.map(CategoryId::new).transpose()?;
        Ok(HomeImpression {
            spot: HomeSpot {
                visit_id: HomeVisitId::new(row.visit_id)?,
                row: HomeRow::new(&row.row_kind, category_id)?,
                position: RowPosition::new(row.position)?,
            },
            youtube_id: YoutubeVideoId::new(row.youtube_id)?,
            video_id: VideoId::new(row.video_id)?,
            seen_at: DateTime::parse_from_rfc3339(&row.seen_at)?.with_timezone(&Utc),
        })
    }
}
