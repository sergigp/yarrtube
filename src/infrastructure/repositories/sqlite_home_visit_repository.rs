use crate::domain::home_visit::{HomeVisit, HomeVisitId};
use crate::infrastructure::shared::sqlite_connection::Database;
use anyhow::Context;
use chrono::{DateTime, Utc};
use rusqlite::{OptionalExtension, Row, params};

pub trait HomeVisitRepository: Send + Sync {
    /// Allocates the next id.
    fn insert(&self, started_at: DateTime<Utc>) -> anyhow::Result<HomeVisit>;
    fn find(&self, id: &HomeVisitId) -> anyhow::Result<Option<HomeVisit>>;
    fn find_latest(&self) -> anyhow::Result<Option<HomeVisit>>;
    /// Writes when the visit was last seen.
    fn save(&self, visit: &HomeVisit) -> anyhow::Result<()>;
    fn delete_started_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()>;
    fn list_started_since(&self, since: DateTime<Utc>) -> anyhow::Result<Vec<HomeVisit>>;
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
        let conn = self.db.write()?;
        conn.execute(
            "INSERT INTO home_visits (started_at, last_seen_at) VALUES (?1, ?1)",
            params![started_at.to_rfc3339()],
        )
        .inspect_err(|e| tracing::error!(error = %e, "failed to insert home visit"))
        .context("failed to insert home visit")?;
        Ok(HomeVisit {
            id: HomeVisitId::new(conn.last_insert_rowid())?,
            started_at,
            last_seen_at: started_at,
        })
    }

    fn find(&self, id: &HomeVisitId) -> anyhow::Result<Option<HomeVisit>> {
        let conn = self.db.read()?;
        conn.query_row(
            "SELECT id, started_at, last_seen_at FROM home_visits WHERE id = ?1",
            params![id.value()],
            Self::read_row,
        )
        .optional()
        .context("failed to find home visit")?
        .map(Self::row_to_visit)
        .transpose()
    }

    fn find_latest(&self) -> anyhow::Result<Option<HomeVisit>> {
        let conn = self.db.read()?;
        conn.query_row(
            "SELECT id, started_at, last_seen_at FROM home_visits ORDER BY id DESC LIMIT 1",
            [],
            Self::read_row,
        )
        .optional()
        .context("failed to find the latest home visit")?
        .map(Self::row_to_visit)
        .transpose()
    }

    fn save(&self, visit: &HomeVisit) -> anyhow::Result<()> {
        self.db
            .write()?
            .execute(
                "UPDATE home_visits SET last_seen_at = ?2 WHERE id = ?1",
                params![visit.id.value(), visit.last_seen_at.to_rfc3339()],
            )
            .context("failed to save home visit")?;
        Ok(())
    }

    fn delete_started_before(&self, cutoff: DateTime<Utc>) -> anyhow::Result<()> {
        self.db
            .write()?
            .execute(
                "DELETE FROM home_visits WHERE started_at < ?1",
                params![cutoff.to_rfc3339()],
            )
            .context("failed to delete old home visits")?;
        Ok(())
    }

    fn list_started_since(&self, since: DateTime<Utc>) -> anyhow::Result<Vec<HomeVisit>> {
        let conn = self.db.read()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, started_at, last_seen_at FROM home_visits
                 WHERE started_at >= ?1 ORDER BY id",
            )
            .context("failed to prepare list home visits")?;
        stmt.query_map(params![since.to_rfc3339()], Self::read_row)
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .inspect_err(|e| tracing::error!(error = %e, "failed to list home visits"))
            .context("failed to list home visits")?
            .into_iter()
            .map(Self::row_to_visit)
            .collect()
    }
}

impl SqliteHomeVisitRepository {
    fn read_row(row: &Row<'_>) -> rusqlite::Result<(i64, String, String)> {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    }

    fn row_to_visit(row: (i64, String, String)) -> anyhow::Result<HomeVisit> {
        let (id, started_at, last_seen_at) = row;
        Ok(HomeVisit {
            id: HomeVisitId::new(id)?,
            started_at: DateTime::parse_from_rfc3339(&started_at)?.with_timezone(&Utc),
            last_seen_at: DateTime::parse_from_rfc3339(&last_seen_at)?.with_timezone(&Utc),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::shared::sqlite_connection::TestDatabase;

    #[test]
    fn it_should_allocate_sequential_visit_ids() {
        let (_db, repository) = repo();

        let ids = [1, 2].map(|at| repository.insert(time(at)).unwrap().id.value());

        assert_eq!(ids, [1, 2]);
    }

    #[test]
    fn it_should_find_the_latest_visit() {
        let (_db, repository) = repo();
        repository.insert(time(1)).unwrap();
        let latest = repository.insert(time(2)).unwrap();

        assert_eq!(repository.find_latest().unwrap(), Some(latest));
    }

    #[test]
    fn it_should_save_when_a_visit_was_last_seen() {
        let (_db, repository) = repo();
        let seen_again = HomeVisit {
            last_seen_at: time(60),
            ..repository.insert(time(1)).unwrap()
        };

        repository.save(&seen_again).unwrap();

        assert_eq!(repository.find(&seen_again.id).unwrap(), Some(seen_again));
    }

    #[test]
    fn it_should_list_visits_started_since() {
        let (_db, repository) = repo();
        repository.insert(time(1)).unwrap();
        let recent = repository.insert(time(2)).unwrap();

        assert_eq!(
            repository.list_started_since(time(2)).unwrap(),
            vec![recent]
        );
    }

    #[test]
    fn it_should_delete_visits_started_before_the_cutoff() {
        let (_db, repository) = repo();
        let old = repository.insert(time(1)).unwrap();
        let kept = repository.insert(time(2)).unwrap();

        repository.delete_started_before(time(2)).unwrap();

        assert_eq!(
            [old, kept].map(|visit| repository.find(&visit.id).unwrap()),
            [None, Some(kept)]
        );
    }

    fn repo() -> (TestDatabase, SqliteHomeVisitRepository) {
        let db = TestDatabase::new();
        let repository = SqliteHomeVisitRepository::new(db.database());
        (db, repository)
    }

    fn time(seconds: i64) -> DateTime<Utc> {
        DateTime::<Utc>::from_timestamp(seconds, 0).unwrap()
    }
}
