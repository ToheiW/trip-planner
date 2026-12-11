use std::path::Path;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

use rusqlite::{params, Connection, ErrorCode, Transaction, TransactionBehavior};

use super::assets::PostCommitEffects;
use super::types::VaultError;
use super::VaultService;

const MIGRATION_0001: &str = include_str!("../../migrations/0001_initial.sql");
const MIGRATION_0002: &str = include_str!("../../migrations/0002_schedule_entries.sql");
const MIGRATION_0003: &str = include_str!("../../migrations/0002_cards_and_camera.sql");
const MIGRATION_0004: &str = include_str!("../../migrations/0004_groups.sql");
const MIGRATION_0005: &str = include_str!("../../migrations/0005_categories.sql");
const MIGRATION_0006: &str = include_str!("../../migrations/0006_budgeting.sql");
const MIGRATION_0007: &str = include_str!("../../migrations/0007_locations_and_routes.sql");
const MIGRATION_0008: &str = include_str!("../../migrations/0008_route_polylines.sql");

const BUSY_TIMEOUT_MS: u64 = 5000;

pub(super) fn open_connection(db_path: &Path) -> Result<Connection, VaultError> {
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(Duration::from_millis(BUSY_TIMEOUT_MS))?;
    conn.execute_batch("PRAGMA busy_timeout = 5000; PRAGMA foreign_keys = ON;")?;
    enable_wal_mode(&conn)?;
    run_migrations(&mut conn)?;
    Ok(conn)
}

/// Switches the connection to WAL mode, retrying briefly if another process is
/// simultaneously transitioning a brand-new database into WAL mode (SQLite can
/// return `SQLITE_BUSY` immediately during concurrent journal-mode transitions).
fn enable_wal_mode(conn: &Connection) -> Result<(), VaultError> {
    let deadline = Instant::now() + Duration::from_millis(BUSY_TIMEOUT_MS);
    loop {
        match conn.query_row("PRAGMA journal_mode = WAL;", [], |row| {
            row.get::<_, String>(0)
        }) {
            Ok(_) => return Ok(()),
            Err(rusqlite::Error::SqliteFailure(err, _))
                if matches!(err.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
                    && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(err) => return Err(VaultError::Db(err)),
        }
    }
}

fn run_migrations(conn: &mut Connection) -> Result<(), VaultError> {
    {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS _migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            );",
        )?;
        tx.commit()?;
    }

    let migrations: &[(i64, &str)] = &[
        (1, MIGRATION_0001),
        (2, MIGRATION_0002),
        (3, MIGRATION_0003),
        (4, MIGRATION_0004),
        (5, MIGRATION_0005),
        (6, MIGRATION_0006),
        (7, MIGRATION_0007),
        (8, MIGRATION_0008),
    ];
    for (version, sql) in migrations {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let already_applied: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM _migrations WHERE version = ?1)",
            params![version],
            |row| row.get(0),
        )?;
        if !already_applied {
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
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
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
