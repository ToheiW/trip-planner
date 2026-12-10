use std::path::Path;
use std::sync::MutexGuard;

use rusqlite::{params, Connection, Transaction};

use super::assets::PostCommitEffects;
use super::types::VaultError;
use super::VaultService;

const MIGRATION_0001: &str = include_str!("../../migrations/0001_initial.sql");
const MIGRATION_0002: &str = include_str!("../../migrations/0002_schedule_entries.sql");
const MIGRATION_0003: &str = include_str!("../../migrations/0002_cards_and_camera.sql");
const MIGRATION_0004: &str = include_str!("../../migrations/0004_groups.sql");

pub(super) fn open_connection(db_path: &Path) -> Result<Connection, VaultError> {
    let mut conn = Connection::open(db_path)?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA busy_timeout = 5000;",
    )?;
    run_migrations(&mut conn)?;
    Ok(conn)
}

fn run_migrations(conn: &mut Connection) -> Result<(), VaultError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );",
    )?;

    let migrations: &[(i64, &str)] = &[
        (1, MIGRATION_0001),
        (2, MIGRATION_0002),
        (3, MIGRATION_0003),
        (4, MIGRATION_0004),
    ];
    for (version, sql) in migrations {
        let already_applied: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM _migrations WHERE version = ?1)",
            params![version],
            |row| row.get(0),
        )?;
        if !already_applied {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO _migrations (version, applied_at) VALUES (?1, datetime('now'))",
                params![version],
            )?;
            tx.commit()?;
        }
    }
    Ok(())
}

impl VaultService {
    fn lock_conn(&self) -> Result<MutexGuard<'_, Connection>, VaultError> {
        self.conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))
    }

    pub fn data_version(&self) -> Result<i64, VaultError> {
        self.with_read(|conn| {
            let version: i64 = conn.query_row("PRAGMA data_version", [], |row| row.get(0))?;
            Ok(version)
        })
    }

    pub(super) fn with_read<T, F>(&self, f: F) -> Result<T, VaultError>
    where
        F: FnOnce(&Connection) -> Result<T, VaultError>,
    {
        let conn = self.lock_conn()?;
        f(&conn)
    }

    pub(super) fn with_read_tx<T, F>(&self, f: F) -> Result<T, VaultError>
    where
        F: FnOnce(&Transaction<'_>) -> Result<T, VaultError>,
    {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        let result = f(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    pub(super) fn with_tx<T, F>(&self, f: F) -> Result<T, VaultError>
    where
        F: FnOnce(&Transaction<'_>, &mut PostCommitEffects) -> Result<T, VaultError>,
    {
        let (result, effects) = {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            let mut effects = PostCommitEffects::new();
            let result = f(&tx, &mut effects)?;
            tx.commit()?;
            (result, effects)
        };
        effects.execute(&self.vault_root);
        Ok(result)
    }

    #[cfg(test)]
    pub(crate) fn count_sql_statements<T, F>(&self, f: F) -> (usize, T)
    where
        F: FnOnce() -> T,
    {
        use std::cell::Cell;
        use std::time::Duration;

        thread_local! {
            static SQL_STATEMENT_COUNT: Cell<usize> = const { Cell::new(0) };
        }

        fn record_statement(_sql: &str, _duration: Duration) {
            SQL_STATEMENT_COUNT.with(|count| count.set(count.get() + 1));
        }

        SQL_STATEMENT_COUNT.with(|count| count.set(0));
        {
            let mut conn = self
                .lock_conn()
                .expect("lock vault connection for SQL profiling");
            conn.profile(Some(record_statement));
        }

        let result = f();

        {
            let mut conn = self
                .lock_conn()
                .expect("lock vault connection to clear SQL profiling");
            conn.profile(None);
        }

        let count = SQL_STATEMENT_COUNT.with(|count| count.get());
        (count, result)
    }
}
