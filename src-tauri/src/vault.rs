use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

const MIGRATION_0001: &str = include_str!("../migrations/0001_initial.sql");

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Vault error: {0}")]
    Internal(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trip {
    pub id: String,
    pub title: String,
    pub start_date: Option<String>,
    pub camera_x: f64,
    pub camera_y: f64,
    pub camera_zoom: f64,
    pub day_count: usize,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub day_id: String,
    pub name: String,
    pub is_default_all_day: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleDay {
    pub id: String,
    pub trip_id: String,
    pub sort_order: i64,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTripInput {
    pub title: String,
    pub start_date: Option<String>,
    pub day_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTripInput {
    pub id: String,
    pub title: String,
    pub start_date: Option<String>,
    pub day_count: Option<usize>,
}

pub struct VaultService {
    vault_root: PathBuf,
    conn: Mutex<Connection>,
}

impl VaultService {
    pub fn default_vault_root() -> Result<PathBuf, VaultError> {
        let home = dirs::home_dir()
            .ok_or_else(|| VaultError::Internal("Could not resolve home directory".into()))?;
        Ok(home.join("TripVault"))
    }

    pub fn open(vault_root: PathBuf) -> Result<Self, VaultError> {
        fs::create_dir_all(&vault_root)?;
        fs::create_dir_all(vault_root.join("assets"))?;

        let db_path = vault_root.join("trip_planner.db");
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;",
        )?;

        run_migrations(&conn)?;

        Ok(Self {
            vault_root,
            conn: Mutex::new(conn),
        })
    }

    pub fn vault_root(&self) -> &PathBuf {
        &self.vault_root
    }

    pub fn trip_assets_dir(&self, trip_id: &str) -> PathBuf {
        self.vault_root.join("assets").join(trip_id)
    }

    pub fn list_trips(&self) -> Result<Vec<Trip>, VaultError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let mut stmt = conn.prepare(
            "SELECT t.id, t.title, t.start_date, t.camera_x, t.camera_y, t.camera_zoom,
                    COUNT(d.id) AS day_count, t.created_at, t.updated_at
             FROM trips t
             LEFT JOIN schedule_days d ON d.trip_id = t.id
             GROUP BY t.id
             ORDER BY t.created_at DESC, t.title ASC",
        )?;

        let rows = stmt.query_map([], |row| {
            let day_count: i64 = row.get(6)?;
            Ok(Trip {
                id: row.get(0)?,
                title: row.get(1)?,
                start_date: row.get(2)?,
                camera_x: row.get(3)?,
                camera_y: row.get(4)?,
                camera_zoom: row.get(5)?,
                day_count: day_count.max(0) as usize,
                created_at: row.get(7)?,
                updated_at: row.get(8)?,
            })
        })?;

        let mut trips = Vec::new();
        for row in rows {
            trips.push(row?);
        }
        Ok(trips)
    }

    pub fn create_trip(&self, input: CreateTripInput) -> Result<Trip, VaultError> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(VaultError::Validation("Trip title cannot be empty".into()));
        }
        let day_count = input.day_count.unwrap_or(3);
        if day_count == 0 {
            return Err(VaultError::Validation("Trip must have at least 1 day".into()));
        }

        let start_date = input
            .start_date
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let trip_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO trips (id, title, start_date, camera_x, camera_y, camera_zoom, created_at, updated_at)
             VALUES (?1, ?2, ?3, 0.0, 0.0, 1.0, ?4, ?4)",
            params![trip_id, title, start_date, now],
        )?;

        for sort_order in 0..day_count {
            insert_schedule_day_with_all_day_section(&tx, &trip_id, sort_order as i64)?;
        }
        tx.commit()?;

        fs::create_dir_all(self.trip_assets_dir(&trip_id))?;

        Ok(Trip {
            id: trip_id,
            title,
            start_date,
            camera_x: 0.0,
            camera_y: 0.0,
            camera_zoom: 1.0,
            day_count,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn get_trip_schedule_days(&self, trip_id: &str) -> Result<Vec<ScheduleDay>, VaultError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM trips WHERE id = ?1)",
            params![trip_id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(VaultError::NotFound(format!("Trip {trip_id} not found")));
        }

        let mut day_stmt = conn.prepare(
            "SELECT id, trip_id, sort_order
             FROM schedule_days
             WHERE trip_id = ?1
             ORDER BY sort_order ASC",
        )?;
        let day_rows = day_stmt.query_map(params![trip_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;

        let mut sec_stmt = conn.prepare(
            "SELECT id, day_id, name, is_default_all_day, sort_order
             FROM sections
             WHERE day_id = ?1
             ORDER BY sort_order ASC",
        )?;

        let mut days = Vec::new();
        for day_res in day_rows {
            let (id, t_id, sort_order) = day_res?;
            let sec_rows = sec_stmt.query_map(params![id], |row| {
                let is_default: i64 = row.get(3)?;
                Ok(Section {
                    id: row.get(0)?,
                    day_id: row.get(1)?,
                    name: row.get(2)?,
                    is_default_all_day: is_default != 0,
                    sort_order: row.get(4)?,
                })
            })?;
            let mut sections = Vec::new();
            for sec in sec_rows {
                sections.push(sec?);
            }
            days.push(ScheduleDay {
                id,
                trip_id: t_id,
                sort_order,
                sections,
            });
        }
        Ok(days)
    }

    pub fn update_trip(&self, input: UpdateTripInput) -> Result<Trip, VaultError> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(VaultError::Validation("Trip title cannot be empty".into()));
        }
        if let Some(0) = input.day_count {
            return Err(VaultError::Validation("Trip must have at least 1 day".into()));
        }

        let start_date = input
            .start_date
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let now = Utc::now().to_rfc3339();

        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let tx = conn.transaction()?;

        let updated_rows = tx.execute(
            "UPDATE trips SET title = ?1, start_date = ?2, updated_at = ?3 WHERE id = ?4",
            params![title, start_date, now, input.id],
        )?;
        if updated_rows == 0 {
            return Err(VaultError::NotFound(format!("Trip {} not found", input.id)));
        }

        if let Some(target_days) = input.day_count {
            let current_days: usize = tx.query_row(
                "SELECT COUNT(*) FROM schedule_days WHERE trip_id = ?1",
                params![input.id],
                |row| row.get::<_, i64>(0),
            )? as usize;

            if target_days > current_days {
                for sort_order in current_days..target_days {
                    insert_schedule_day_with_all_day_section(&tx, &input.id, sort_order as i64)?;
                }
            } else if target_days < current_days {
                let to_remove = current_days - target_days;
                tx.execute(
                    "DELETE FROM schedule_days
                     WHERE id IN (
                         SELECT id FROM schedule_days
                         WHERE trip_id = ?1
                         ORDER BY sort_order DESC
                         LIMIT ?2
                     )",
                    params![input.id, to_remove as i64],
                )?;
            }
        }

        let trip = tx.query_row(
            "SELECT t.id, t.title, t.start_date, t.camera_x, t.camera_y, t.camera_zoom,
                    COUNT(d.id) AS day_count, t.created_at, t.updated_at
             FROM trips t
             LEFT JOIN schedule_days d ON d.trip_id = t.id
             WHERE t.id = ?1
             GROUP BY t.id",
            params![input.id],
            |row| {
                let day_count: i64 = row.get(6)?;
                Ok(Trip {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    start_date: row.get(2)?,
                    camera_x: row.get(3)?,
                    camera_y: row.get(4)?,
                    camera_zoom: row.get(5)?,
                    day_count: day_count.max(0) as usize,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            },
        )?;

        tx.commit()?;
        Ok(trip)
    }

    pub fn delete_trip(&self, trip_id: &str) -> Result<(), VaultError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let deleted = conn.execute("DELETE FROM trips WHERE id = ?1", params![trip_id])?;
        if deleted == 0 {
            return Err(VaultError::NotFound(format!("Trip {trip_id} not found")));
        }
        drop(conn);

        let assets_dir = self.trip_assets_dir(trip_id);
        if assets_dir.exists() {
            fs::remove_dir_all(assets_dir)?;
        }

        Ok(())
    }
}

fn insert_schedule_day_with_all_day_section(
    conn: &Connection,
    trip_id: &str,
    sort_order: i64,
) -> Result<(), VaultError> {
    let day_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO schedule_days (id, trip_id, sort_order) VALUES (?1, ?2, ?3)",
        params![day_id, trip_id, sort_order],
    )?;
    let section_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO sections (id, day_id, name, is_default_all_day, sort_order)
         VALUES (?1, ?2, 'All-Day', 1, 0)",
        params![section_id, day_id],
    )?;
    Ok(())
}

fn run_migrations(conn: &Connection) -> Result<(), VaultError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );",
    )?;

    let migrations: &[(i64, &str)] = &[(1, MIGRATION_0001)];
    for (version, sql) in migrations {
        let already_applied: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM _migrations WHERE version = ?1)",
            params![version],
            |row| row.get(0),
        )?;
        if !already_applied {
            conn.execute_batch(sql)?;
            conn.execute(
                "INSERT INTO _migrations (version, applied_at) VALUES (?1, datetime('now'))",
                params![version],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn open_initializes_vault_directories_and_database_offline() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");

        let service = VaultService::open(vault_root.clone()).expect("open should succeed");

        assert!(vault_root.exists(), "Vault root should be created");
        assert!(vault_root.join("assets").exists(), "assets dir should be created");
        assert!(vault_root.join("trip_planner.db").exists(), "SQLite db should be created");

        let trips = service.list_trips().expect("list_trips should succeed");
        assert!(trips.is_empty());
    }

    #[test]
    fn create_trip_defaults_to_three_days_each_with_all_day_section_and_persists() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let service = VaultService::open(vault_root.clone()).unwrap();

        let created = service
            .create_trip(CreateTripInput {
                title: "Siquijor Getaway".into(),
                start_date: Some("2026-06-12".into()),
                day_count: None,
            })
            .expect("create_trip should succeed");

        assert_eq!(created.title, "Siquijor Getaway");
        assert_eq!(created.start_date.as_deref(), Some("2026-06-12"));
        assert_eq!(created.day_count, 3);
        assert_eq!(created.camera_zoom, 1.0);
        assert!(service.trip_assets_dir(&created.id).exists());

        let days = service
            .get_trip_schedule_days(&created.id)
            .expect("get_trip_schedule_days should succeed");
        assert_eq!(days.len(), 3);
        for (idx, day) in days.iter().enumerate() {
            assert_eq!(day.sort_order, idx as i64);
            assert_eq!(day.sections.len(), 1);
            assert_eq!(day.sections[0].name, "All-Day");
            assert!(day.sections[0].is_default_all_day);
            assert_eq!(day.sections[0].sort_order, 0);
        }

        // Re-open VaultService from disk to verify offline persistence
        drop(service);
        let reopened = VaultService::open(vault_root).unwrap();
        let trips = reopened.list_trips().unwrap();
        assert_eq!(trips.len(), 1);
        assert_eq!(trips[0].id, created.id);
        assert_eq!(trips[0].day_count, 3);
    }

    #[test]
    fn create_trip_supports_custom_day_count_and_rejects_invalid_input() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

        let created = service
            .create_trip(CreateTripInput {
                title: "  Weekend in Kyoto  ".into(),
                start_date: None,
                day_count: Some(5),
            })
            .unwrap();
        assert_eq!(created.title, "Weekend in Kyoto");
        assert_eq!(created.start_date, None);
        assert_eq!(created.day_count, 5);

        let empty_title = service.create_trip(CreateTripInput {
            title: "   ".into(),
            start_date: None,
            day_count: None,
        });
        assert!(matches!(empty_title, Err(VaultError::Validation(_))));

        let zero_days = service.create_trip(CreateTripInput {
            title: "Zero Days".into(),
            start_date: None,
            day_count: Some(0),
        });
        assert!(matches!(zero_days, Err(VaultError::Validation(_))));
    }

    #[test]
    fn update_trip_edits_metadata_and_adds_days_with_all_day_sections() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

        let created = service
            .create_trip(CreateTripInput {
                title: "Draft Trip".into(),
                start_date: None,
                day_count: Some(2),
            })
            .unwrap();

        let updated = service
            .update_trip(UpdateTripInput {
                id: created.id.clone(),
                title: "Confirmed Bohol Trip".into(),
                start_date: Some("2026-07-01".into()),
                day_count: Some(4),
            })
            .expect("update_trip should succeed");

        assert_eq!(updated.title, "Confirmed Bohol Trip");
        assert_eq!(updated.start_date.as_deref(), Some("2026-07-01"));
        assert_eq!(updated.day_count, 4);

        let days = service.get_trip_schedule_days(&created.id).unwrap();
        assert_eq!(days.len(), 4);
        assert_eq!(days[2].sort_order, 2);
        assert_eq!(days[3].sort_order, 3);
        assert_eq!(days[3].sections[0].name, "All-Day");
        assert!(days[3].sections[0].is_default_all_day);

        // Decreasing day_count to 2 removes trailing days
        let trimmed = service
            .update_trip(UpdateTripInput {
                id: created.id.clone(),
                title: "Confirmed Bohol Trip".into(),
                start_date: None,
                day_count: Some(2),
            })
            .unwrap();
        assert_eq!(trimmed.day_count, 2);
        assert_eq!(trimmed.start_date, None);
        assert_eq!(service.get_trip_schedule_days(&created.id).unwrap().len(), 2);

        // Unknown trip returns NotFound
        let missing = service.update_trip(UpdateTripInput {
            id: "nonexistent".into(),
            title: "X".into(),
            start_date: None,
            day_count: None,
        });
        assert!(matches!(missing, Err(VaultError::NotFound(_))));
    }

    #[test]
    fn delete_trip_removes_sqlite_records_and_assets_directory() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

        let created = service
            .create_trip(CreateTripInput {
                title: "Delete Me".into(),
                start_date: None,
                day_count: Some(2),
            })
            .unwrap();

        let assets_dir = service.trip_assets_dir(&created.id);
        fs::write(assets_dir.join("photo.jpg"), b"fake-image-bytes").unwrap();
        assert!(assets_dir.join("photo.jpg").exists());

        service
            .delete_trip(&created.id)
            .expect("delete_trip should succeed");

        assert!(service.list_trips().unwrap().is_empty());
        assert!(!assets_dir.exists(), "trip asset directory should be removed");
        assert!(matches!(
            service.get_trip_schedule_days(&created.id),
            Err(VaultError::NotFound(_))
        ));

        let missing = service.delete_trip(&created.id);
        assert!(matches!(missing, Err(VaultError::NotFound(_))));
    }
}
