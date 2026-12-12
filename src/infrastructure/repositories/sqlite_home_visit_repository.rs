use crate::domain::home_visit::{HomeVisit, HomeVisitId};
use crate::infrastructure::shared::sqlite_connection::Database;
use chrono::{DateTime, Utc};

pub trait HomeVisitRepository: Send + Sync {
    /// Allocates the next id.
    fn insert(&self, started_at: DateTime<Utc>) -> anyhow::Result<HomeVisit>;
    fn find(&self, id: &HomeVisitId) -> anyhow::Result<Option<HomeVisit>>;
    fn find_latest(&self) -> anyhow::Result<Option<HomeVisit>>;
    /// Writes when the visit was last seen.
    fn save(&self, visit: &HomeVisit) -> anyhow::Result<()>;
    fn delete_started_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()>;
}

pub struct SqliteHomeVisitRepository {
    db: Database,
}

impl SqliteHomeVisitRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl HomeVisitRepository for SqliteHomeVisitRepository {
    fn insert(&self, started_at: DateTime<Utc>) -> anyhow::Result<HomeVisit> {
        Ok(HomeVisit {
            id: HomeVisitId::new(1)?,
            started_at,
            last_seen_at: started_at,
        })
    }

    fn find(&self, _id: &HomeVisitId) -> anyhow::Result<Option<HomeVisit>> {
        Ok(None)
    }

    fn find_latest(&self) -> anyhow::Result<Option<HomeVisit>> {
        Ok(None)
    }

    fn save(&self, _visit: &HomeVisit) -> anyhow::Result<()> {
        Ok(())
    }

    fn delete_started_before(&self, _cutoff: DateTime<Utc>) -> anyhow::Result<()> {
        Ok(())
    }
}
