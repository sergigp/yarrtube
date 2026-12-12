use crate::domain::home_visit::HomeImpression;
use crate::infrastructure::shared::sqlite_connection::Database;
use chrono::{DateTime, Utc};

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
    fn insert(&self, _impression: &HomeImpression) -> anyhow::Result<()> {
        Ok(())
    }

    fn list_seen_since(&self, _since: DateTime<Utc>) -> anyhow::Result<Vec<HomeImpression>> {
        Ok(Vec::new())
    }

    fn delete_seen_before(&self, _cutoff: DateTime<Utc>) -> anyhow::Result<()> {
        Ok(())
    }
}
