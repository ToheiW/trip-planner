use std::collections::HashMap;
use std::fs;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use super::bounds::canvas_bounds;
use super::canvas::{load_cards, load_groups};
use super::categories::{load_categories, seed_default_categories_in_tx};
use super::schedule::{
    insert_schedule_day_with_all_day_section, load_schedule_days_with_cards,
};
use super::types::{
    Card, CreateTripInput, FullTripSnapshot, PatchTripInput, ScheduleDay, TrimDaysMode, Trip,
    TripSnapshot, UpdateTripCameraInput, UpdateTripInput, VaultError,
};
use super::VaultService;

impl VaultService {
    pub fn list_trips(&self) -> Result<Vec<Trip>, VaultError> {
        self.with_read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.title, t.start_date, t.camera_x, t.camera_y, t.camera_zoom,
                        t.camera_initialized, COUNT(d.id) AS day_count, t.created_at, t.updated_at
                 FROM trips t
                 LEFT JOIN schedule_days d ON d.trip_id = t.id
                 GROUP BY t.id
                 ORDER BY t.created_at DESC, t.title ASC",
            )?;

            let rows = stmt.query_map([], row_to_trip)?;

            let mut trips = Vec::new();
            for row in rows {
                trips.push(row?);
            }
            Ok(trips)
        })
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
        let assets_dir = self.trip_assets_dir(&trip_id);
        fs::create_dir_all(&assets_dir)?;

        let tx_result = self.with_tx(|tx, _effects| {
            tx.execute(
                "INSERT INTO trips (id, title, start_date, camera_x, camera_y, camera_zoom, created_at, updated_at)
                 VALUES (?1, ?2, ?3, 0.0, 0.0, 1.0, ?4, ?4)",
                params![trip_id, title, start_date, now],
            )?;

            for sort_order in 0..day_count {
                insert_schedule_day_with_all_day_section(tx, &trip_id, sort_order as i64)?;
            }
            seed_default_categories_in_tx(tx, &trip_id, &now)?;
            Ok(())
        });

        if let Err(err) = tx_result {
            let _ = fs::remove_dir(&assets_dir);
            return Err(err);
        }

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

    pub fn get_trip_snapshot(&self, trip_id: &str) -> Result<TripSnapshot, VaultError> {
        self.load_full_trip_snapshot(trip_id).map(Into::into)
    }

    pub fn load_full_trip_snapshot(
        &self,
        trip_id: &str,
    ) -> Result<FullTripSnapshot, VaultError> {
        self.load_full_trip_snapshot_with(trip_id, || {})
    }

    fn load_full_trip_snapshot_with<F>(
        &self,
        trip_id: &str,
        after_canvas_read: F,
    ) -> Result<FullTripSnapshot, VaultError>
    where
        F: FnOnce(),
    {
        self.with_read_tx(|tx| {
            let trip = fetch_trip_by_id(tx, trip_id)?;
            let cards = load_cards(tx, trip_id)?;
            let groups = load_groups(tx, trip_id)?;
            let categories = load_categories(tx, trip_id)?;
            after_canvas_read();
            let cards_by_id: HashMap<&str, &Card> = cards
                .iter()
                .map(|card| (card.id.as_str(), card))
                .collect();
            let schedule_days = load_schedule_days_with_cards(tx, trip_id, &cards_by_id)?;
            Ok(FullTripSnapshot {
                trip,
                cards,
                groups,
                categories,
                schedule_days,
            })
        })
    }

    #[cfg(test)]
    pub(crate) fn load_full_trip_snapshot_after_canvas_read<F>(
        &self,
        trip_id: &str,
        after_canvas_read: F,
    ) -> Result<FullTripSnapshot, VaultError>
    where
        F: FnOnce(),
    {
        self.load_full_trip_snapshot_with(trip_id, after_canvas_read)
    }

    #[cfg(test)]
    pub(super) fn get_trip_snapshot_after_canvas_read<F>(
        &self,
        trip_id: &str,
        after_canvas_read: F,
    ) -> Result<TripSnapshot, VaultError>
    where
        F: FnOnce(),
    {
        self.load_full_trip_snapshot_after_canvas_read(trip_id, after_canvas_read)
            .map(Into::into)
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

        self.with_tx(|tx, _effects| {
            update_trip_in_tx(
                tx,
                &input.id,
                &title,
                start_date.as_deref(),
                input.day_count,
                input.trim_mode,
            )
        })
    }

    pub fn patch_trip(&self, input: PatchTripInput) -> Result<Trip, VaultError> {
        if let Some(0) = input.day_count {
            return Err(VaultError::Validation("Trip must have at least 1 day".into()));
        }
        let validated_title = match input.title {
            Some(raw) => {
                let trimmed = raw.trim().to_string();
                if trimmed.is_empty() {
                    return Err(VaultError::Validation("Trip title cannot be empty".into()));
                }
                Some(trimmed)
            }
            None => None,
        };

        self.with_tx(|tx, _effects| {
            let existing: Option<(String, Option<String>)> = tx
                .query_row(
                    "SELECT title, start_date FROM trips WHERE id = ?1",
                    params![input.id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let (existing_title, existing_start_date) = existing
                .ok_or_else(|| VaultError::NotFound(format!("Trip {} not found", input.id)))?;

            let title = validated_title.unwrap_or(existing_title);
            let start_date = match input.start_date {
                Some(explicit) => explicit
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty()),
                None => existing_start_date,
            };

            update_trip_in_tx(
                tx,
                &input.id,
                &title,
                start_date.as_deref(),
                input.day_count,
                input.trim_mode,
            )
        })
    }

    pub fn delete_trip(&self, trip_id: &str) -> Result<(), VaultError> {
        self.with_tx(|tx, effects| {
            let deleted = tx.execute("DELETE FROM trips WHERE id = ?1", params![trip_id])?;
            if deleted == 0 {
                return Err(VaultError::NotFound(format!("Trip {trip_id} not found")));
            }
            effects.remove_trip_assets_dir(trip_id);
            Ok(())
        })
    }

    pub fn add_day(&self, trip_id: &str) -> Result<ScheduleDay, VaultError> {
        self.with_tx(|tx, _effects| {
            ensure_trip_exists(tx, trip_id)?;
            let next_sort_order: i64 = tx.query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM schedule_days WHERE trip_id = ?1",
                params![trip_id],
                |row| row.get(0),
            )?;
            let day = insert_schedule_day_with_all_day_section(tx, trip_id, next_sort_order)?;
            let now = Utc::now().to_rfc3339();
            tx.execute(
                "UPDATE trips SET updated_at = ?1 WHERE id = ?2",
                params![now, trip_id],
            )?;
            Ok(day)
        })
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

        let camera_zoom = canvas_bounds().zoom.clamp(input.camera_zoom);
        let now = Utc::now().to_rfc3339();

        self.with_tx(|tx, _effects| {
            let updated = tx.execute(
                "UPDATE trips
                 SET camera_x = ?1, camera_y = ?2, camera_zoom = ?3, camera_initialized = 1, updated_at = ?4
                 WHERE id = ?5",
                params![input.camera_x, input.camera_y, camera_zoom, now, input.trip_id],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!(
                    "Trip {} not found",
                    input.trip_id
                )));
            }

            fetch_trip_by_id(tx, &input.trip_id)
        })
    }
}

fn update_trip_in_tx(
    tx: &Connection,
    trip_id: &str,
    title: &str,
    start_date: Option<&str>,
    day_count: Option<usize>,
    trim_mode: Option<TrimDaysMode>,
) -> Result<Trip, VaultError> {
    let now = Utc::now().to_rfc3339();
    let updated_rows = tx.execute(
        "UPDATE trips SET title = ?1, start_date = ?2, updated_at = ?3 WHERE id = ?4",
        params![title, start_date, now, trip_id],
    )?;
    if updated_rows == 0 {
        return Err(VaultError::NotFound(format!("Trip {trip_id} not found")));
    }

    if let Some(target_days) = day_count {
        let current_days: usize = tx.query_row(
            "SELECT COUNT(*) FROM schedule_days WHERE trip_id = ?1",
            params![trip_id],
            |row| row.get::<_, i64>(0),
        )? as usize;

        if target_days > current_days {
            for sort_order in current_days..target_days {
                insert_schedule_day_with_all_day_section(tx, trip_id, sort_order as i64)?;
            }
        } else if target_days < current_days {
            let to_remove = current_days - target_days;

            let last_remaining_day_id: String = tx
                .query_row(
                    "SELECT id FROM schedule_days
                     WHERE trip_id = ?1
                     ORDER BY sort_order ASC
                     LIMIT 1 OFFSET ?2",
                    params![trip_id, (target_days - 1) as i64],
                    |row| row.get(0),
                )
                .map_err(|e| match e {
                    rusqlite::Error::QueryReturnedNoRows => {
                        VaultError::Validation("Trip must have at least 1 day".into())
                    }
                    other => VaultError::Db(other),
                })?;

            let mut entry_stmt = tx.prepare(
                "SELECT e.id
                 FROM schedule_entries e
                 JOIN sections s ON s.id = e.section_id
                 JOIN schedule_days d ON d.id = s.day_id
                 WHERE d.trip_id = ?1
                   AND d.id IN (
                       SELECT id FROM schedule_days
                       WHERE trip_id = ?1
                       ORDER BY sort_order DESC
                       LIMIT ?2
                   )
                 ORDER BY d.sort_order ASC, s.sort_order ASC, e.sort_order ASC",
            )?;
            let entry_ids_to_rescue: Vec<String> = entry_stmt
                .query_map(params![trip_id, to_remove as i64], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            drop(entry_stmt);

            if !entry_ids_to_rescue.is_empty() {
                match trim_mode {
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
                params![trip_id, to_remove as i64],
            )?;
        }
    }

    fetch_trip_by_id(tx, trip_id)
}

pub(super) fn ensure_trip_exists(conn: &Connection, trip_id: &str) -> Result<(), VaultError> {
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

fn fetch_trip_by_id(conn: &Connection, trip_id: &str) -> Result<Trip, VaultError> {
    conn.query_row(
        "SELECT t.id, t.title, t.start_date, t.camera_x, t.camera_y, t.camera_zoom,
                t.camera_initialized, COUNT(d.id) AS day_count, t.created_at, t.updated_at
         FROM trips t
         LEFT JOIN schedule_days d ON d.trip_id = t.id
         WHERE t.id = ?1
         GROUP BY t.id",
        params![trip_id],
        row_to_trip,
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => {
            VaultError::NotFound(format!("Trip {trip_id} not found"))
        }
        other => VaultError::Db(other),
    })
}

fn row_to_trip(row: &rusqlite::Row<'_>) -> rusqlite::Result<Trip> {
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
}
