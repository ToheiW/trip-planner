use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

const MIGRATION_0001: &str = include_str!("../migrations/0001_initial.sql");
const MIGRATION_0002: &str = include_str!("../migrations/0002_schedule_entries.sql");
const MIGRATION_0003: &str = include_str!("../migrations/0002_cards_and_camera.sql");
const MIGRATION_0004: &str = include_str!("../migrations/0004_groups.sql");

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
    pub camera_initialized: bool,
    pub day_count: usize,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleEntry {
    pub id: String,
    pub section_id: String,
    pub card_id: Option<String>,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub sort_order: i64,
    #[serde(default)]
    pub linked_card: Option<Card>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub day_id: String,
    pub name: String,
    pub is_default_all_day: bool,
    pub sort_order: i64,
    pub entries: Vec<ScheduleEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleDay {
    pub id: String,
    pub trip_id: String,
    pub sort_order: i64,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TripSnapshot {
    pub cards: Vec<Card>,
    pub groups: Vec<Group>,
    pub schedule_days: Vec<ScheduleDay>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTripInput {
    pub title: String,
    pub start_date: Option<String>,
    pub day_count: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrimDaysMode {
    MoveToLastDayAllDay,
    DeleteEntries,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTripInput {
    pub id: String,
    pub title: String,
    pub start_date: Option<String>,
    pub day_count: Option<usize>,
    #[serde(default)]
    pub trim_mode: Option<TrimDaysMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStandaloneEntryInput {
    pub section_id: String,
    pub title: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateLinkedEntryInput {
    pub section_id: String,
    pub card_id: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateScheduleEntryInput {
    pub id: String,
    pub title: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveScheduleEntryInput {
    pub entry_id: String,
    pub target_section_id: String,
    pub target_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTripCameraInput {
    pub trip_id: String,
    pub camera_x: f64,
    pub camera_y: f64,
    pub camera_zoom: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub trip_id: String,
    pub group_id: Option<String>,
    pub sort_order: i64,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub source_url: Option<String>,
    pub image_path: Option<String>,
    pub image_fit: String,
    pub pos_x: f64,
    pub pos_y: f64,
    pub width: f64,
    pub image_height: f64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCardInput {
    pub trip_id: String,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub source_url: Option<String>,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardInput {
    pub id: String,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardPositionInput {
    pub id: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeleteCardMode {
    DeleteEntries,
    DetachEntries,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCardFromImageBytesInput {
    pub trip_id: String,
    pub bytes: Vec<u8>,
    pub extension: String,
    pub pos_x: f64,
    pub pos_y: f64,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCardFromImageFileInput {
    pub trip_id: String,
    pub file_path: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachImageBytesInput {
    pub card_id: String,
    pub bytes: Vec<u8>,
    pub extension: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachImageFileInput {
    pub card_id: String,
    pub file_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardImageFitInput {
    pub id: String,
    pub image_fit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCardSizeInput {
    pub id: String,
    pub width: f64,
    pub image_height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub trip_id: String,
    pub parent_group_id: Option<String>,
    pub title: String,
    pub color: String,
    pub sort_order: i64,
    pub pos_x: f64,
    pub pos_y: f64,
    pub wrap_width: Option<f64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupInput {
    pub trip_id: String,
    pub parent_group_id: Option<String>,
    pub title: String,
    pub color: Option<String>,
    pub pos_x: f64,
    pub pos_y: f64,
    pub wrap_width: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGroupInput {
    pub id: String,
    pub title: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGroupPositionInput {
    pub id: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGroupWrapWidthInput {
    pub id: String,
    pub wrap_width: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveGroupInput {
    pub group_id: String,
    pub target_parent_group_id: Option<String>,
    pub target_index: Option<usize>,
    pub pos_x: Option<f64>,
    pub pos_y: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveCardInput {
    pub card_id: String,
    pub target_group_id: Option<String>,
    pub target_index: Option<usize>,
    pub pos_x: Option<f64>,
    pub pos_y: Option<f64>,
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
                    t.camera_initialized, COUNT(d.id) AS day_count, t.created_at, t.updated_at
             FROM trips t
             LEFT JOIN schedule_days d ON d.trip_id = t.id
             GROUP BY t.id
             ORDER BY t.created_at DESC, t.title ASC",
        )?;

        let rows = stmt.query_map([], |row| {
            let camera_initialized: i64 = row.get(6)?;
            let day_count: i64 = row.get(7)?;
            Ok(Trip {
                id: row.get(0)?,
                title: row.get(1)?,
                start_date: row.get(2)?,
                camera_x: row.get(3)?,
                camera_y: row.get(4)?,
                camera_zoom: row.get(5)?,
                camera_initialized: camera_initialized != 0,
                day_count: day_count.max(0) as usize,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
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
            camera_initialized: false,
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

        ensure_trip_exists(&conn, trip_id)?;
        load_schedule_days(&conn, trip_id)
    }

    pub fn get_trip_snapshot(&self, trip_id: &str) -> Result<TripSnapshot, VaultError> {
        self.get_trip_snapshot_with(trip_id, || {})
    }

    fn get_trip_snapshot_with<F>(
        &self,
        trip_id: &str,
        after_canvas_read: F,
    ) -> Result<TripSnapshot, VaultError>
    where
        F: FnOnce(),
    {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;
        let tx = conn.transaction()?;
        ensure_trip_exists(&tx, trip_id)?;
        let cards = load_cards(&tx, trip_id)?;
        let groups = load_groups(&tx, trip_id)?;
        after_canvas_read();
        let schedule_days = load_schedule_days(&tx, trip_id)?;
        tx.commit()?;
        Ok(TripSnapshot {
            cards,
            groups,
            schedule_days,
        })
    }

    #[cfg(test)]
    fn get_trip_snapshot_after_canvas_read<F>(
        &self,
        trip_id: &str,
        after_canvas_read: F,
    ) -> Result<TripSnapshot, VaultError>
    where
        F: FnOnce(),
    {
        self.get_trip_snapshot_with(trip_id, after_canvas_read)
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

                let mut stmt = tx.prepare(
                    "SELECT id FROM schedule_days
                     WHERE trip_id = ?1
                     ORDER BY sort_order ASC",
                )?;
                let all_day_ids: Vec<String> = stmt
                    .query_map(params![input.id], |row| row.get(0))?
                    .collect::<Result<Vec<_>, _>>()?;
                drop(stmt);

                let (remaining_day_ids, trimmed_day_ids) = all_day_ids.split_at(target_days);
                let last_remaining_day_id = remaining_day_ids.last().ok_or_else(|| {
                    VaultError::Validation("Trip must have at least 1 day".into())
                })?;

                let mut entry_ids_to_rescue: Vec<String> = Vec::new();
                for trimmed_day_id in trimmed_day_ids {
                    let mut entry_stmt = tx.prepare(
                        "SELECT e.id
                         FROM schedule_entries e
                         JOIN sections s ON s.id = e.section_id
                         WHERE s.day_id = ?1
                         ORDER BY s.sort_order ASC, e.sort_order ASC",
                    )?;
                    let ids: Vec<String> = entry_stmt
                        .query_map(params![trimmed_day_id], |row| row.get(0))?
                        .collect::<Result<Vec<_>, _>>()?;
                    drop(entry_stmt);
                    entry_ids_to_rescue.extend(ids);
                }

                if !entry_ids_to_rescue.is_empty() {
                    match input.trim_mode {
                        None => {
                            return Err(VaultError::Validation(
                                "Trimmed days contain Schedule Entries; choose move_to_last_day_all_day or delete_entries".into(),
                            ));
                        }
                        Some(TrimDaysMode::MoveToLastDayAllDay) => {
                            let target_all_day_id: String = tx.query_row(
                                "SELECT id FROM sections
                                 WHERE day_id = ?1 AND is_default_all_day = 1",
                                params![last_remaining_day_id],
                                |row| row.get(0),
                            )?;
                            let next_sort: i64 = tx.query_row(
                                "SELECT COALESCE(MAX(sort_order), -1) + 1
                                 FROM schedule_entries
                                 WHERE section_id = ?1",
                                params![target_all_day_id],
                                |row| row.get(0),
                            )?;
                            for (idx, entry_id) in entry_ids_to_rescue.iter().enumerate() {
                                tx.execute(
                                    "UPDATE schedule_entries
                                     SET section_id = ?1, sort_order = ?2
                                     WHERE id = ?3",
                                    params![target_all_day_id, next_sort + idx as i64, entry_id],
                                )?;
                            }
                        }
                        Some(TrimDaysMode::DeleteEntries) => {}
                    }
                }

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
                    t.camera_initialized, COUNT(d.id) AS day_count, t.created_at, t.updated_at
             FROM trips t
             LEFT JOIN schedule_days d ON d.trip_id = t.id
             WHERE t.id = ?1
             GROUP BY t.id",
            params![input.id],
            |row| {
                let camera_initialized: i64 = row.get(6)?;
                let day_count: i64 = row.get(7)?;
                Ok(Trip {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    start_date: row.get(2)?,
                    camera_x: row.get(3)?,
                    camera_y: row.get(4)?,
                    camera_zoom: row.get(5)?,
                    camera_initialized: camera_initialized != 0,
                    day_count: day_count.max(0) as usize,
                    created_at: row.get(8)?,
                    updated_at: row.get(9)?,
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

    pub fn reorder_days(&self, trip_id: &str, day_ids: &[String]) -> Result<(), VaultError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let tx = conn.transaction()?;

        let mut stmt = tx.prepare(
            "SELECT id FROM schedule_days WHERE trip_id = ?1 ORDER BY sort_order ASC",
        )?;
        let existing: Vec<String> = stmt
            .query_map(params![trip_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        if existing.is_empty() {
            return Err(VaultError::NotFound(format!("Trip {trip_id} not found")));
        }

        if existing.len() != day_ids.len() {
            return Err(VaultError::Validation(
                "Reorder list must include every Day of the Trip".into(),
            ));
        }

        let mut seen = std::collections::HashSet::new();
        for id in day_ids {
            if !existing.iter().any(|eid| eid == id) || !seen.insert(id) {
                return Err(VaultError::Validation(
                    "Invalid Day ID in reorder list".into(),
                ));
            }
        }

        for (idx, id) in day_ids.iter().enumerate() {
            tx.execute(
                "UPDATE schedule_days SET sort_order = ?1 WHERE id = ?2",
                params![idx as i64, id],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn create_section(&self, day_id: &str, name: &str) -> Result<Section, VaultError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(VaultError::Validation("Section name cannot be empty".into()));
        }

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let day_exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM schedule_days WHERE id = ?1)",
            params![day_id],
            |row| row.get(0),
        )?;
        if !day_exists {
            return Err(VaultError::NotFound(format!("Schedule day {day_id} not found")));
        }

        let duplicate: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sections WHERE day_id = ?1 AND LOWER(name) = LOWER(?2))",
            params![day_id, trimmed],
            |row| row.get(0),
        )?;
        if duplicate {
            return Err(VaultError::Validation(format!(
                "Section \"{trimmed}\" already exists on this day"
            )));
        }

        let next_order: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM sections WHERE day_id = ?1",
            params![day_id],
            |row| row.get(0),
        )?;

        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO sections (id, day_id, name, is_default_all_day, sort_order)
             VALUES (?1, ?2, ?3, 0, ?4)",
            params![id, day_id, trimmed, next_order],
        )?;

        Ok(Section {
            id,
            day_id: day_id.to_string(),
            name: trimmed,
            is_default_all_day: false,
            sort_order: next_order,
            entries: Vec::new(),
        })
    }

    pub fn rename_section(&self, section_id: &str, name: &str) -> Result<Section, VaultError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(VaultError::Validation("Section name cannot be empty".into()));
        }

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let existing: Option<(String, bool, i64)> = conn
            .query_row(
                "SELECT day_id, is_default_all_day, sort_order FROM sections WHERE id = ?1",
                params![section_id],
                |row| {
                    let is_default: i64 = row.get(1)?;
                    Ok((row.get(0)?, is_default != 0, row.get(2)?))
                },
            )
            .ok();

        let (day_id, is_default_all_day, sort_order) = existing
            .ok_or_else(|| VaultError::NotFound(format!("Section {section_id} not found")))?;

        if is_default_all_day {
            return Err(VaultError::Validation(
                "The default All-Day Section cannot be renamed".into(),
            ));
        }

        let duplicate: bool = conn.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM sections
                WHERE day_id = ?1 AND id != ?2 AND LOWER(name) = LOWER(?3)
            )",
            params![day_id, section_id, trimmed],
            |row| row.get(0),
        )?;
        if duplicate {
            return Err(VaultError::Validation(format!(
                "Section \"{trimmed}\" already exists on this day"
            )));
        }

        conn.execute(
            "UPDATE sections SET name = ?1 WHERE id = ?2",
            params![trimmed, section_id],
        )?;

        let entries = load_section_entries(&conn, section_id)?;

        Ok(Section {
            id: section_id.to_string(),
            day_id,
            name: trimmed,
            is_default_all_day: false,
            sort_order,
            entries,
        })
    }

    pub fn reorder_sections(&self, day_id: &str, section_ids: &[String]) -> Result<(), VaultError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let tx = conn.transaction()?;

        let mut stmt = tx.prepare(
            "SELECT id, is_default_all_day FROM sections WHERE day_id = ?1 ORDER BY sort_order ASC",
        )?;
        let rows = stmt.query_map(params![day_id], |row| {
            let is_default: i64 = row.get(1)?;
            Ok((row.get::<_, String>(0)?, is_default != 0))
        })?;
        let mut existing: Vec<(String, bool)> = Vec::new();
        for row in rows {
            existing.push(row?);
        }
        drop(stmt);

        if existing.is_empty() {
            return Err(VaultError::NotFound(format!("Schedule day {day_id} not found")));
        }

        if existing.len() != section_ids.len() {
            return Err(VaultError::Validation(
                "Reorder list must include every Section on the day".into(),
            ));
        }

        let all_day_id = existing
            .iter()
            .find(|(_, is_default)| *is_default)
            .map(|(id, _)| id.as_str());

        if section_ids.first().map(String::as_str) != all_day_id {
            return Err(VaultError::Validation(
                "All-Day Section must remain first".into(),
            ));
        }

        let mut seen = std::collections::HashSet::new();
        for id in section_ids {
            if !existing.iter().any(|(eid, _)| eid == id) || !seen.insert(id) {
                return Err(VaultError::Validation(
                    "Invalid Section ID in reorder list".into(),
                ));
            }
        }

        for (idx, id) in section_ids.iter().enumerate() {
            tx.execute(
                "UPDATE sections SET sort_order = ?1 WHERE id = ?2",
                params![idx as i64, id],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn delete_section(&self, section_id: &str) -> Result<(), VaultError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let tx = conn.transaction()?;

        let existing: Option<(String, bool)> = tx
            .query_row(
                "SELECT day_id, is_default_all_day FROM sections WHERE id = ?1",
                params![section_id],
                |row| {
                    let is_default: i64 = row.get(1)?;
                    Ok((row.get(0)?, is_default != 0))
                },
            )
            .ok();

        let (day_id, is_default_all_day) = existing
            .ok_or_else(|| VaultError::NotFound(format!("Section {section_id} not found")))?;

        if is_default_all_day {
            return Err(VaultError::Validation(
                "The default All-Day Section cannot be deleted".into(),
            ));
        }

        let all_day_id: String = tx.query_row(
            "SELECT id FROM sections WHERE day_id = ?1 AND is_default_all_day = 1",
            params![day_id],
            |row| row.get(0),
        )?;

        let mut next_order: i64 = tx.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM schedule_entries WHERE section_id = ?1",
            params![all_day_id],
            |row| row.get(0),
        )?;

        let mut stmt = tx.prepare(
            "SELECT id FROM schedule_entries WHERE section_id = ?1 ORDER BY sort_order ASC",
        )?;
        let entry_ids: Vec<String> = stmt
            .query_map(params![section_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        for entry_id in entry_ids {
            tx.execute(
                "UPDATE schedule_entries SET section_id = ?1, sort_order = ?2 WHERE id = ?3",
                params![all_day_id, next_order, entry_id],
            )?;
            next_order += 1;
        }

        tx.execute("DELETE FROM sections WHERE id = ?1", params![section_id])?;

        // Re-index remaining sections on the day
        let mut sec_stmt = tx.prepare(
            "SELECT id FROM sections WHERE day_id = ?1 ORDER BY sort_order ASC",
        )?;
        let remaining_ids: Vec<String> = sec_stmt
            .query_map(params![day_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(sec_stmt);

        for (idx, id) in remaining_ids.iter().enumerate() {
            tx.execute(
                "UPDATE sections SET sort_order = ?1 WHERE id = ?2",
                params![idx as i64, id],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn create_standalone_entry(
        &self,
        input: CreateStandaloneEntryInput,
    ) -> Result<ScheduleEntry, VaultError> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(VaultError::Validation(
                "Schedule Entry title cannot be empty".into(),
            ));
        }
        let notes = normalize_optional_text(input.notes);

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let section_exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sections WHERE id = ?1)",
            params![input.section_id],
            |row| row.get(0),
        )?;
        if !section_exists {
            return Err(VaultError::NotFound(format!(
                "Section {} not found",
                input.section_id
            )));
        }

        let next_order: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM schedule_entries WHERE section_id = ?1",
            params![input.section_id],
            |row| row.get(0),
        )?;

        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO schedule_entries (id, section_id, card_id, title, notes, sort_order)
             VALUES (?1, ?2, NULL, ?3, ?4, ?5)",
            params![id, input.section_id, title, notes, next_order],
        )?;

        Ok(ScheduleEntry {
            id,
            section_id: input.section_id,
            card_id: None,
            title: Some(title),
            notes,
            sort_order: next_order,
            linked_card: None,
        })
    }

    pub fn create_linked_entry(
        &self,
        input: CreateLinkedEntryInput,
    ) -> Result<ScheduleEntry, VaultError> {
        let notes = normalize_optional_text(input.notes);
        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let section_trip_id: Option<String> = conn
            .query_row(
                "SELECT d.trip_id
                 FROM sections s
                 JOIN schedule_days d ON s.day_id = d.id
                 WHERE s.id = ?1",
                params![input.section_id],
                |row| row.get(0),
            )
            .ok();
        let section_trip_id = section_trip_id.ok_or_else(|| {
            VaultError::NotFound(format!("Section {} not found", input.section_id))
        })?;

        let card = fetch_card_row(&conn, &input.card_id)?;

        if card.trip_id != section_trip_id {
            return Err(VaultError::Validation(
                "Cannot link a Card to a Section in a different Trip".into(),
            ));
        }

        let next_order: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM schedule_entries WHERE section_id = ?1",
            params![input.section_id],
            |row| row.get(0),
        )?;

        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO schedule_entries (id, section_id, card_id, title, notes, sort_order)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5)",
            params![id, input.section_id, input.card_id, notes, next_order],
        )?;

        Ok(ScheduleEntry {
            id,
            section_id: input.section_id,
            card_id: Some(input.card_id),
            title: None,
            notes,
            sort_order: next_order,
            linked_card: Some(card),
        })
    }

    pub fn update_schedule_entry(
        &self,
        input: UpdateScheduleEntryInput,
    ) -> Result<ScheduleEntry, VaultError> {
        let notes = normalize_optional_text(input.notes);

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let existing_card_id: Option<String> = conn
            .query_row(
                "SELECT card_id FROM schedule_entries WHERE id = ?1",
                params![input.id],
                |row| row.get(0),
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => {
                    VaultError::NotFound(format!("Schedule Entry {} not found", input.id))
                }
                other => VaultError::Db(other),
            })?;

        if existing_card_id.is_some() {
            conn.execute(
                "UPDATE schedule_entries SET notes = ?1 WHERE id = ?2",
                params![notes, input.id],
            )?;
        } else {
            let title = input.title.unwrap_or_default().trim().to_string();
            if title.is_empty() {
                return Err(VaultError::Validation(
                    "Schedule Entry title cannot be empty".into(),
                ));
            }
            conn.execute(
                "UPDATE schedule_entries SET title = ?1, notes = ?2 WHERE id = ?3",
                params![title, notes, input.id],
            )?;
        }

        fetch_schedule_entry_by_id(&conn, &input.id)
    }

    pub fn delete_schedule_entry(&self, entry_id: &str) -> Result<(), VaultError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let tx = conn.transaction()?;
        let section_id: Option<String> = tx
            .query_row(
                "SELECT section_id FROM schedule_entries WHERE id = ?1",
                params![entry_id],
                |row| row.get(0),
            )
            .ok();

        let section_id = section_id
            .ok_or_else(|| VaultError::NotFound(format!("Schedule Entry {entry_id} not found")))?;

        tx.execute(
            "DELETE FROM schedule_entries WHERE id = ?1",
            params![entry_id],
        )?;
        reindex_section_entries(&tx, &section_id)?;
        tx.commit()?;
        Ok(())
    }

    pub fn move_schedule_entry(&self, input: MoveScheduleEntryInput) -> Result<(), VaultError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let tx = conn.transaction()?;

        let source_section_id: Option<String> = tx
            .query_row(
                "SELECT section_id FROM schedule_entries WHERE id = ?1",
                params![input.entry_id],
                |row| row.get(0),
            )
            .ok();
        let source_section_id = source_section_id.ok_or_else(|| {
            VaultError::NotFound(format!("Schedule Entry {} not found", input.entry_id))
        })?;

        let target_exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sections WHERE id = ?1)",
            params![input.target_section_id],
            |row| row.get(0),
        )?;
        if !target_exists {
            return Err(VaultError::NotFound(format!(
                "Section {} not found",
                input.target_section_id
            )));
        }

        if source_section_id == input.target_section_id {
            let mut stmt = tx.prepare(
                "SELECT id FROM schedule_entries WHERE section_id = ?1 ORDER BY sort_order ASC",
            )?;
            let mut ids: Vec<String> = stmt
                .query_map(params![source_section_id], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            ids.retain(|id| id != &input.entry_id);
            let insert_at = input.target_index.min(ids.len());
            ids.insert(insert_at, input.entry_id);

            for (idx, id) in ids.iter().enumerate() {
                tx.execute(
                    "UPDATE schedule_entries SET sort_order = ?1 WHERE id = ?2",
                    params![idx as i64, id],
                )?;
            }
        } else {
            tx.execute(
                "UPDATE schedule_entries SET section_id = ?1 WHERE id = ?2",
                params![input.target_section_id, input.entry_id],
            )?;
            reindex_section_entries(&tx, &source_section_id)?;

            let mut stmt = tx.prepare(
                "SELECT id FROM schedule_entries
                 WHERE section_id = ?1 AND id != ?2
                 ORDER BY sort_order ASC",
            )?;
            let mut target_ids: Vec<String> = stmt
                .query_map(
                    params![input.target_section_id, input.entry_id],
                    |row| row.get(0),
                )?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            let insert_at = input.target_index.min(target_ids.len());
            target_ids.insert(insert_at, input.entry_id);

            for (idx, id) in target_ids.iter().enumerate() {
                tx.execute(
                    "UPDATE schedule_entries SET sort_order = ?1 WHERE id = ?2",
                    params![idx as i64, id],
                )?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    pub fn list_cards(&self, trip_id: &str) -> Result<Vec<Card>, VaultError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        ensure_trip_exists(&conn, trip_id)?;
        load_cards(&conn, trip_id)
    }

    pub fn create_card(&self, input: CreateCardInput) -> Result<Card, VaultError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM trips WHERE id = ?1)",
            params![input.trip_id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(VaultError::NotFound(format!(
                "Trip {} not found",
                input.trip_id
            )));
        }

        let card_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let title = normalize_optional_text(input.title);
        let notes = normalize_optional_text(input.notes);
        let source_url = normalize_optional_text(input.source_url);

        conn.execute(
            "INSERT INTO cards (
                id, trip_id, group_id, sort_order, title, notes, source_url,
                image_path, image_fit, pos_x, pos_y, width, image_height,
                created_at, updated_at
             ) VALUES (?1, ?2, NULL, 0, ?3, ?4, ?5, NULL, 'fill', ?6, ?7, 240.0, 160.0, ?8, ?8)",
            params![
                card_id,
                input.trip_id,
                title,
                notes,
                source_url,
                input.pos_x,
                input.pos_y,
                now
            ],
        )?;

        fetch_card_row(&conn, &card_id)
    }

    pub fn update_card(&self, input: UpdateCardInput) -> Result<Card, VaultError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let now = Utc::now().to_rfc3339();
        let title = normalize_optional_text(input.title);
        let notes = normalize_optional_text(input.notes);
        let source_url = normalize_optional_text(input.source_url);

        let updated = conn.execute(
            "UPDATE cards
             SET title = ?1, notes = ?2, source_url = ?3, updated_at = ?4
             WHERE id = ?5",
            params![title, notes, source_url, now, input.id],
        )?;
        if updated == 0 {
            return Err(VaultError::NotFound(format!("Card {} not found", input.id)));
        }

        fetch_card_row(&conn, &input.id)
    }

    pub fn update_card_position(
        &self,
        input: UpdateCardPositionInput,
    ) -> Result<Card, VaultError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let now = Utc::now().to_rfc3339();
        let updated = conn.execute(
            "UPDATE cards SET pos_x = ?1, pos_y = ?2, updated_at = ?3 WHERE id = ?4",
            params![input.pos_x, input.pos_y, now, input.id],
        )?;
        if updated == 0 {
            return Err(VaultError::NotFound(format!("Card {} not found", input.id)));
        }

        fetch_card_row(&conn, &input.id)
    }

    pub fn update_card_image_fit(
        &self,
        input: UpdateCardImageFitInput,
    ) -> Result<Card, VaultError> {
        let fit = input.image_fit.trim().to_ascii_lowercase();
        if fit != "fill" && fit != "fit" {
            return Err(VaultError::Validation(
                "image_fit must be 'fill' or 'fit'".into(),
            ));
        }

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let now = Utc::now().to_rfc3339();
        let updated = conn.execute(
            "UPDATE cards SET image_fit = ?1, updated_at = ?2 WHERE id = ?3",
            params![fit, now, input.id],
        )?;
        if updated == 0 {
            return Err(VaultError::NotFound(format!("Card {} not found", input.id)));
        }

        fetch_card_row(&conn, &input.id)
    }

    pub fn update_card_size(&self, input: UpdateCardSizeInput) -> Result<Card, VaultError> {
        if !input.width.is_finite() || !input.image_height.is_finite() {
            return Err(VaultError::Validation(
                "Card dimensions must be finite numbers".into(),
            ));
        }
        let width = input.width.clamp(180.0, 640.0);
        let image_height = input.image_height.clamp(100.0, 600.0);

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let now = Utc::now().to_rfc3339();
        let updated = conn.execute(
            "UPDATE cards SET width = ?1, image_height = ?2, updated_at = ?3 WHERE id = ?4",
            params![width, image_height, now, input.id],
        )?;
        if updated == 0 {
            return Err(VaultError::NotFound(format!("Card {} not found", input.id)));
        }

        fetch_card_row(&conn, &input.id)
    }

    pub fn delete_card(
        &self,
        card_id: &str,
        mode: Option<DeleteCardMode>,
    ) -> Result<(), VaultError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let tx = conn.transaction()?;

        let card = fetch_card_row(&tx, card_id)?;

        let linked_entries: Vec<(String, String, Option<String>)> = {
            let mut stmt = tx.prepare(
                "SELECT id, section_id, notes FROM schedule_entries WHERE card_id = ?1",
            )?;
            let rows = stmt.query_map(params![card_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        if !linked_entries.is_empty() {
            match mode {
                None => {
                    return Err(VaultError::Validation(
                        "Card has linked Schedule Entries; specify delete_entries or detach_entries".into(),
                    ));
                }
                Some(DeleteCardMode::DeleteEntries) => {
                    tx.execute(
                        "DELETE FROM schedule_entries WHERE card_id = ?1",
                        params![card_id],
                    )?;
                    let mut affected_sections: Vec<String> = linked_entries
                        .into_iter()
                        .map(|(_, sec_id, _)| sec_id)
                        .collect();
                    affected_sections.sort();
                    affected_sections.dedup();
                    for sec_id in affected_sections {
                        reindex_section_entries(&tx, &sec_id)?;
                    }
                }
                Some(DeleteCardMode::DetachEntries) => {
                    let resolved_title = card
                        .title
                        .clone()
                        .or_else(|| card.source_url.clone())
                        .unwrap_or_else(|| "Untitled Card".to_string());
                    for (entry_id, _, entry_notes) in linked_entries {
                        let combined_notes = match (card.notes.as_deref(), entry_notes.as_deref()) {
                            (Some(c), Some(e)) => Some(format!("{c}\n\n{e}")),
                            (Some(c), None) => Some(c.to_string()),
                            (None, Some(e)) => Some(e.to_string()),
                            (None, None) => None,
                        };
                        tx.execute(
                            "UPDATE schedule_entries
                             SET card_id = NULL, title = ?1, notes = ?2
                             WHERE id = ?3",
                            params![resolved_title, combined_notes, entry_id],
                        )?;
                    }
                }
            }
        }

        tx.execute("DELETE FROM cards WHERE id = ?1", params![card_id])?;
        self.cleanup_orphan_asset(&tx, card.image_path.as_deref())?;
        tx.commit()?;
        Ok(())
    }

    pub fn attach_image_bytes_to_card(
        &self,
        input: AttachImageBytesInput,
    ) -> Result<Card, VaultError> {
        if input.bytes.is_empty() {
            return Err(VaultError::Validation("Image data cannot be empty".into()));
        }
        let ext = normalize_image_extension(&input.extension)?;

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let (trip_id, old_image_path): (String, Option<String>) = conn
            .query_row(
                "SELECT trip_id, image_path FROM cards WHERE id = ?1",
                params![input.card_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|err| match err {
                rusqlite::Error::QueryReturnedNoRows => {
                    VaultError::NotFound(format!("Card {} not found", input.card_id))
                }
                other => VaultError::Db(other),
            })?;

        let new_rel_path = self.write_trip_asset(&trip_id, &input.bytes, &ext)?;
        let now = Utc::now().to_rfc3339();

        if let Err(err) = conn.execute(
            "UPDATE cards SET image_path = ?1, updated_at = ?2 WHERE id = ?3",
            params![new_rel_path, now, input.card_id],
        ) {
            let _ = fs::remove_file(self.vault_root.join(&new_rel_path));
            return Err(err.into());
        }

        self.cleanup_orphan_asset(&conn, old_image_path.as_deref())?;

        fetch_card_row(&conn, &input.card_id)
    }

    pub fn attach_image_file_to_card(
        &self,
        input: AttachImageFileInput,
    ) -> Result<Card, VaultError> {
        let (bytes, ext) = read_validated_image_file(std::path::Path::new(&input.file_path))?;

        self.attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: input.card_id,
            bytes,
            extension: ext,
        })
    }

    fn cleanup_orphan_asset(
        &self,
        conn: &Connection,
        rel_path: Option<&str>,
    ) -> Result<(), VaultError> {
        let Some(path) = rel_path else {
            return Ok(());
        };
        let still_referenced: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM cards WHERE image_path = ?1)",
            params![path],
            |row| row.get(0),
        )?;
        if !still_referenced {
            let full_path = self.vault_root.join(path);
            if full_path.exists() {
                fs::remove_file(full_path)?;
            }
        }
        Ok(())
    }

    pub fn create_card_from_image_bytes(
        &self,
        input: CreateCardFromImageBytesInput,
    ) -> Result<Card, VaultError> {
        if input.bytes.is_empty() {
            return Err(VaultError::Validation("Image data cannot be empty".into()));
        }
        let ext = normalize_image_extension(&input.extension)?;

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM trips WHERE id = ?1)",
            params![input.trip_id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(VaultError::NotFound(format!(
                "Trip {} not found",
                input.trip_id
            )));
        }

        let rel_path = self.write_trip_asset(&input.trip_id, &input.bytes, &ext)?;
        let card_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let title = normalize_optional_text(input.title);

        if let Err(err) = conn.execute(
            "INSERT INTO cards (
                id, trip_id, group_id, sort_order, title, notes, source_url,
                image_path, image_fit, pos_x, pos_y, width, image_height,
                created_at, updated_at
             ) VALUES (?1, ?2, NULL, 0, ?3, NULL, NULL, ?4, 'fill', ?5, ?6, 240.0, 160.0, ?7, ?7)",
            params![
                card_id,
                input.trip_id,
                title,
                rel_path,
                input.pos_x,
                input.pos_y,
                now
            ],
        ) {
            let _ = fs::remove_file(self.vault_root.join(&rel_path));
            return Err(err.into());
        }

        fetch_card_row(&conn, &card_id)
    }

    pub fn create_card_from_image_file(
        &self,
        input: CreateCardFromImageFileInput,
    ) -> Result<Card, VaultError> {
        let (bytes, ext) = read_validated_image_file(std::path::Path::new(&input.file_path))?;

        self.create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: input.trip_id,
            bytes,
            extension: ext,
            pos_x: input.pos_x,
            pos_y: input.pos_y,
            title: None,
        })
    }

    fn write_trip_asset(
        &self,
        trip_id: &str,
        bytes: &[u8],
        ext: &str,
    ) -> Result<String, VaultError> {
        let assets_dir = self.trip_assets_dir(trip_id);
        fs::create_dir_all(&assets_dir)?;
        let filename = format!("{}.{ext}", Uuid::new_v4());
        let full_path = assets_dir.join(&filename);
        fs::write(&full_path, bytes)?;
        Ok(format!("assets/{trip_id}/{filename}"))
    }

    pub fn update_trip_camera(&self, input: UpdateTripCameraInput) -> Result<Trip, VaultError> {
        if !input.camera_zoom.is_finite() || input.camera_zoom <= 0.0 {
            return Err(VaultError::Validation(
                "Camera zoom must be a positive finite number".into(),
            ));
        }
        if !input.camera_x.is_finite() || !input.camera_y.is_finite() {
            return Err(VaultError::Validation(
                "Camera coordinates must be finite numbers".into(),
            ));
        }

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let now = Utc::now().to_rfc3339();
        let updated = conn.execute(
            "UPDATE trips
             SET camera_x = ?1, camera_y = ?2, camera_zoom = ?3, camera_initialized = 1, updated_at = ?4
             WHERE id = ?5",
            params![input.camera_x, input.camera_y, input.camera_zoom, now, input.trip_id],
        )?;
        if updated == 0 {
            return Err(VaultError::NotFound(format!(
                "Trip {} not found",
                input.trip_id
            )));
        }

        let trip = conn.query_row(
            "SELECT t.id, t.title, t.start_date, t.camera_x, t.camera_y, t.camera_zoom,
                    t.camera_initialized, COUNT(d.id) AS day_count, t.created_at, t.updated_at
             FROM trips t
             LEFT JOIN schedule_days d ON d.trip_id = t.id
             WHERE t.id = ?1
             GROUP BY t.id",
            params![input.trip_id],
            |row| {
                let camera_initialized: i64 = row.get(6)?;
                let day_count: i64 = row.get(7)?;
                Ok(Trip {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    start_date: row.get(2)?,
                    camera_x: row.get(3)?,
                    camera_y: row.get(4)?,
                    camera_zoom: row.get(5)?,
                    camera_initialized: camera_initialized != 0,
                    day_count: day_count.max(0) as usize,
                    created_at: row.get(8)?,
                    updated_at: row.get(9)?,
                })
            },
        )?;
        Ok(trip)
    }

    pub fn list_groups(&self, trip_id: &str) -> Result<Vec<Group>, VaultError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        ensure_trip_exists(&conn, trip_id)?;
        load_groups(&conn, trip_id)
    }

    pub fn create_group(&self, input: CreateGroupInput) -> Result<Group, VaultError> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(VaultError::Validation(
                "Group title cannot be empty".into(),
            ));
        }
        if !input.pos_x.is_finite() || !input.pos_y.is_finite() {
            return Err(VaultError::Validation(
                "Group position must be finite numbers".into(),
            ));
        }
        if let Some(w) = input.wrap_width {
            if !w.is_finite() || w < 120.0 {
                return Err(VaultError::Validation(
                    "Group wrap width must be at least 120px".into(),
                ));
            }
        }
        let color = normalize_group_color(input.color.as_deref());

        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let tx = conn.transaction()?;

        let trip_exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM trips WHERE id = ?1)",
            params![input.trip_id],
            |row| row.get(0),
        )?;
        if !trip_exists {
            return Err(VaultError::NotFound(format!(
                "Trip {} not found",
                input.trip_id
            )));
        }

        let sort_order = if let Some(ref parent_id) = input.parent_group_id {
            let parent_trip_id: Option<String> = tx
                .query_row(
                    "SELECT trip_id FROM groups WHERE id = ?1",
                    params![parent_id],
                    |row| row.get(0),
                )
                .ok();
            match parent_trip_id {
                None => {
                    return Err(VaultError::NotFound(format!(
                        "Parent group {parent_id} not found"
                    )));
                }
                Some(pt) if pt != input.trip_id => {
                    return Err(VaultError::Validation(
                        "Parent group belongs to a different trip".into(),
                    ));
                }
                _ => {}
            }
            next_group_child_sort_order(&tx, parent_id)?
        } else {
            0
        };

        let group_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO groups (
                id, trip_id, parent_group_id, title, color, sort_order,
                pos_x, pos_y, wrap_width, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
            params![
                group_id,
                input.trip_id,
                input.parent_group_id,
                title,
                color,
                sort_order,
                input.pos_x,
                input.pos_y,
                input.wrap_width,
                now
            ],
        )?;

        let group = tx.query_row(
            "SELECT id, trip_id, parent_group_id, title, color, sort_order,
                    pos_x, pos_y, wrap_width, created_at, updated_at
             FROM groups WHERE id = ?1",
            params![group_id],
            row_to_group,
        )?;
        tx.commit()?;
        Ok(group)
    }

    pub fn update_group(&self, input: UpdateGroupInput) -> Result<Group, VaultError> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(VaultError::Validation(
                "Group title cannot be empty".into(),
            ));
        }
        let color = normalize_group_color(Some(&input.color));

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let now = Utc::now().to_rfc3339();
        let updated = conn.execute(
            "UPDATE groups SET title = ?1, color = ?2, updated_at = ?3 WHERE id = ?4",
            params![title, color, now, input.id],
        )?;
        if updated == 0 {
            return Err(VaultError::NotFound(format!("Group {} not found", input.id)));
        }

        let group = conn.query_row(
            "SELECT id, trip_id, parent_group_id, title, color, sort_order,
                    pos_x, pos_y, wrap_width, created_at, updated_at
             FROM groups WHERE id = ?1",
            params![input.id],
            row_to_group,
        )?;
        Ok(group)
    }

    pub fn update_group_position(
        &self,
        input: UpdateGroupPositionInput,
    ) -> Result<Group, VaultError> {
        if !input.pos_x.is_finite() || !input.pos_y.is_finite() {
            return Err(VaultError::Validation(
                "Group position must be finite numbers".into(),
            ));
        }

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let now = Utc::now().to_rfc3339();
        let updated = conn.execute(
            "UPDATE groups SET pos_x = ?1, pos_y = ?2, updated_at = ?3 WHERE id = ?4",
            params![input.pos_x, input.pos_y, now, input.id],
        )?;
        if updated == 0 {
            return Err(VaultError::NotFound(format!("Group {} not found", input.id)));
        }

        let group = conn.query_row(
            "SELECT id, trip_id, parent_group_id, title, color, sort_order,
                    pos_x, pos_y, wrap_width, created_at, updated_at
             FROM groups WHERE id = ?1",
            params![input.id],
            row_to_group,
        )?;
        Ok(group)
    }

    pub fn update_group_wrap_width(
        &self,
        input: UpdateGroupWrapWidthInput,
    ) -> Result<Group, VaultError> {
        if let Some(w) = input.wrap_width {
            if !w.is_finite() || w < 120.0 {
                return Err(VaultError::Validation(
                    "Group wrap width must be at least 120px".into(),
                ));
            }
        }

        let conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;

        let now = Utc::now().to_rfc3339();
        let updated = conn.execute(
            "UPDATE groups SET wrap_width = ?1, updated_at = ?2 WHERE id = ?3",
            params![input.wrap_width, now, input.id],
        )?;
        if updated == 0 {
            return Err(VaultError::NotFound(format!("Group {} not found", input.id)));
        }

        let group = conn.query_row(
            "SELECT id, trip_id, parent_group_id, title, color, sort_order,
                    pos_x, pos_y, wrap_width, created_at, updated_at
             FROM groups WHERE id = ?1",
            params![input.id],
            row_to_group,
        )?;
        Ok(group)
    }

    pub fn move_group(&self, input: MoveGroupInput) -> Result<Group, VaultError> {
        if let Some(x) = input.pos_x {
            if !x.is_finite() {
                return Err(VaultError::Validation("Group posX must be finite".into()));
            }
        }
        if let Some(y) = input.pos_y {
            if !y.is_finite() {
                return Err(VaultError::Validation("Group posY must be finite".into()));
            }
        }

        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;
        let tx = conn.transaction()?;

        let existing = tx
            .query_row(
                "SELECT id, trip_id, parent_group_id, title, color, sort_order,
                        pos_x, pos_y, wrap_width, created_at, updated_at
                 FROM groups WHERE id = ?1",
                params![input.group_id],
                row_to_group,
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => {
                    VaultError::NotFound(format!("Group {} not found", input.group_id))
                }
                other => VaultError::Db(other),
            })?;

        let now = Utc::now().to_rfc3339();

        if let Some(ref target_parent_id) = input.target_parent_group_id {
            // Verify target parent exists and belongs to the same trip
            let target_trip_id: Option<String> = tx
                .query_row(
                    "SELECT trip_id FROM groups WHERE id = ?1",
                    params![target_parent_id],
                    |row| row.get(0),
                )
                .ok();
            match target_trip_id {
                None => {
                    return Err(VaultError::NotFound(format!(
                        "Target parent group {target_parent_id} not found"
                    )));
                }
                Some(tt) if tt != existing.trip_id => {
                    return Err(VaultError::Validation(
                        "Cannot move group to a different trip".into(),
                    ));
                }
                _ => {}
            }

            // Cycle detection: walk up from target_parent_id to root
            let mut cursor: Option<String> = Some(target_parent_id.clone());
            while let Some(cid) = cursor {
                if cid == existing.id {
                    return Err(VaultError::Validation(
                        "Cannot move a group into itself or its descendants".into(),
                    ));
                }
                cursor = tx
                    .query_row(
                        "SELECT parent_group_id FROM groups WHERE id = ?1",
                        params![cid],
                        |row| row.get(0),
                    )
                    .ok()
                    .flatten();
            }

            let old_parent = existing.parent_group_id.clone();

            // Update parent_group_id
            tx.execute(
                "UPDATE groups SET parent_group_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![target_parent_id, now, existing.id],
            )?;

            if let Some(ref old_pid) = old_parent {
                if old_pid != target_parent_id {
                    reindex_group_children(&tx, old_pid)?;
                }
            }

            let mut target_children = list_group_direct_children(&tx, target_parent_id)?;
            target_children.retain(|c| !matches!(c, GroupChild::Group(id) if id == &existing.id));
            let insert_idx = input
                .target_index
                .unwrap_or(target_children.len())
                .min(target_children.len());
            target_children.insert(insert_idx, GroupChild::Group(existing.id.clone()));
            write_group_child_order(&tx, &target_children)?;
        } else {
            let next_x = input.pos_x.unwrap_or(existing.pos_x);
            let next_y = input.pos_y.unwrap_or(existing.pos_y);
            tx.execute(
                "UPDATE groups
                 SET parent_group_id = NULL, sort_order = 0, pos_x = ?1, pos_y = ?2, updated_at = ?3
                 WHERE id = ?4",
                params![next_x, next_y, now, existing.id],
            )?;

            if let Some(ref old_pid) = existing.parent_group_id {
                reindex_group_children(&tx, old_pid)?;
            }
        }

        let updated = tx.query_row(
            "SELECT id, trip_id, parent_group_id, title, color, sort_order,
                    pos_x, pos_y, wrap_width, created_at, updated_at
             FROM groups WHERE id = ?1",
            params![existing.id],
            row_to_group,
        )?;
        tx.commit()?;
        Ok(updated)
    }

    pub fn move_card(&self, input: MoveCardInput) -> Result<Card, VaultError> {
        if let Some(x) = input.pos_x {
            if !x.is_finite() {
                return Err(VaultError::Validation("Card posX must be finite".into()));
            }
        }
        if let Some(y) = input.pos_y {
            if !y.is_finite() {
                return Err(VaultError::Validation("Card posY must be finite".into()));
            }
        }

        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;
        let tx = conn.transaction()?;

        let existing = fetch_card_row(&tx, &input.card_id)?;

        let now = Utc::now().to_rfc3339();

        if let Some(ref target_group_id) = input.target_group_id {
            let target_trip_id: Option<String> = tx
                .query_row(
                    "SELECT trip_id FROM groups WHERE id = ?1",
                    params![target_group_id],
                    |row| row.get(0),
                )
                .ok();
            match target_trip_id {
                None => {
                    return Err(VaultError::NotFound(format!(
                        "Target group {target_group_id} not found"
                    )));
                }
                Some(tt) if tt != existing.trip_id => {
                    return Err(VaultError::Validation(
                        "Cannot move card to a different trip".into(),
                    ));
                }
                _ => {}
            }

            let old_group = existing.group_id.clone();

            tx.execute(
                "UPDATE cards SET group_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![target_group_id, now, existing.id],
            )?;

            if let Some(ref old_gid) = old_group {
                if old_gid != target_group_id {
                    reindex_group_children(&tx, old_gid)?;
                }
            }

            let mut target_children = list_group_direct_children(&tx, target_group_id)?;
            target_children.retain(|c| !matches!(c, GroupChild::Card(id) if id == &existing.id));
            let insert_idx = input
                .target_index
                .unwrap_or(target_children.len())
                .min(target_children.len());
            target_children.insert(insert_idx, GroupChild::Card(existing.id.clone()));
            write_group_child_order(&tx, &target_children)?;
        } else {
            let next_x = input.pos_x.unwrap_or(existing.pos_x);
            let next_y = input.pos_y.unwrap_or(existing.pos_y);
            tx.execute(
                "UPDATE cards
                 SET group_id = NULL, sort_order = 0, pos_x = ?1, pos_y = ?2, updated_at = ?3
                 WHERE id = ?4",
                params![next_x, next_y, now, existing.id],
            )?;

            if let Some(ref old_gid) = existing.group_id {
                reindex_group_children(&tx, old_gid)?;
            }
        }

        let updated = fetch_card_row(&tx, &existing.id)?;
        tx.commit()?;
        Ok(updated)
    }

    pub fn delete_group(&self, group_id: &str) -> Result<(), VaultError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| VaultError::Internal("Database lock poisoned".into()))?;
        let tx = conn.transaction()?;

        let existing = tx
            .query_row(
                "SELECT id, trip_id, parent_group_id, title, color, sort_order,
                        pos_x, pos_y, wrap_width, created_at, updated_at
                 FROM groups WHERE id = ?1",
                params![group_id],
                row_to_group,
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => {
                    VaultError::NotFound(format!("Group {group_id} not found"))
                }
                other => VaultError::Db(other),
            })?;

        let direct_children = list_group_direct_children(&tx, &existing.id)?;
        let now = Utc::now().to_rfc3339();

        if let Some(ref parent_id) = existing.parent_group_id {
            // Promote direct children into parent_id at the deleted group's position
            let mut parent_children = list_group_direct_children(&tx, parent_id)?;
            let insert_pos = parent_children
                .iter()
                .position(|c| matches!(c, GroupChild::Group(id) if id == &existing.id))
                .unwrap_or(parent_children.len());
            parent_children.retain(|c| !matches!(c, GroupChild::Group(id) if id == &existing.id));

            for child in &direct_children {
                match child {
                    GroupChild::Group(id) => {
                        tx.execute(
                            "UPDATE groups SET parent_group_id = ?1, updated_at = ?2 WHERE id = ?3",
                            params![parent_id, now, id],
                        )?;
                    }
                    GroupChild::Card(id) => {
                        tx.execute(
                            "UPDATE cards SET group_id = ?1, updated_at = ?2 WHERE id = ?3",
                            params![parent_id, now, id],
                        )?;
                    }
                }
            }

            tx.execute("DELETE FROM groups WHERE id = ?1", params![existing.id])?;

            for (offset, child) in direct_children.into_iter().enumerate() {
                parent_children.insert(insert_pos + offset, child);
            }
            write_group_child_order(&tx, &parent_children)?;
        } else {
            // Top-level group: promote direct children to root Canvas with non-overlapping positions
            for (idx, child) in direct_children.iter().enumerate() {
                let col = (idx % 3) as f64;
                let row = (idx / 3) as f64;
                let next_x = existing.pos_x + col * 280.0;
                let next_y = existing.pos_y + row * 240.0;
                match child {
                    GroupChild::Group(id) => {
                        tx.execute(
                            "UPDATE groups
                             SET parent_group_id = NULL, sort_order = 0, pos_x = ?1, pos_y = ?2, updated_at = ?3
                             WHERE id = ?4",
                            params![next_x, next_y, now, id],
                        )?;
                    }
                    GroupChild::Card(id) => {
                        tx.execute(
                            "UPDATE cards
                             SET group_id = NULL, sort_order = 0, pos_x = ?1, pos_y = ?2, updated_at = ?3
                             WHERE id = ?4",
                            params![next_x, next_y, now, id],
                        )?;
                    }
                }
            }

            tx.execute("DELETE FROM groups WHERE id = ?1", params![existing.id])?;
        }

        tx.commit()?;
        Ok(())
    }
}

fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn normalize_image_extension(ext: &str) -> Result<String, VaultError> {
    let cleaned = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    match cleaned.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "heic" | "heif" | "bmp" | "tiff" | "tif"
        | "avif" | "svg" => Ok(cleaned),
        _ => Err(VaultError::Validation(format!(
            "Unsupported image format: {ext}"
        ))),
    }
}

fn reindex_section_entries(conn: &Connection, section_id: &str) -> Result<(), VaultError> {
    let mut stmt = conn.prepare(
        "SELECT id FROM schedule_entries WHERE section_id = ?1 ORDER BY sort_order ASC",
    )?;
    let ids: Vec<String> = stmt
        .query_map(params![section_id], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    for (idx, id) in ids.iter().enumerate() {
        conn.execute(
            "UPDATE schedule_entries SET sort_order = ?1 WHERE id = ?2",
            params![idx as i64, id],
        )?;
    }
    Ok(())
}

const SCHEDULE_ENTRY_SELECT: &str = "
    SELECT e.id, e.section_id, e.card_id, e.title, e.notes, e.sort_order,
           c.id, c.trip_id, c.group_id, c.sort_order, c.title, c.notes, c.source_url,
           c.image_path, c.image_fit, c.pos_x, c.pos_y, c.width, c.image_height,
           c.created_at, c.updated_at
    FROM schedule_entries e
    LEFT JOIN cards c ON e.card_id = c.id
";

fn ensure_trip_exists(conn: &Connection, trip_id: &str) -> Result<(), VaultError> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM trips WHERE id = ?1)",
        params![trip_id],
        |row| row.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(VaultError::NotFound(format!("Trip {trip_id} not found")))
    }
}

fn load_cards(conn: &Connection, trip_id: &str) -> Result<Vec<Card>, VaultError> {
    let mut stmt = conn.prepare(
        "SELECT id, trip_id, group_id, sort_order, title, notes, source_url,
                image_path, image_fit, pos_x, pos_y, width, image_height,
                created_at, updated_at
         FROM cards
         WHERE trip_id = ?1
         ORDER BY created_at ASC, id ASC",
    )?;
    let rows = stmt.query_map(params![trip_id], row_to_card)?;
    let mut cards = Vec::new();
    for row in rows {
        cards.push(row?);
    }
    Ok(cards)
}

fn load_groups(conn: &Connection, trip_id: &str) -> Result<Vec<Group>, VaultError> {
    let mut stmt = conn.prepare(
        "SELECT id, trip_id, parent_group_id, title, color, sort_order,
                pos_x, pos_y, wrap_width, created_at, updated_at
         FROM groups
         WHERE trip_id = ?1
         ORDER BY sort_order ASC, created_at ASC, id ASC",
    )?;
    let rows = stmt.query_map(params![trip_id], row_to_group)?;
    let mut groups = Vec::new();
    for row in rows {
        groups.push(row?);
    }
    Ok(groups)
}

fn load_schedule_days(conn: &Connection, trip_id: &str) -> Result<Vec<ScheduleDay>, VaultError> {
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
        let (id, trip_id, sort_order) = day_res?;
        let sec_rows = sec_stmt.query_map(params![id], |row| {
            let is_default: i64 = row.get(3)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                is_default != 0,
                row.get::<_, i64>(4)?,
            ))
        })?;
        let mut sections = Vec::new();
        for sec in sec_rows {
            let (sec_id, day_id, name, is_default_all_day, sec_sort_order) = sec?;
            let entries = load_section_entries(conn, &sec_id)?;
            sections.push(Section {
                id: sec_id,
                day_id,
                name,
                is_default_all_day,
                sort_order: sec_sort_order,
                entries,
            });
        }
        days.push(ScheduleDay {
            id,
            trip_id,
            sort_order,
            sections,
        });
    }
    Ok(days)
}

fn row_to_schedule_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScheduleEntry> {
    let linked_card_id: Option<String> = row.get(6)?;
    let linked_card = match linked_card_id {
        Some(id) => Some(Card {
            id,
            trip_id: row.get(7)?,
            group_id: row.get(8)?,
            sort_order: row.get(9)?,
            title: row.get(10)?,
            notes: row.get(11)?,
            source_url: row.get(12)?,
            image_path: row.get(13)?,
            image_fit: row.get(14)?,
            pos_x: row.get(15)?,
            pos_y: row.get(16)?,
            width: row.get(17)?,
            image_height: row.get(18)?,
            created_at: row.get(19)?,
            updated_at: row.get(20)?,
        }),
        None => None,
    };

    Ok(ScheduleEntry {
        id: row.get(0)?,
        section_id: row.get(1)?,
        card_id: row.get(2)?,
        title: row.get(3)?,
        notes: row.get(4)?,
        sort_order: row.get(5)?,
        linked_card,
    })
}

fn fetch_schedule_entry_by_id(
    conn: &Connection,
    entry_id: &str,
) -> Result<ScheduleEntry, VaultError> {
    let sql = format!("{SCHEDULE_ENTRY_SELECT} WHERE e.id = ?1");
    conn.query_row(&sql, params![entry_id], row_to_schedule_entry)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                VaultError::NotFound(format!("Schedule Entry {entry_id} not found"))
            }
            other => VaultError::Db(other),
        })
}

fn load_section_entries(conn: &Connection, section_id: &str) -> Result<Vec<ScheduleEntry>, VaultError> {
    let sql = format!("{SCHEDULE_ENTRY_SELECT} WHERE e.section_id = ?1 ORDER BY e.sort_order ASC");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![section_id], row_to_schedule_entry)?;
    let mut entries = Vec::new();
    for entry in rows {
        entries.push(entry?);
    }
    Ok(entries)
}


enum GroupChild {
    Group(String),
    Card(String),
}

fn list_group_direct_children(
    conn: &Connection,
    group_id: &str,
) -> Result<Vec<GroupChild>, VaultError> {
    let mut items: Vec<(i64, String, String, GroupChild)> = Vec::new();

    let mut g_stmt = conn.prepare(
        "SELECT id, sort_order, created_at FROM groups WHERE parent_group_id = ?1",
    )?;
    let g_rows = g_stmt.query_map(params![group_id], |row| {
        let id: String = row.get(0)?;
        let sort_order: i64 = row.get(1)?;
        let created_at: String = row.get(2)?;
        Ok((sort_order, created_at, id.clone(), GroupChild::Group(id)))
    })?;
    for row in g_rows {
        items.push(row?);
    }

    let mut c_stmt = conn.prepare(
        "SELECT id, sort_order, created_at FROM cards WHERE group_id = ?1",
    )?;
    let c_rows = c_stmt.query_map(params![group_id], |row| {
        let id: String = row.get(0)?;
        let sort_order: i64 = row.get(1)?;
        let created_at: String = row.get(2)?;
        Ok((sort_order, created_at, id.clone(), GroupChild::Card(id)))
    })?;
    for row in c_rows {
        items.push(row?);
    }

    items.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    Ok(items.into_iter().map(|(_, _, _, child)| child).collect())
}

fn write_group_child_order(conn: &Connection, children: &[GroupChild]) -> Result<(), VaultError> {
    for (idx, child) in children.iter().enumerate() {
        match child {
            GroupChild::Group(id) => {
                conn.execute(
                    "UPDATE groups SET sort_order = ?1 WHERE id = ?2",
                    params![idx as i64, id],
                )?;
            }
            GroupChild::Card(id) => {
                conn.execute(
                    "UPDATE cards SET sort_order = ?1 WHERE id = ?2",
                    params![idx as i64, id],
                )?;
            }
        }
    }
    Ok(())
}

fn reindex_group_children(conn: &Connection, group_id: &str) -> Result<(), VaultError> {
    let children = list_group_direct_children(conn, group_id)?;
    write_group_child_order(conn, &children)
}

fn normalize_group_color(color: Option<&str>) -> String {
    match color.map(|c| c.trim().to_lowercase()).as_deref() {
        Some(c) if !c.is_empty() => c.to_string(),
        _ => "sky".to_string(),
    }
}

fn next_group_child_sort_order(conn: &Connection, group_id: &str) -> Result<i64, VaultError> {
    let max_group: Option<i64> = conn.query_row(
        "SELECT MAX(sort_order) FROM groups WHERE parent_group_id = ?1",
        params![group_id],
        |row| row.get(0),
    )?;
    let max_card: Option<i64> = conn.query_row(
        "SELECT MAX(sort_order) FROM cards WHERE group_id = ?1",
        params![group_id],
        |row| row.get(0),
    )?;
    let max_order = match (max_group, max_card) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    };
    Ok(max_order.map(|m| m + 1).unwrap_or(0))
}

fn row_to_group(row: &rusqlite::Row<'_>) -> rusqlite::Result<Group> {
    Ok(Group {
        id: row.get(0)?,
        trip_id: row.get(1)?,
        parent_group_id: row.get(2)?,
        title: row.get(3)?,
        color: row.get(4)?,
        sort_order: row.get(5)?,
        pos_x: row.get(6)?,
        pos_y: row.get(7)?,
        wrap_width: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

fn fetch_card_row(conn: &Connection, card_id: &str) -> Result<Card, VaultError> {
    conn.query_row(
        "SELECT id, trip_id, group_id, sort_order, title, notes, source_url,
                image_path, image_fit, pos_x, pos_y, width, image_height,
                created_at, updated_at
         FROM cards
         WHERE id = ?1",
        params![card_id],
        row_to_card,
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => {
            VaultError::NotFound(format!("Card {card_id} not found"))
        }
        other => VaultError::Db(other),
    })
}

fn read_validated_image_file(path: &std::path::Path) -> Result<(Vec<u8>, String), VaultError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .ok_or_else(|| VaultError::Validation("Image file must have a valid extension".into()))?;
    let ext = normalize_image_extension(ext)?;
    let bytes = fs::read(path)?;
    Ok((bytes, ext))
}

fn row_to_card(row: &rusqlite::Row<'_>) -> rusqlite::Result<Card> {
    Ok(Card {
        id: row.get(0)?,
        trip_id: row.get(1)?,
        group_id: row.get(2)?,
        sort_order: row.get(3)?,
        title: row.get(4)?,
        notes: row.get(5)?,
        source_url: row.get(6)?,
        image_path: row.get(7)?,
        image_fit: row.get(8)?,
        pos_x: row.get(9)?,
        pos_y: row.get(10)?,
        width: row.get(11)?,
        image_height: row.get(12)?,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
    })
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
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn opens_an_existing_vault_created_before_the_snapshot_boundary() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        fs::create_dir_all(vault_root.join("assets/existing-trip")).unwrap();
        let fixture = Connection::open(vault_root.join("trip_planner.db")).unwrap();
        fixture
            .execute_batch(include_str!("../tests/fixtures/existing_vault.sql"))
            .unwrap();
        drop(fixture);

        let service = VaultService::open(vault_root).expect("existing Vault should open");

        let trips = service.list_trips().expect("existing Trips should load");
        assert_eq!(trips.len(), 1);
        assert_eq!(trips[0].id, "existing-trip");
        assert_eq!(trips[0].title, "Saved Siquijor Trip");
        assert_eq!(trips[0].day_count, 1);

        let snapshot = service
            .get_trip_snapshot("existing-trip")
            .expect("existing Trip snapshot should load");
        assert_eq!(snapshot.cards.len(), 1);
        assert_eq!(snapshot.cards[0].title.as_deref(), Some("Coco Grove"));
        assert_eq!(snapshot.groups.len(), 1);
        assert_eq!(snapshot.groups[0].title, "Stay");
        assert_eq!(snapshot.schedule_days.len(), 1);
        assert_eq!(snapshot.schedule_days[0].sections.len(), 1);
        assert_eq!(
            snapshot.schedule_days[0].sections[0].entries[0]
                .linked_card
                .as_ref()
                .and_then(|card| card.title.as_deref()),
            Some("Coco Grove")
        );
    }

    #[test]
    fn trip_snapshot_keeps_canvas_and_schedule_consistent_during_a_concurrent_write() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let reader = VaultService::open(vault_root.clone()).unwrap();
        let writer = VaultService::open(vault_root).unwrap();
        let trip = reader
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();
        let card = reader
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Old title".into()),
                notes: None,
                source_url: None,
                pos_x: 10.0,
                pos_y: 20.0,
            })
            .unwrap();
        let section_id = reader.get_trip_schedule_days(&trip.id).unwrap()[0].sections[0]
            .id
            .clone();
        reader
            .create_linked_entry(CreateLinkedEntryInput {
                section_id,
                card_id: card.id.clone(),
                notes: None,
            })
            .unwrap();

        let snapshot = reader
            .get_trip_snapshot_after_canvas_read(&trip.id, || {
                writer
                    .update_card(UpdateCardInput {
                        id: card.id.clone(),
                        title: Some("New title".into()),
                        notes: None,
                        source_url: None,
                    })
                    .unwrap();
            })
            .unwrap();

        assert_eq!(snapshot.cards[0].title.as_deref(), Some("Old title"));
        assert_eq!(
            snapshot.schedule_days[0].sections[0].entries[0]
                .linked_card
                .as_ref()
                .and_then(|linked| linked.title.as_deref()),
            Some("Old title")
        );
        assert_eq!(
            writer.list_cards(&trip.id).unwrap()[0].title.as_deref(),
            Some("New title")
        );
    }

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
                trim_mode: None,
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
                trim_mode: None,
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
            trim_mode: None,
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

    #[test]
    fn create_section_adds_custom_sections_and_rejects_empty_or_duplicate_names() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(2),
            })
            .unwrap();
        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let day1_id = &days[0].id;

        let morning = service
            .create_section(day1_id, "Morning")
            .expect("create_section should succeed");
        assert_eq!(morning.name, "Morning");
        assert!(!morning.is_default_all_day);
        assert_eq!(morning.sort_order, 1);
        assert!(morning.entries.is_empty());

        let evening = service
            .create_section(day1_id, "  Sunset Drinks  ")
            .expect("create_section should trim");
        assert_eq!(evening.name, "Sunset Drinks");
        assert_eq!(evening.sort_order, 2);

        let updated_days = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(updated_days[0].sections.len(), 3);
        assert_eq!(updated_days[0].sections[0].name, "All-Day");
        assert_eq!(updated_days[0].sections[1].name, "Morning");
        assert_eq!(updated_days[0].sections[2].name, "Sunset Drinks");

        // Empty or duplicate (case-insensitive) should fail validation
        assert!(matches!(
            service.create_section(day1_id, "   "),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.create_section(day1_id, "morning"),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.create_section(day1_id, "All-Day"),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.create_section("nonexistent-day", "Afternoon"),
            Err(VaultError::NotFound(_))
        ));
    }

    #[test]
    fn rename_and_reorder_custom_sections_protects_all_day_and_validates() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Bohol".into(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();
        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let day_id = &days[0].id;
        let all_day_id = &days[0].sections[0].id;

        let sec_a = service.create_section(day_id, "Morning").unwrap();
        let sec_b = service.create_section(day_id, "Afternoon").unwrap();

        // Cannot rename All-Day
        assert!(matches!(
            service.rename_section(all_day_id, "Anything"),
            Err(VaultError::Validation(_))
        ));

        // Cannot rename to empty or duplicate
        assert!(matches!(
            service.rename_section(&sec_a.id, "  "),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.rename_section(&sec_a.id, "afternoon"),
            Err(VaultError::Validation(_))
        ));

        let renamed = service
            .rename_section(&sec_a.id, "Early Morning")
            .expect("rename_section should succeed");
        assert_eq!(renamed.name, "Early Morning");

        // Reorder custom sections: put Afternoon before Early Morning (All-Day stays first)
        service
            .reorder_sections(
                day_id,
                &[
                    all_day_id.clone(),
                    sec_b.id.clone(),
                    sec_a.id.clone(),
                ],
            )
            .expect("reorder_sections should succeed");

        let updated = service.get_trip_schedule_days(&trip.id).unwrap();
        let names: Vec<&str> = updated[0]
            .sections
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, vec!["All-Day", "Afternoon", "Early Morning"]);

        // Cannot move All-Day out of first position
        assert!(matches!(
            service.reorder_sections(
                day_id,
                &[sec_b.id.clone(), all_day_id.clone(), sec_a.id.clone()]
            ),
            Err(VaultError::Validation(_))
        ));
    }

    #[test]
    fn standalone_schedule_entry_crud_persists_and_validates() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Palawan".into(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();
        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let all_day_id = &days[0].sections[0].id;

        // Create standalone entries
        let flight = service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: all_day_id.clone(),
                title: "  Flight arrives 10:30am  ".into(),
                notes: Some("Terminal 3".into()),
            })
            .expect("create_standalone_entry should succeed");
        assert_eq!(flight.title.as_deref(), Some("Flight arrives 10:30am"));
        assert_eq!(flight.notes.as_deref(), Some("Terminal 3"));
        assert_eq!(flight.card_id, None);
        assert_eq!(flight.sort_order, 0);

        let ferry = service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: all_day_id.clone(),
                title: "Port Barton van".into(),
                notes: Some("   ".into()),
            })
            .unwrap();
        assert_eq!(ferry.notes, None);
        assert_eq!(ferry.sort_order, 1);

        // Reject empty title
        assert!(matches!(
            service.create_standalone_entry(CreateStandaloneEntryInput {
                section_id: all_day_id.clone(),
                title: "   ".into(),
                notes: None,
            }),
            Err(VaultError::Validation(_))
        ));

        // Update entry
        let updated = service
            .update_schedule_entry(UpdateScheduleEntryInput {
                id: flight.id.clone(),
                title: Some("Flight arrives 11:00am".into()),
                notes: Some("Delayed 30m".into()),
            })
            .expect("update_schedule_entry should succeed");
        assert_eq!(updated.title.as_deref(), Some("Flight arrives 11:00am"));
        assert_eq!(updated.notes.as_deref(), Some("Delayed 30m"));

        // Delete entry
        service
            .delete_schedule_entry(&flight.id)
            .expect("delete_schedule_entry should succeed");

        let reloaded = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(reloaded[0].sections[0].entries.len(), 1);
        assert_eq!(reloaded[0].sections[0].entries[0].id, ferry.id);
        assert_eq!(reloaded[0].sections[0].entries[0].sort_order, 0);

        assert!(matches!(
            service.delete_schedule_entry(&flight.id),
            Err(VaultError::NotFound(_))
        ));
    }

    #[test]
    fn delete_section_protects_all_day_and_migrates_entries_into_all_day() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();
        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let day_id = &days[0].id;
        let all_day_id = &days[0].sections[0].id;

        let morning = service.create_section(day_id, "Morning").unwrap();
        let evening = service.create_section(day_id, "Evening").unwrap();

        // Existing entry in All-Day
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: all_day_id.clone(),
                title: "Scooter rental".into(),
                notes: None,
            })
            .unwrap();

        // Two entries in Morning
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: morning.id.clone(),
                title: "Cambugahay Falls".into(),
                notes: None,
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: morning.id.clone(),
                title: "Salagdoong Beach".into(),
                notes: None,
            })
            .unwrap();

        // Cannot delete All-Day
        assert!(matches!(
            service.delete_section(all_day_id),
            Err(VaultError::Validation(_))
        ));

        // Deleting Morning moves its entries to All-Day in order after existing All-Day entries
        service
            .delete_section(&morning.id)
            .expect("delete_section should succeed");

        let updated = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(updated[0].sections.len(), 2);
        assert_eq!(updated[0].sections[0].id, *all_day_id);
        assert_eq!(updated[0].sections[1].id, evening.id);
        assert_eq!(updated[0].sections[1].sort_order, 1);

        let all_day_titles: Vec<&str> = updated[0].sections[0]
            .entries
            .iter()
            .map(|e| e.title.as_deref().unwrap())
            .collect();
        assert_eq!(
            all_day_titles,
            vec!["Scooter rental", "Cambugahay Falls", "Salagdoong Beach"]
        );

        assert!(matches!(
            service.delete_section(&morning.id),
            Err(VaultError::NotFound(_))
        ));
    }

    #[test]
    fn move_schedule_entry_reorders_within_section_and_moves_across_sections_and_days() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(2),
            })
            .unwrap();
        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let day1_all_day = &days[0].sections[0].id;
        let day2_all_day = &days[1].sections[0].id;
        let day1_morning = service.create_section(&days[0].id, "Morning").unwrap();

        let e1 = service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_all_day.clone(),
                title: "First".into(),
                notes: None,
            })
            .unwrap();
        let e2 = service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_all_day.clone(),
                title: "Second".into(),
                notes: None,
            })
            .unwrap();
        let e3 = service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_all_day.clone(),
                title: "Third".into(),
                notes: None,
            })
            .unwrap();

        // 1. Reorder within same section: move Third to index 0 -> [Third, First, Second]
        service
            .move_schedule_entry(MoveScheduleEntryInput {
                entry_id: e3.id.clone(),
                target_section_id: day1_all_day.clone(),
                target_index: 0,
            })
            .expect("reorder within section should succeed");

        let d = service.get_trip_schedule_days(&trip.id).unwrap();
        let titles: Vec<&str> = d[0].sections[0]
            .entries
            .iter()
            .map(|e| e.title.as_deref().unwrap())
            .collect();
        assert_eq!(titles, vec!["Third", "First", "Second"]);

        // 2. Move across sections on same day: move First to Morning index 0
        service
            .move_schedule_entry(MoveScheduleEntryInput {
                entry_id: e1.id.clone(),
                target_section_id: day1_morning.id.clone(),
                target_index: 0,
            })
            .expect("move across sections should succeed");

        let d = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(d[0].sections[0].entries.len(), 2);
        assert_eq!(d[0].sections[1].entries.len(), 1);
        assert_eq!(d[0].sections[1].entries[0].id, e1.id);

        // 3. Move across days: move Second to Day 2 All-Day
        service
            .move_schedule_entry(MoveScheduleEntryInput {
                entry_id: e2.id.clone(),
                target_section_id: day2_all_day.clone(),
                target_index: 0,
            })
            .expect("move across days should succeed");

        let d = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(d[0].sections[0].entries.len(), 1);
        assert_eq!(d[0].sections[0].entries[0].id, e3.id);
        assert_eq!(d[1].sections[0].entries.len(), 1);
        assert_eq!(d[1].sections[0].entries[0].id, e2.id);
    }

    #[test]
    fn reorder_days_moves_sections_and_entries_atomically_and_validates() {
        let dir = TempDir::new().unwrap();
        let service = VaultService::open(dir.path().to_path_buf()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: Some("2026-06-12".into()),
                day_count: Some(3),
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let d1_id = days[0].id.clone();
        let d2_id = days[1].id.clone();
        let d3_id = days[2].id.clone();

        // Populate Day 1, Day 2, Day 3 with custom sections and entries
        let d1_morning = service.create_section(&d1_id, "Morning").unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: d1_morning.id.clone(),
                title: "D1 Ferry".into(),
                notes: None,
            })
            .unwrap();

        let d2_evening = service.create_section(&d2_id, "Evening").unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: days[1].sections[0].id.clone(),
                title: "D2 Resort".into(),
                notes: None,
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: d2_evening.id.clone(),
                title: "D2 Sunset".into(),
                notes: None,
            })
            .unwrap();

        // Validation: missing day, duplicate day, unknown trip
        assert!(matches!(
            service.reorder_days(&trip.id, &[d1_id.clone(), d2_id.clone()]),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.reorder_days(&trip.id, &[d1_id.clone(), d1_id.clone(), d3_id.clone()]),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.reorder_days("nonexistent-trip", &[d1_id.clone(), d2_id.clone(), d3_id.clone()]),
            Err(VaultError::NotFound(_))
        ));

        // Reorder: [Day 3, Day 1, Day 2]
        service
            .reorder_days(&trip.id, &[d3_id.clone(), d1_id.clone(), d2_id.clone()])
            .expect("reorder_days should succeed");

        let reordered = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(reordered.len(), 3);
        assert_eq!(reordered[0].id, d3_id);
        assert_eq!(reordered[0].sort_order, 0);
        assert_eq!(reordered[1].id, d1_id);
        assert_eq!(reordered[1].sort_order, 1);
        assert_eq!(reordered[1].sections[1].name, "Morning");
        assert_eq!(reordered[1].sections[1].entries[0].title.as_deref(), Some("D1 Ferry"));
        assert_eq!(reordered[2].id, d2_id);
        assert_eq!(reordered[2].sort_order, 2);
        assert_eq!(reordered[2].sections[0].entries[0].title.as_deref(), Some("D2 Resort"));
        assert_eq!(reordered[2].sections[1].name, "Evening");
        assert_eq!(reordered[2].sections[1].entries[0].title.as_deref(), Some("D2 Sunset"));
    }

    #[test]
    fn update_trip_safe_duration_trimming_handles_empty_rescue_and_delete_modes() {
        let dir = TempDir::new().unwrap();
        let service = VaultService::open(dir.path().to_path_buf()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(4),
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let d2_all_day = days[1].sections[0].id.clone();
        let d3_all_day = days[2].sections[0].id.clone();
        let d4_all_day = days[3].sections[0].id.clone();

        // Day 2 already has an entry in All-Day
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: d2_all_day.clone(),
                title: "D2 Existing".into(),
                notes: None,
            })
            .unwrap();

        // Day 3 has an entry in All-Day and a custom section entry
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: d3_all_day,
                title: "D3 All-Day".into(),
                notes: None,
            })
            .unwrap();
        let d3_evening = service.create_section(&days[2].id, "Evening").unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: d3_evening.id,
                title: "D3 Evening".into(),
                notes: None,
            })
            .unwrap();

        // Day 4 has an entry
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: d4_all_day,
                title: "D4 Morning Ferry".into(),
                notes: None,
            })
            .unwrap();

        // Trimming to 2 days without trim_mode must fail when trimmed days have entries
        let missing_mode = service.update_trip(UpdateTripInput {
            id: trip.id.clone(),
            title: "Siquijor".into(),
            start_date: None,
            day_count: Some(2),
            trim_mode: None,
        });
        assert!(matches!(missing_mode, Err(VaultError::Validation(_))));
        assert_eq!(service.get_trip_schedule_days(&trip.id).unwrap().len(), 4);

        // Mode 1: move_to_last_day_all_day rescues Day 3 & Day 4 entries into Day 2 All-Day in order
        let rescued = service
            .update_trip(UpdateTripInput {
                id: trip.id.clone(),
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(2),
                trim_mode: Some(TrimDaysMode::MoveToLastDayAllDay),
            })
            .expect("move_to_last_day_all_day trim should succeed");
        assert_eq!(rescued.day_count, 2);

        let after_rescue = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(after_rescue.len(), 2);
        let d2_titles: Vec<&str> = after_rescue[1].sections[0]
            .entries
            .iter()
            .filter_map(|e| e.title.as_deref())
            .collect();
        assert_eq!(
            d2_titles,
            vec!["D2 Existing", "D3 All-Day", "D3 Evening", "D4 Morning Ferry"]
        );

        // Mode 2: delete_entries removes Day 2 and its entries when trimming from 2 -> 1
        let deleted = service
            .update_trip(UpdateTripInput {
                id: trip.id.clone(),
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(1),
                trim_mode: Some(TrimDaysMode::DeleteEntries),
            })
            .expect("delete_entries trim should succeed");
        assert_eq!(deleted.day_count, 1);

        let after_delete = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(after_delete.len(), 1);
        assert!(after_delete[0].sections[0].entries.is_empty());

        // Growing back to 3 and trimming empty Day 3 -> 2 succeeds with trim_mode: None
        service
            .update_trip(UpdateTripInput {
                id: trip.id.clone(),
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(3),
                trim_mode: None,
            })
            .unwrap();
        let trimmed_empty = service
            .update_trip(UpdateTripInput {
                id: trip.id.clone(),
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(2),
                trim_mode: None,
            })
            .expect("trimming empty trailing days should succeed without trim_mode");
        assert_eq!(trimmed_empty.day_count, 2);
    }

    #[test]
    fn create_card_and_list_cards_persist_blank_text_and_link_cards() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let service = VaultService::open(vault_root.clone()).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();

        let blank = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: None,
                notes: None,
                source_url: None,
                pos_x: 120.5,
                pos_y: 80.0,
            })
            .expect("blank card should be created");

        assert_eq!(blank.trip_id, trip.id);
        assert_eq!(blank.pos_x, 120.5);
        assert_eq!(blank.pos_y, 80.0);
        assert_eq!(blank.width, 240.0);
        assert_eq!(blank.image_fit, "fill");
        assert_eq!(blank.title, None);

        let link = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("  airbnb.com  ".into()),
                notes: Some("Oceanfront villa".into()),
                source_url: Some("https://www.airbnb.com/rooms/123".into()),
                pos_x: 400.0,
                pos_y: 220.0,
            })
            .expect("link card should be created");

        assert_eq!(link.title.as_deref(), Some("airbnb.com"));
        assert_eq!(link.notes.as_deref(), Some("Oceanfront villa"));
        assert_eq!(
            link.source_url.as_deref(),
            Some("https://www.airbnb.com/rooms/123")
        );

        let cards = service.list_cards(&trip.id).unwrap();
        assert_eq!(cards.len(), 2);

        // Missing trip returns NotFound
        let missing = service.create_card(CreateCardInput {
            trip_id: "nonexistent".into(),
            title: None,
            notes: None,
            source_url: None,
            pos_x: 0.0,
            pos_y: 0.0,
        });
        assert!(matches!(missing, Err(VaultError::NotFound(_))));
    }

    #[test]
    fn update_card_position_and_delete_card_persist_changes() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Palawan".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();

        let card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Old Title".into()),
                notes: None,
                source_url: None,
                pos_x: 10.0,
                pos_y: 20.0,
            })
            .unwrap();

        let updated = service
            .update_card(UpdateCardInput {
                id: card.id.clone(),
                title: Some("El Nido Lagoon".into()),
                notes: Some("Book kayak early".into()),
                source_url: Some("https://example.com/lagoon".into()),
            })
            .expect("update_card should succeed");

        assert_eq!(updated.title.as_deref(), Some("El Nido Lagoon"));
        assert_eq!(updated.notes.as_deref(), Some("Book kayak early"));
        assert_eq!(
            updated.source_url.as_deref(),
            Some("https://example.com/lagoon")
        );
        assert_eq!(updated.pos_x, 10.0);

        let moved = service
            .update_card_position(UpdateCardPositionInput {
                id: card.id.clone(),
                pos_x: 345.5,
                pos_y: -120.25,
            })
            .expect("update_card_position should succeed");

        assert_eq!(moved.pos_x, 345.5);
        assert_eq!(moved.pos_y, -120.25);
        assert_eq!(moved.title.as_deref(), Some("El Nido Lagoon"));

        service
            .delete_card(&card.id, None)
            .expect("delete_card should succeed");
        assert!(service.list_cards(&trip.id).unwrap().is_empty());

        let missing = service.delete_card(&card.id, None);
        assert!(matches!(missing, Err(VaultError::NotFound(_))));
    }

    #[test]
    fn update_trip_camera_persists_pan_zoom_and_initialized_flag() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let service = VaultService::open(vault_root.clone()).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Bohol".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();
        assert!(!trip.camera_initialized);
        assert_eq!(trip.camera_x, 0.0);
        assert_eq!(trip.camera_y, 0.0);
        assert_eq!(trip.camera_zoom, 1.0);

        let updated = service
            .update_trip_camera(UpdateTripCameraInput {
                trip_id: trip.id.clone(),
                camera_x: -180.5,
                camera_y: 95.25,
                camera_zoom: 1.4,
            })
            .expect("update_trip_camera should succeed");

        assert!(updated.camera_initialized);
        assert_eq!(updated.camera_x, -180.5);
        assert_eq!(updated.camera_y, 95.25);
        assert_eq!(updated.camera_zoom, 1.4);

        drop(service);
        let reopened = VaultService::open(vault_root).unwrap();
        let trips = reopened.list_trips().unwrap();
        assert!(trips[0].camera_initialized);
        assert_eq!(trips[0].camera_x, -180.5);
        assert_eq!(trips[0].camera_y, 95.25);
        assert_eq!(trips[0].camera_zoom, 1.4);

        let invalid_zoom = reopened.update_trip_camera(UpdateTripCameraInput {
            trip_id: trip.id,
            camera_x: 0.0,
            camera_y: 0.0,
            camera_zoom: 0.0,
        });
        assert!(matches!(invalid_zoom, Err(VaultError::Validation(_))));
    }

    #[test]
    fn create_card_from_image_bytes_and_file_save_verbatim_and_normalize_size() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let service = VaultService::open(vault_root.clone()).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();

        let raw_png_bytes = b"\x89PNG\r\n\x1a\nfake-png-payload-123".to_vec();
        let bytes_card = service
            .create_card_from_image_bytes(CreateCardFromImageBytesInput {
                trip_id: trip.id.clone(),
                bytes: raw_png_bytes.clone(),
                extension: "png".into(),
                pos_x: 120.0,
                pos_y: 80.0,
                title: None,
            })
            .expect("create_card_from_image_bytes should succeed");

        let rel_path = bytes_card
            .image_path
            .as_deref()
            .expect("image_path should be set");
        assert!(rel_path.starts_with(&format!("assets/{}/", trip.id)));
        assert!(rel_path.ends_with(".png"));
        assert_eq!(bytes_card.image_fit, "fill");
        assert_eq!(bytes_card.width, 240.0);
        assert_eq!(bytes_card.image_height, 160.0);
        assert_eq!(fs::read(vault_root.join(rel_path)).unwrap(), raw_png_bytes);

        let external_file = tmp.path().join("beach-sunset.JPEG");
        let raw_jpg_bytes = b"\xff\xd8\xff\xe0fake-jpeg-payload".to_vec();
        fs::write(&external_file, &raw_jpg_bytes).unwrap();

        let file_card = service
            .create_card_from_image_file(CreateCardFromImageFileInput {
                trip_id: trip.id.clone(),
                file_path: external_file.to_string_lossy().into_owned(),
                pos_x: 300.0,
                pos_y: 200.0,
            })
            .expect("create_card_from_image_file should succeed");

        let file_rel = file_card
            .image_path
            .as_deref()
            .expect("image_path should be set");
        assert!(file_rel.starts_with(&format!("assets/{}/", trip.id)));
        assert!(file_rel.ends_with(".jpeg"));
        assert_eq!(file_card.image_fit, "fill");
        assert_eq!(file_card.width, 240.0);
        assert_eq!(file_card.image_height, 160.0);
        assert_eq!(fs::read(vault_root.join(file_rel)).unwrap(), raw_jpg_bytes);

        let empty_err = service.create_card_from_image_bytes(CreateCardFromImageBytesInput {
            trip_id: trip.id,
            bytes: vec![],
            extension: "png".into(),
            pos_x: 0.0,
            pos_y: 0.0,
            title: None,
        });
        assert!(matches!(empty_err, Err(VaultError::Validation(_))));
    }

    #[test]
    fn attach_and_replace_card_image_and_delete_card_cleans_up_orphans() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let service = VaultService::open(vault_root.clone()).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Palawan".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();

        let card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Lagoon".into()),
                notes: None,
                source_url: None,
                pos_x: 10.0,
                pos_y: 20.0,
            })
            .unwrap();
        let img1_bytes = b"\x89PNG\r\n\x1a\nfirst-image".to_vec();
        let attached1 = service
            .attach_image_bytes_to_card(AttachImageBytesInput {
                card_id: card.id.clone(),
                bytes: img1_bytes.clone(),
                extension: "png".into(),
            })
            .expect("attach_image_bytes_to_card should succeed");

        let rel1 = attached1.image_path.clone().unwrap();
        assert!(vault_root.join(&rel1).exists());
        assert_eq!(fs::read(vault_root.join(&rel1)).unwrap(), img1_bytes);

        let external_img2 = tmp.path().join("second.webp");
        let img2_bytes = b"RIFFxxxxWEBPsecond-image".to_vec();
        fs::write(&external_img2, &img2_bytes).unwrap();

        let attached2 = service
            .attach_image_file_to_card(AttachImageFileInput {
                card_id: card.id.clone(),
                file_path: external_img2.to_string_lossy().into_owned(),
            })
            .expect("attach_image_file_to_card should succeed");

        let rel2 = attached2.image_path.clone().unwrap();
        assert_ne!(rel1, rel2);
        assert!(!vault_root.join(&rel1).exists(), "replaced image should be deleted");
        assert!(vault_root.join(&rel2).exists());

        service
            .delete_card(&card.id, None)
            .expect("delete_card should succeed");
        assert!(!vault_root.join(&rel2).exists(), "deleted card image should be cleaned up");
    }

    #[test]
    fn update_card_image_fit_and_size_persist_and_clamp_bounds() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let service = VaultService::open(vault_root.clone()).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Siargao".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();

        let card = service
            .create_card_from_image_bytes(CreateCardFromImageBytesInput {
                trip_id: trip.id.clone(),
                bytes: b"\x89PNG\r\n\x1a\npayload".to_vec(),
                extension: "png".into(),
                pos_x: 0.0,
                pos_y: 0.0,
                title: None,
            })
            .unwrap();

        let fitted = service
            .update_card_image_fit(UpdateCardImageFitInput {
                id: card.id.clone(),
                image_fit: "fit".into(),
            })
            .expect("update_card_image_fit should succeed");
        assert_eq!(fitted.image_fit, "fit");

        let invalid_fit = service.update_card_image_fit(UpdateCardImageFitInput {
            id: card.id.clone(),
            image_fit: "stretch".into(),
        });
        assert!(matches!(invalid_fit, Err(VaultError::Validation(_))));

        let resized = service
            .update_card_size(UpdateCardSizeInput {
                id: card.id.clone(),
                width: 420.0,
                image_height: 280.0,
            })
            .expect("update_card_size should succeed");
        assert_eq!(resized.width, 420.0);
        assert_eq!(resized.image_height, 280.0);

        // Clamping to min/max bounds
        let clamped_min = service
            .update_card_size(UpdateCardSizeInput {
                id: card.id.clone(),
                width: 40.0,
                image_height: 10.0,
            })
            .unwrap();
        assert_eq!(clamped_min.width, 180.0);
        assert_eq!(clamped_min.image_height, 100.0);

        let clamped_max = service
            .update_card_size(UpdateCardSizeInput {
                id: card.id.clone(),
                width: 1200.0,
                image_height: 999.0,
            })
            .unwrap();
        assert_eq!(clamped_max.width, 640.0);
        assert_eq!(clamped_max.image_height, 600.0);

        drop(service);
        let reopened = VaultService::open(vault_root).unwrap();
        let cards = reopened.list_cards(&trip.id).unwrap();
        assert_eq!(cards[0].image_fit, "fit");
        assert_eq!(cards[0].width, 640.0);
        assert_eq!(cards[0].image_height, 600.0);
    }

    #[test]
    fn group_crud_nesting_wrap_width_and_validation() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let service = VaultService::open(vault_root.clone()).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();
        let other_trip = service
            .create_trip(CreateTripInput {
                title: "Bohol".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();

        let root_group = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: None,
                title: "  Siquijor  ".into(),
                color: Some("sky".into()),
                pos_x: 120.0,
                pos_y: 80.0,
                wrap_width: Some(640.0),
            })
            .expect("create root group should succeed");

        assert_eq!(root_group.title, "Siquijor");
        assert_eq!(root_group.color, "sky");
        assert_eq!(root_group.parent_group_id, None);
        assert_eq!(root_group.pos_x, 120.0);
        assert_eq!(root_group.pos_y, 80.0);
        assert_eq!(root_group.wrap_width, Some(640.0));

        let stay_group = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: Some(root_group.id.clone()),
                title: "Stay".into(),
                color: Some("mint".into()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .expect("create nested child group should succeed");
        assert_eq!(stay_group.parent_group_id.as_deref(), Some(root_group.id.as_str()));
        assert_eq!(stay_group.sort_order, 0);

        let beachfront = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: Some(stay_group.id.clone()),
                title: "Beachfront".into(),
                color: None,
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .expect("create 3rd level nested group should succeed");
        assert_eq!(beachfront.parent_group_id.as_deref(), Some(stay_group.id.as_str()));
        assert_eq!(beachfront.color, "sky");

        let updated = service
            .update_group(UpdateGroupInput {
                id: root_group.id.clone(),
                title: "Siquijor Island".into(),
                color: "peach".into(),
            })
            .expect("update_group should succeed");
        assert_eq!(updated.title, "Siquijor Island");
        assert_eq!(updated.color, "peach");

        let moved = service
            .update_group_position(UpdateGroupPositionInput {
                id: root_group.id.clone(),
                pos_x: 310.5,
                pos_y: -45.0,
            })
            .expect("update_group_position should succeed");
        assert_eq!(moved.pos_x, 310.5);
        assert_eq!(moved.pos_y, -45.0);

        let resized = service
            .update_group_wrap_width(UpdateGroupWrapWidthInput {
                id: root_group.id.clone(),
                wrap_width: Some(820.0),
            })
            .expect("update_group_wrap_width should succeed");
        assert_eq!(resized.wrap_width, Some(820.0));

        // Validation: empty title, invalid wrap_width, cross-trip parent
        assert!(matches!(
            service.create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: None,
                title: "   ".into(),
                color: None,
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            }),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.update_group_wrap_width(UpdateGroupWrapWidthInput {
                id: root_group.id.clone(),
                wrap_width: Some(40.0),
            }),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.create_group(CreateGroupInput {
                trip_id: other_trip.id.clone(),
                parent_group_id: Some(root_group.id.clone()),
                title: "Cross-trip".into(),
                color: None,
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            }),
            Err(VaultError::Validation(_))
        ));

        // Reopen vault to confirm SQLite persistence
        drop(service);
        let reopened = VaultService::open(vault_root).unwrap();
        let groups = reopened.list_groups(&trip.id).unwrap();
        assert_eq!(groups.len(), 3);
        let loaded_root = groups.iter().find(|g| g.id == root_group.id).unwrap();
        assert_eq!(loaded_root.title, "Siquijor Island");
        assert_eq!(loaded_root.color, "peach");
        assert_eq!(loaded_root.pos_x, 310.5);
        assert_eq!(loaded_root.pos_y, -45.0);
        assert_eq!(loaded_root.wrap_width, Some(820.0));
    }

    #[test]
    fn move_group_and_move_card_handle_reordering_nesting_root_extraction_and_cycle_rejection() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();

        let group_a = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: None,
                title: "Siquijor".into(),
                color: Some("sky".into()),
                pos_x: 100.0,
                pos_y: 100.0,
                wrap_width: None,
            })
            .unwrap();
        let group_b = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: Some(group_a.id.clone()),
                title: "Stay".into(),
                color: Some("mint".into()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();
        let group_c = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: Some(group_b.id.clone()),
                title: "Beachfront".into(),
                color: Some("peach".into()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();

        let card_1 = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Coco Grove".into()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
            })
            .unwrap();
        let card_2 = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("White Villas".into()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
            })
            .unwrap();

        // Move card_1 and card_2 into group_a
        let card_1 = service
            .move_card(MoveCardInput {
                card_id: card_1.id.clone(),
                target_group_id: Some(group_a.id.clone()),
                target_index: None,
                pos_x: None,
                pos_y: None,
            })
            .unwrap();
        assert_eq!(card_1.group_id.as_deref(), Some(group_a.id.as_str()));
        assert_eq!(card_1.sort_order, 1);

        let card_2 = service
            .move_card(MoveCardInput {
                card_id: card_2.id.clone(),
                target_group_id: Some(group_a.id.clone()),
                target_index: Some(0),
                pos_x: None,
                pos_y: None,
            })
            .unwrap();
        assert_eq!(card_2.sort_order, 0);

        let groups = service.list_groups(&trip.id).unwrap();
        let updated_b = groups.iter().find(|g| g.id == group_b.id).unwrap();
        assert_eq!(updated_b.sort_order, 1);

        // Cycle rejection: self, child, grandchild
        assert!(matches!(
            service.move_group(MoveGroupInput {
                group_id: group_a.id.clone(),
                target_parent_group_id: Some(group_a.id.clone()),
                target_index: None,
                pos_x: None,
                pos_y: None,
            }),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.move_group(MoveGroupInput {
                group_id: group_a.id.clone(),
                target_parent_group_id: Some(group_b.id.clone()),
                target_index: None,
                pos_x: None,
                pos_y: None,
            }),
            Err(VaultError::Validation(_))
        ));
        assert!(matches!(
            service.move_group(MoveGroupInput {
                group_id: group_a.id.clone(),
                target_parent_group_id: Some(group_c.id.clone()),
                target_index: None,
                pos_x: None,
                pos_y: None,
            }),
            Err(VaultError::Validation(_))
        ));

        // Move group_c from group_b into group_a at index 1
        let moved_c = service
            .move_group(MoveGroupInput {
                group_id: group_c.id.clone(),
                target_parent_group_id: Some(group_a.id.clone()),
                target_index: Some(1),
                pos_x: None,
                pos_y: None,
            })
            .unwrap();
        assert_eq!(moved_c.parent_group_id.as_deref(), Some(group_a.id.as_str()));
        assert_eq!(moved_c.sort_order, 1);

        // Move group_c and card_1 out to root Canvas
        let root_c = service
            .move_group(MoveGroupInput {
                group_id: group_c.id.clone(),
                target_parent_group_id: None,
                target_index: None,
                pos_x: Some(500.0),
                pos_y: Some(250.0),
            })
            .unwrap();
        assert_eq!(root_c.parent_group_id, None);
        assert_eq!(root_c.pos_x, 500.0);
        assert_eq!(root_c.pos_y, 250.0);

        let root_card_1 = service
            .move_card(MoveCardInput {
                card_id: card_1.id.clone(),
                target_group_id: None,
                target_index: None,
                pos_x: Some(620.0),
                pos_y: Some(310.0),
            })
            .unwrap();
        assert_eq!(root_card_1.group_id, None);
        assert_eq!(root_card_1.pos_x, 620.0);
        assert_eq!(root_card_1.pos_y, 310.0);
    }

    #[test]
    fn delete_group_promotes_direct_children_atomically_for_nested_and_top_level() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: None,
            })
            .unwrap();

        let root = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: None,
                title: "Siquijor".into(),
                color: Some("sky".into()),
                pos_x: 100.0,
                pos_y: 150.0,
                wrap_width: None,
            })
            .unwrap();
        let sub = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: Some(root.id.clone()),
                title: "Stay".into(),
                color: Some("mint".into()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();
        let grandchild = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: Some(sub.id.clone()),
                title: "Resorts".into(),
                color: Some("lavender".into()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();

        let card_1 = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Ferry".into()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
            })
            .unwrap();
        let card_2 = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Coco Grove".into()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
            })
            .unwrap();

        service
            .move_card(MoveCardInput {
                card_id: card_1.id.clone(),
                target_group_id: Some(root.id.clone()),
                target_index: None,
                pos_x: None,
                pos_y: None,
            })
            .unwrap();
        service
            .move_card(MoveCardInput {
                card_id: card_2.id.clone(),
                target_group_id: Some(sub.id.clone()),
                target_index: None,
                pos_x: None,
                pos_y: None,
            })
            .unwrap();

        // Delete nested group `sub`: grandchild + card_2 should be promoted to `root`
        service.delete_group(&sub.id).expect("delete nested group should succeed");

        let groups_after_sub = service.list_groups(&trip.id).unwrap();
        assert_eq!(groups_after_sub.len(), 2);
        assert!(groups_after_sub.iter().all(|g| g.id != sub.id));
        let promoted_grandchild = groups_after_sub
            .iter()
            .find(|g| g.id == grandchild.id)
            .unwrap();
        assert_eq!(
            promoted_grandchild.parent_group_id.as_deref(),
            Some(root.id.as_str())
        );

        let cards_after_sub = service.list_cards(&trip.id).unwrap();
        assert_eq!(cards_after_sub.len(), 2);
        let promoted_card_2 = cards_after_sub.iter().find(|c| c.id == card_2.id).unwrap();
        assert_eq!(promoted_card_2.group_id.as_deref(), Some(root.id.as_str()));
        assert!(promoted_grandchild.sort_order < promoted_card_2.sort_order);

        // Delete top-level group `root`: grandchild, card_2, card_1 promoted to root Canvas with non-overlapping positions
        service.delete_group(&root.id).expect("delete top-level group should succeed");

        let groups_after_root = service.list_groups(&trip.id).unwrap();
        assert_eq!(groups_after_root.len(), 1);
        let root_grandchild = &groups_after_root[0];
        assert_eq!(root_grandchild.id, grandchild.id);
        assert_eq!(root_grandchild.parent_group_id, None);

        let cards_after_root = service.list_cards(&trip.id).unwrap();
        assert_eq!(cards_after_root.len(), 2);
        for c in &cards_after_root {
            assert_eq!(c.group_id, None);
        }

        // Verify all 3 promoted items have distinct non-overlapping positions near (100, 150)
        let positions: Vec<(i64, i64)> = std::iter::once((root_grandchild.pos_x as i64, root_grandchild.pos_y as i64))
            .chain(cards_after_root.iter().map(|c| (c.pos_x as i64, c.pos_y as i64)))
            .collect();
        let unique: std::collections::HashSet<_> = positions.iter().copied().collect();
        assert_eq!(unique.len(), 3);
    }

    #[test]
    fn create_linked_entry_supports_multi_slot_live_card_updates_and_per_entry_notes() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: Some("2026-06-12".into()),
                day_count: Some(3),
            })
            .unwrap();
        let other_trip = service
            .create_trip(CreateTripInput {
                title: "Bohol".into(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let day1_all_day = days[0].sections[0].id.clone();
        let day2_custom = service.create_section(&days[1].id, "Afternoon").unwrap();
        let day3_all_day = days[2].sections[0].id.clone();

        let card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Coco Grove Resort".into()),
                notes: Some("Beachfront cottages".into()),
                source_url: Some("https://cocogrove.ph".into()),
                pos_x: 50.0,
                pos_y: 60.0,
            })
            .unwrap();

        let e1 = service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day1_all_day.clone(),
                card_id: card.id.clone(),
                notes: Some("Check-in 2pm".into()),
            })
            .expect("link on day 1 should succeed");
        let e2 = service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day2_custom.id.clone(),
                card_id: card.id.clone(),
                notes: None,
            })
            .expect("link on day 2 should succeed");
        let e3 = service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day3_all_day.clone(),
                card_id: card.id.clone(),
                notes: Some("Check-out 11am".into()),
            })
            .expect("link on day 3 should succeed");

        assert_eq!(e1.card_id.as_deref(), Some(card.id.as_str()));
        assert_eq!(e1.notes.as_deref(), Some("Check-in 2pm"));
        assert_eq!(
            e1.linked_card.as_ref().and_then(|c| c.title.as_deref()),
            Some("Coco Grove Resort")
        );

        let other_days = service.get_trip_schedule_days(&other_trip.id).unwrap();
        let cross_trip = service.create_linked_entry(CreateLinkedEntryInput {
            section_id: other_days[0].sections[0].id.clone(),
            card_id: card.id.clone(),
            notes: None,
        });
        assert!(matches!(cross_trip, Err(VaultError::Validation(_))));

        service
            .update_card(UpdateCardInput {
                id: card.id.clone(),
                title: Some("Coco Grove Beach Resort".into()),
                notes: Some("Updated beachfront".into()),
                source_url: Some("https://www.cocogrove.ph".into()),
            })
            .unwrap();

        service
            .update_schedule_entry(UpdateScheduleEntryInput {
                id: e2.id.clone(),
                title: None,
                notes: Some("Pool day".into()),
            })
            .unwrap();

        let updated_days = service.get_trip_schedule_days(&trip.id).unwrap();
        let d1_entry = &updated_days[0].sections[0].entries[0];
        let d2_entry = &updated_days[1].sections[1].entries[0];
        let d3_entry = &updated_days[2].sections[0].entries[0];

        assert_eq!(d1_entry.id, e1.id);
        assert_eq!(d3_entry.id, e3.id);
        for entry in [d1_entry, d2_entry, d3_entry] {
            let linked = entry.linked_card.as_ref().expect("linked_card should be present");
            assert_eq!(linked.title.as_deref(), Some("Coco Grove Beach Resort"));
            assert_eq!(linked.notes.as_deref(), Some("Updated beachfront"));
            assert_eq!(linked.source_url.as_deref(), Some("https://www.cocogrove.ph"));
        }
        assert_eq!(d1_entry.notes.as_deref(), Some("Check-in 2pm"));
        assert_eq!(d2_entry.notes.as_deref(), Some("Pool day"));
        assert_eq!(d3_entry.notes.as_deref(), Some("Check-out 11am"));
    }

    #[test]
    fn delete_card_requires_mode_when_linked_and_supports_delete_or_detach_entries() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor".into(),
                start_date: None,
                day_count: Some(2),
            })
            .unwrap();
        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let day1_all_day = days[0].sections[0].id.clone();
        let day2_all_day = days[1].sections[0].id.clone();

        let card_a = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Siquijor Ferry".into()),
                notes: Some("OceanJet".into()),
                source_url: None,
                pos_x: 10.0,
                pos_y: 20.0,
            })
            .unwrap();
        let card_b = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Paliton Beach".into()),
                notes: Some("Sunset spot".into()),
                source_url: Some("https://maps.example.com/paliton".into()),
                pos_x: 30.0,
                pos_y: 40.0,
            })
            .unwrap();

        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day1_all_day.clone(),
                card_id: card_a.id.clone(),
                notes: Some("Check-in 8am".into()),
            })
            .unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day2_all_day.clone(),
                card_id: card_a.id.clone(),
                notes: None,
            })
            .unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day1_all_day.clone(),
                card_id: card_b.id.clone(),
                notes: Some("Bring towel".into()),
            })
            .unwrap();

        let missing_mode = service.delete_card(&card_a.id, None);
        assert!(matches!(missing_mode, Err(VaultError::Validation(_))));

        service
            .delete_card(&card_a.id, Some(DeleteCardMode::DeleteEntries))
            .expect("delete_entries should succeed");

        let days_after_delete = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(days_after_delete[0].sections[0].entries.len(), 1);
        assert!(days_after_delete[1].sections[0].entries.is_empty());

        service
            .delete_card(&card_b.id, Some(DeleteCardMode::DetachEntries))
            .expect("detach_entries should succeed");

        assert!(service.list_cards(&trip.id).unwrap().is_empty());
        let days_after_detach = service.get_trip_schedule_days(&trip.id).unwrap();
        assert_eq!(days_after_detach[0].sections[0].entries.len(), 1);
        let detached = &days_after_detach[0].sections[0].entries[0];
        assert_eq!(detached.card_id, None);
        assert_eq!(detached.linked_card, None);
        assert_eq!(detached.title.as_deref(), Some("Paliton Beach"));
        assert_eq!(
            detached.notes.as_deref(),
            Some("Sunset spot\n\nBring towel")
        );
    }
}
