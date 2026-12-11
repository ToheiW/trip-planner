use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use super::budget::validate_price_bounds;
use super::canvas::{card_display_title, fetch_card_row, normalize_optional_text};
use super::categories::ensure_category_in_trip;
use super::location::{location_from_columns, validate_optional_location, TravelMode};
use super::trips::ensure_trip_exists;
use super::types::{
    BatchAddScheduleEntriesResult, BatchScheduleEntryInput, BatchScheduleEntryKind, Card,
    CreateLinkedEntryInput, CreateStandaloneEntryInput, CreatedSectionSummary,
    DeleteSectionSummary, MoveScheduleEntryInput, MoveScheduleEntrySemanticInput,
    MoveScheduleEntrySemanticResult, PatchScheduleEntryInput, ResolvedScheduleEntry,
    ResolvedSectionResult, ScheduleDay, ScheduleDayTarget, ScheduleEntry, ScheduleSectionTarget,
    Section, SemanticMoveScheduleEntryTarget, UpdateScheduleEntryInput,
    UpdateScheduleEntryTravelModeInput, VaultError,
};
use super::VaultService;

const SCHEDULE_ENTRY_SELECT: &str = "
    SELECT e.id, e.section_id, e.card_id, e.title, e.notes,
           e.price_min_minor, e.price_max_minor, e.category_id,
           e.location_name, e.location_address, e.location_lat, e.location_lng,
           e.travel_mode_override, e.sort_order,
           c.id, c.trip_id, c.group_id, c.category_id, c.sort_order, c.title, c.notes, c.source_url,
           c.price_min_minor, c.price_max_minor,
           c.location_name, c.location_address, c.location_lat, c.location_lng,
           c.image_path, c.image_fit, c.pos_x, c.pos_y, c.width, c.image_height,
           c.created_at, c.updated_at
    FROM schedule_entries e
    LEFT JOIN cards c ON e.card_id = c.id
";

impl VaultService {
    pub fn get_trip_schedule_days(&self, trip_id: &str) -> Result<Vec<ScheduleDay>, VaultError> {
        self.with_read_tx(|tx| {
            ensure_trip_exists(tx, trip_id)?;
            load_schedule_days(tx, trip_id)
        })
    }

    pub fn reorder_days(&self, trip_id: &str, day_ids: &[String]) -> Result<(), VaultError> {
        self.with_tx(|tx, _effects| {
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

            Ok(())
        })
    }

    pub fn create_section(&self, day_id: &str, name: &str) -> Result<Section, VaultError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(VaultError::Validation("Section name cannot be empty".into()));
        }

        self.with_tx(|tx, _effects| {
            let day_exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM schedule_days WHERE id = ?1)",
                params![day_id],
                |row| row.get(0),
            )?;
            if !day_exists {
                return Err(VaultError::NotFound(format!("Schedule day {day_id} not found")));
            }

            create_section_in_tx(tx, day_id, trimmed)
        })
    }

    pub fn rename_section(&self, section_id: &str, name: &str) -> Result<Section, VaultError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(VaultError::Validation("Section name cannot be empty".into()));
        }

        self.with_tx(|tx, _effects| {
            let existing: Option<(String, bool, i64)> = tx
                .query_row(
                    "SELECT day_id, is_default_all_day, sort_order FROM sections WHERE id = ?1",
                    params![section_id],
                    |row| {
                        let is_default: i64 = row.get(1)?;
                        Ok((row.get(0)?, is_default != 0, row.get(2)?))
                    },
                )
                .optional()?;

            let (day_id, is_default_all_day, sort_order) = existing
                .ok_or_else(|| VaultError::NotFound(format!("Section {section_id} not found")))?;

            if is_default_all_day {
                return Err(VaultError::Validation(
                    "The default All-Day Section cannot be renamed".into(),
                ));
            }

            let duplicate: bool = tx.query_row(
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

            tx.execute(
                "UPDATE sections SET name = ?1 WHERE id = ?2",
                params![trimmed, section_id],
            )?;

            let entries = load_section_entries(tx, section_id)?;

            Ok(Section {
                id: section_id.to_string(),
                day_id,
                name: trimmed,
                is_default_all_day: false,
                sort_order,
                entries,
            })
        })
    }

    pub fn reorder_sections(&self, day_id: &str, section_ids: &[String]) -> Result<(), VaultError> {
        self.with_tx(|tx, _effects| reorder_sections_in_tx(tx, day_id, section_ids))
    }

    pub fn delete_section(&self, section_id: &str) -> Result<(), VaultError> {
        self.delete_section_with_summary(section_id).map(|_| ())
    }

    pub fn delete_section_with_summary(
        &self,
        section_id: &str,
    ) -> Result<DeleteSectionSummary, VaultError> {
        self.with_tx(|tx, _effects| {
            let existing: Option<(String, bool)> = tx
                .query_row(
                    "SELECT day_id, is_default_all_day FROM sections WHERE id = ?1",
                    params![section_id],
                    |row| {
                        let is_default: i64 = row.get(1)?;
                        Ok((row.get(0)?, is_default != 0))
                    },
                )
                .optional()?;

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

            let rescued_entry_count = entry_ids.len();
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

            Ok(DeleteSectionSummary {
                deleted_section_id: section_id.to_string(),
                day_id,
                all_day_section_id: all_day_id,
                rescued_entry_count,
            })
        })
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
        let price = validate_price_bounds(input.price_min_minor, input.price_max_minor)?;
        let (price_min_minor, price_max_minor) = price
            .map(|p| (Some(p.min_minor), Some(p.max_minor)))
            .unwrap_or((None, None));
        let category_id = normalize_optional_text(input.category_id);
        let location = validate_optional_location(input.location)?;
        let travel_mode_override = input.travel_mode_override;

        self.with_tx(|tx, _effects| {
            let (loc_name, loc_addr, loc_lat, loc_lng) = match location.as_ref() {
                Some(loc) => (
                    Some(loc.name.as_str()),
                    loc.address.as_deref(),
                    Some(loc.latitude),
                    Some(loc.longitude),
                ),
                None => (None, None, None, None),
            };
            let section_trip_id: Option<String> = tx
                .query_row(
                    "SELECT d.trip_id
                     FROM sections s
                     JOIN schedule_days d ON s.day_id = d.id
                     WHERE s.id = ?1",
                    params![input.section_id],
                    |row| row.get(0),
                )
                .optional()?;
            let section_trip_id = section_trip_id.ok_or_else(|| {
                VaultError::NotFound(format!("Section {} not found", input.section_id))
            })?;

            if let Some(ref cid) = category_id {
                ensure_category_in_trip(tx, cid, &section_trip_id)?;
            }

            let next_order: i64 = tx.query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM schedule_entries WHERE section_id = ?1",
                params![input.section_id],
                |row| row.get(0),
            )?;

            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO schedule_entries (
                    id, section_id, card_id, title, notes,
                    price_min_minor, price_max_minor, category_id,
                    location_name, location_address, location_lat, location_lng,
                    travel_mode_override, sort_order
                 ) VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    id,
                    input.section_id,
                    title,
                    notes,
                    price_min_minor,
                    price_max_minor,
                    category_id,
                    loc_name,
                    loc_addr,
                    loc_lat,
                    loc_lng,
                    travel_mode_override.map(|m| m.as_str()),
                    next_order
                ],
            )?;

            Ok(ScheduleEntry {
                id,
                section_id: input.section_id,
                card_id: None,
                title: Some(title),
                notes,
                price_min_minor,
                price_max_minor,
                category_id,
                location,
                travel_mode_override,
                sort_order: next_order,
                linked_card: None,
            })
        })
    }

    pub fn create_linked_entry(
        &self,
        input: CreateLinkedEntryInput,
    ) -> Result<ScheduleEntry, VaultError> {
        let notes = normalize_optional_text(input.notes);
        let price = validate_price_bounds(input.price_min_minor, input.price_max_minor)?;
        let (price_min_minor, price_max_minor) = price
            .map(|p| (Some(p.min_minor), Some(p.max_minor)))
            .unwrap_or((None, None));
        let travel_mode_override = input.travel_mode_override;

        self.with_tx(|tx, _effects| {
            let section_trip_id: Option<String> = tx
                .query_row(
                    "SELECT d.trip_id
                     FROM sections s
                     JOIN schedule_days d ON s.day_id = d.id
                     WHERE s.id = ?1",
                    params![input.section_id],
                    |row| row.get(0),
                )
                .optional()?;
            let section_trip_id = section_trip_id.ok_or_else(|| {
                VaultError::NotFound(format!("Section {} not found", input.section_id))
            })?;

            let card = fetch_card_row(tx, &input.card_id)?;

            if card.trip_id != section_trip_id {
                return Err(VaultError::Validation(
                    "Cannot link a Card to a Section in a different Trip".into(),
                ));
            }

            let next_order: i64 = tx.query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM schedule_entries WHERE section_id = ?1",
                params![input.section_id],
                |row| row.get(0),
            )?;

            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO schedule_entries (
                    id, section_id, card_id, title, notes,
                    price_min_minor, price_max_minor, category_id,
                    travel_mode_override, sort_order
                 ) VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6, NULL, ?7, ?8)",
                params![
                    id,
                    input.section_id,
                    input.card_id,
                    notes,
                    price_min_minor,
                    price_max_minor,
                    travel_mode_override.map(|m| m.as_str()),
                    next_order
                ],
            )?;

            Ok(ScheduleEntry {
                id,
                section_id: input.section_id,
                card_id: Some(input.card_id),
                title: None,
                notes,
                price_min_minor,
                price_max_minor,
                category_id: None,
                location: None,
                travel_mode_override,
                sort_order: next_order,
                linked_card: Some(card),
            })
        })
    }

    pub fn update_schedule_entry(
        &self,
        input: UpdateScheduleEntryInput,
    ) -> Result<ScheduleEntry, VaultError> {
        let notes = normalize_optional_text(input.notes);
        let validated_location = match input.location {
            Some(explicit) => Some(validate_optional_location(explicit)?),
            None => None,
        };

        self.with_tx(|tx, _effects| {
            let existing = fetch_schedule_entry_by_id(tx, &input.id)?;
            let trip_id: String = tx.query_row(
                "SELECT d.trip_id
                 FROM sections s
                 JOIN schedule_days d ON s.day_id = d.id
                 WHERE s.id = ?1",
                params![existing.section_id],
                |row| row.get(0),
            )?;

            let raw_min = match input.price_min_minor {
                Some(explicit) => explicit,
                None => existing.price_min_minor,
            };
            let raw_max = match input.price_max_minor {
                Some(explicit) => explicit,
                None => existing.price_max_minor,
            };
            let price = validate_price_bounds(raw_min, raw_max)?;
            let (price_min_minor, price_max_minor) = price
                .map(|p| (Some(p.min_minor), Some(p.max_minor)))
                .unwrap_or((None, None));
            let travel_mode_override = match input.travel_mode_override {
                Some(explicit) => explicit,
                None => existing.travel_mode_override,
            };

            if existing.card_id.is_some() {
                if input.category_id.is_some() {
                    return Err(VaultError::Validation(
                        "Cannot set category on a Card-linked Schedule Entry; update the linked Card instead"
                            .into(),
                    ));
                }
                if validated_location.is_some() {
                    return Err(VaultError::Validation(
                        "Cannot set location on a Card-linked Schedule Entry; update the linked Card instead"
                            .into(),
                    ));
                }
                tx.execute(
                    "UPDATE schedule_entries
                     SET notes = ?1, price_min_minor = ?2, price_max_minor = ?3,
                         travel_mode_override = ?4
                     WHERE id = ?5",
                    params![
                        notes,
                        price_min_minor,
                        price_max_minor,
                        travel_mode_override.map(|m| m.as_str()),
                        input.id
                    ],
                )?;
            } else {
                let title = input.title.unwrap_or_default().trim().to_string();
                if title.is_empty() {
                    return Err(VaultError::Validation(
                        "Schedule Entry title cannot be empty".into(),
                    ));
                }
                let category_id = match input.category_id {
                    Some(explicit) => {
                        let normalized = normalize_optional_text(explicit);
                        if let Some(ref cid) = normalized {
                            ensure_category_in_trip(tx, cid, &trip_id)?;
                        }
                        normalized
                    }
                    None => existing.category_id,
                };
                let next_location = match validated_location {
                    Some(explicit) => explicit,
                    None => existing.location,
                };
                let (loc_name, loc_addr, loc_lat, loc_lng) = match next_location.as_ref() {
                    Some(loc) => (
                        Some(loc.name.as_str()),
                        loc.address.as_deref(),
                        Some(loc.latitude),
                        Some(loc.longitude),
                    ),
                    None => (None, None, None, None),
                };
                tx.execute(
                    "UPDATE schedule_entries
                     SET title = ?1, notes = ?2, price_min_minor = ?3, price_max_minor = ?4,
                         category_id = ?5, location_name = ?6, location_address = ?7,
                         location_lat = ?8, location_lng = ?9, travel_mode_override = ?10
                     WHERE id = ?11",
                    params![
                        title,
                        notes,
                        price_min_minor,
                        price_max_minor,
                        category_id,
                        loc_name,
                        loc_addr,
                        loc_lat,
                        loc_lng,
                        travel_mode_override.map(|m| m.as_str()),
                        input.id
                    ],
                )?;
            }

            fetch_schedule_entry_by_id(tx, &input.id)
        })
    }

    pub fn update_schedule_entry_travel_mode(
        &self,
        input: UpdateScheduleEntryTravelModeInput,
    ) -> Result<ScheduleEntry, VaultError> {
        self.with_tx(|tx, _effects| {
            let updated = tx.execute(
                "UPDATE schedule_entries
                 SET travel_mode_override = ?1
                 WHERE id = ?2",
                params![
                    input.travel_mode_override.map(|m| m.as_str()),
                    input.entry_id
                ],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!(
                    "Schedule Entry {} not found",
                    input.entry_id
                )));
            }
            fetch_schedule_entry_by_id(tx, &input.entry_id)
        })
    }

    pub fn delete_schedule_entry(&self, entry_id: &str) -> Result<(), VaultError> {
        self.with_tx(|tx, _effects| {
            let section_id: Option<String> = tx
                .query_row(
                    "SELECT section_id FROM schedule_entries WHERE id = ?1",
                    params![entry_id],
                    |row| row.get(0),
                )
                .optional()?;

            let section_id = section_id.ok_or_else(|| {
                VaultError::NotFound(format!("Schedule Entry {entry_id} not found"))
            })?;

            tx.execute(
                "DELETE FROM schedule_entries WHERE id = ?1",
                params![entry_id],
            )?;
            reindex_section_entries(tx, &section_id)?;
            Ok(())
        })
    }

    pub fn move_schedule_entry(&self, input: MoveScheduleEntryInput) -> Result<(), VaultError> {
        self.with_tx(|tx, _effects| {
            let source_section_id: Option<String> = tx
                .query_row(
                    "SELECT section_id FROM schedule_entries WHERE id = ?1",
                    params![input.entry_id],
                    |row| row.get(0),
                )
                .optional()?;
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

            move_schedule_entry_in_tx(
                tx,
                &input.entry_id,
                &source_section_id,
                &input.target_section_id,
                Some(input.target_index),
            )
        })
    }

    pub fn add_schedule_entries_batch(
        &self,
        items: Vec<BatchScheduleEntryInput>,
    ) -> Result<BatchAddScheduleEntriesResult, VaultError> {
        if items.is_empty() {
            return Err(VaultError::Validation(
                "entries must contain at least one Schedule Entry".into(),
            ));
        }

        self.with_tx(|tx, _effects| {
            let mut entries = Vec::with_capacity(items.len());
            let mut created_sections = Vec::new();

            for item in items {
                let (resolved_target, created_section) =
                    resolve_or_create_section_in_tx(tx, &item.target)?;
                if let Some(created) = created_section {
                    created_sections.push(created);
                }

                let notes = normalize_optional_text(item.notes);
                let price = validate_price_bounds(item.price_min_minor, item.price_max_minor)?;
                let (price_min_minor, price_max_minor) = price
                    .map(|p| (Some(p.min_minor), Some(p.max_minor)))
                    .unwrap_or((None, None));
                let next_order: i64 = tx.query_row(
                    "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM schedule_entries WHERE section_id = ?1",
                    params![resolved_target.section_id],
                    |row| row.get(0),
                )?;

                let entry_id = Uuid::new_v4().to_string();
                let travel_mode_override = item.travel_mode_override;
                let entry = match item.kind {
                    BatchScheduleEntryKind::Standalone { title } => {
                        let trimmed = title.trim().to_string();
                        if trimmed.is_empty() {
                            return Err(VaultError::Validation(
                                "Schedule Entry title cannot be empty".into(),
                            ));
                        }
                        let category_id = normalize_optional_text(item.category_id);
                        if let Some(ref cid) = category_id {
                            ensure_category_in_trip(tx, cid, &resolved_target.trip_id)?;
                        }
                        let location = validate_optional_location(item.location)?;
                        let (loc_name, loc_addr, loc_lat, loc_lng) = match location.as_ref() {
                            Some(loc) => (
                                Some(loc.name.as_str()),
                                loc.address.as_deref(),
                                Some(loc.latitude),
                                Some(loc.longitude),
                            ),
                            None => (None, None, None, None),
                        };
                        tx.execute(
                            "INSERT INTO schedule_entries (
                                id, section_id, card_id, title, notes,
                                price_min_minor, price_max_minor, category_id,
                                location_name, location_address, location_lat, location_lng,
                                travel_mode_override, sort_order
                             ) VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                            params![
                                entry_id,
                                resolved_target.section_id,
                                trimmed,
                                notes,
                                price_min_minor,
                                price_max_minor,
                                category_id,
                                loc_name,
                                loc_addr,
                                loc_lat,
                                loc_lng,
                                travel_mode_override.map(|m| m.as_str()),
                                next_order
                            ],
                        )?;
                        ScheduleEntry {
                            id: entry_id,
                            section_id: resolved_target.section_id.clone(),
                            card_id: None,
                            title: Some(trimmed),
                            notes,
                            price_min_minor,
                            price_max_minor,
                            category_id,
                            location,
                            travel_mode_override,
                            sort_order: next_order,
                            linked_card: None,
                        }
                    }
                    BatchScheduleEntryKind::Linked { card_id } => {
                        if item.category_id.is_some() {
                            return Err(VaultError::Validation(
                                "Cannot set category on a Card-linked Schedule Entry; update the linked Card instead"
                                    .into(),
                            ));
                        }
                        if item.location.is_some() {
                            return Err(VaultError::Validation(
                                "Cannot set location on a Card-linked Schedule Entry; update the linked Card instead"
                                    .into(),
                            ));
                        }
                        let card = fetch_card_row(tx, &card_id)?;
                        if card.trip_id != resolved_target.trip_id {
                            return Err(VaultError::Validation(
                                "Cannot link a Card to a Section in a different Trip".into(),
                            ));
                        }
                        tx.execute(
                            "INSERT INTO schedule_entries (
                                id, section_id, card_id, title, notes,
                                price_min_minor, price_max_minor, category_id,
                                travel_mode_override, sort_order
                             ) VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6, NULL, ?7, ?8)",
                            params![
                                entry_id,
                                resolved_target.section_id,
                                card_id,
                                notes,
                                price_min_minor,
                                price_max_minor,
                                travel_mode_override.map(|m| m.as_str()),
                                next_order
                            ],
                        )?;
                        ScheduleEntry {
                            id: entry_id,
                            section_id: resolved_target.section_id.clone(),
                            card_id: Some(card_id),
                            title: None,
                            notes,
                            price_min_minor,
                            price_max_minor,
                            category_id: None,
                            location: None,
                            travel_mode_override,
                            sort_order: next_order,
                            linked_card: Some(card),
                        }
                    }
                };

                entries.push(ResolvedScheduleEntry {
                    entry,
                    day_id: resolved_target.day_id,
                    day_number: resolved_target.day_number,
                    section_name: resolved_target.section_name,
                });
            }

            Ok(BatchAddScheduleEntriesResult {
                entries,
                created_sections,
            })
        })
    }

    pub fn patch_schedule_entry(
        &self,
        input: PatchScheduleEntryInput,
    ) -> Result<ResolvedScheduleEntry, VaultError> {
        let validated_location = match input.location {
            Some(explicit) => Some(validate_optional_location(explicit)?),
            None => None,
        };

        self.with_tx(|tx, _effects| {
            let existing = fetch_schedule_entry_by_id(tx, &input.id)?;
            let trip_id: String = tx.query_row(
                "SELECT d.trip_id
                 FROM sections s
                 JOIN schedule_days d ON s.day_id = d.id
                 WHERE s.id = ?1",
                params![existing.section_id],
                |row| row.get(0),
            )?;

            let next_notes = match input.notes {
                Some(explicit) => normalize_optional_text(explicit),
                None => existing.notes.clone(),
            };

            let raw_min = match input.price_min_minor {
                Some(explicit) => explicit,
                None => existing.price_min_minor,
            };
            let raw_max = match input.price_max_minor {
                Some(explicit) => explicit,
                None => existing.price_max_minor,
            };
            let price = validate_price_bounds(raw_min, raw_max)?;
            let (price_min_minor, price_max_minor) = price
                .map(|p| (Some(p.min_minor), Some(p.max_minor)))
                .unwrap_or((None, None));
            let travel_mode_override = match input.travel_mode_override {
                Some(explicit) => explicit,
                None => existing.travel_mode_override,
            };

            if existing.card_id.is_some() {
                if input.title.is_some() {
                    return Err(VaultError::Validation(
                        "Cannot set title on a Card-linked Schedule Entry; update the linked Card instead"
                            .into(),
                    ));
                }
                if input.category_id.is_some() {
                    return Err(VaultError::Validation(
                        "Cannot set category on a Card-linked Schedule Entry; update the linked Card instead"
                            .into(),
                    ));
                }
                if validated_location.is_some() {
                    return Err(VaultError::Validation(
                        "Cannot set location on a Card-linked Schedule Entry; update the linked Card instead"
                            .into(),
                    ));
                }
                tx.execute(
                    "UPDATE schedule_entries
                     SET notes = ?1, price_min_minor = ?2, price_max_minor = ?3,
                         travel_mode_override = ?4
                     WHERE id = ?5",
                    params![
                        next_notes,
                        price_min_minor,
                        price_max_minor,
                        travel_mode_override.map(|m| m.as_str()),
                        input.id
                    ],
                )?;
            } else {
                let next_title = match input.title {
                    Some(raw) => {
                        let trimmed = raw.trim().to_string();
                        if trimmed.is_empty() {
                            return Err(VaultError::Validation(
                                "Schedule Entry title cannot be empty".into(),
                            ));
                        }
                        trimmed
                    }
                    None => existing.title.clone().unwrap_or_default(),
                };
                let category_id = match input.category_id {
                    Some(explicit) => {
                        let normalized = normalize_optional_text(explicit);
                        if let Some(ref cid) = normalized {
                            ensure_category_in_trip(tx, cid, &trip_id)?;
                        }
                        normalized
                    }
                    None => existing.category_id,
                };
                let next_location = match validated_location {
                    Some(explicit) => explicit,
                    None => existing.location,
                };
                let (loc_name, loc_addr, loc_lat, loc_lng) = match next_location.as_ref() {
                    Some(loc) => (
                        Some(loc.name.as_str()),
                        loc.address.as_deref(),
                        Some(loc.latitude),
                        Some(loc.longitude),
                    ),
                    None => (None, None, None, None),
                };
                tx.execute(
                    "UPDATE schedule_entries
                     SET title = ?1, notes = ?2, price_min_minor = ?3, price_max_minor = ?4,
                         category_id = ?5, location_name = ?6, location_address = ?7,
                         location_lat = ?8, location_lng = ?9, travel_mode_override = ?10
                     WHERE id = ?11",
                    params![
                        next_title,
                        next_notes,
                        price_min_minor,
                        price_max_minor,
                        category_id,
                        loc_name,
                        loc_addr,
                        loc_lat,
                        loc_lng,
                        travel_mode_override.map(|m| m.as_str()),
                        input.id
                    ],
                )?;
            }

            let updated = fetch_schedule_entry_by_id(tx, &input.id)?;
            resolve_entry_context_in_tx(tx, updated)
        })
    }

    pub fn move_schedule_entry_semantic(
        &self,
        input: MoveScheduleEntrySemanticInput,
    ) -> Result<MoveScheduleEntrySemanticResult, VaultError> {
        self.with_tx(|tx, _effects| {
            let source_row: Option<(String, String)> = tx
                .query_row(
                    "SELECT e.section_id, d.trip_id
                     FROM schedule_entries e
                     JOIN sections s ON e.section_id = s.id
                     JOIN schedule_days d ON s.day_id = d.id
                     WHERE e.id = ?1",
                    params![input.entry_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let (source_section_id, entry_trip_id) = source_row.ok_or_else(|| {
                VaultError::NotFound(format!("Schedule Entry {} not found", input.entry_id))
            })?;

            if let Some(expected_trip_id) = input.expected_trip_id.as_deref() {
                if expected_trip_id != entry_trip_id {
                    return Err(VaultError::Validation(format!(
                        "Schedule Entry {} belongs to a different Trip",
                        input.entry_id
                    )));
                }
            }

            let section_target = match input.target {
                SemanticMoveScheduleEntryTarget::SectionId(section_id) => {
                    ScheduleSectionTarget::SectionId {
                        section_id,
                        expected_trip_id: Some(entry_trip_id.clone()),
                    }
                }
                SemanticMoveScheduleEntryTarget::DaySection {
                    day_number,
                    section_name,
                } => ScheduleSectionTarget::DaySection {
                    trip_id: entry_trip_id.clone(),
                    day_number,
                    section_name,
                },
            };

            let (resolved_target, created_section) =
                resolve_or_create_section_in_tx(tx, &section_target)?;

            move_schedule_entry_in_tx(
                tx,
                &input.entry_id,
                &source_section_id,
                &resolved_target.section_id,
                input.target_index,
            )?;

            let moved = fetch_schedule_entry_by_id(tx, &input.entry_id)?;
            Ok(MoveScheduleEntrySemanticResult {
                entry: ResolvedScheduleEntry {
                    entry: moved,
                    day_id: resolved_target.day_id,
                    day_number: resolved_target.day_number,
                    section_name: resolved_target.section_name,
                },
                section_created: created_section.is_some(),
            })
        })
    }

    pub fn create_section_for_day(
        &self,
        target: ScheduleDayTarget,
        name: &str,
    ) -> Result<ResolvedSectionResult, VaultError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(VaultError::Validation("Section name cannot be empty".into()));
        }

        self.with_tx(|tx, _effects| {
            let (day_id, day_number) = resolve_day_target_in_tx(tx, &target)?;
            let section = create_section_in_tx(tx, &day_id, trimmed)?;
            Ok(ResolvedSectionResult {
                section,
                day_number,
            })
        })
    }

    pub fn reorder_sections_for_day(
        &self,
        target: ScheduleDayTarget,
        section_ids: &[String],
    ) -> Result<(String, usize, Vec<Section>), VaultError> {
        self.with_tx(|tx, _effects| {
            let (day_id, day_number) = resolve_day_target_in_tx(tx, &target)?;
            reorder_sections_in_tx(tx, &day_id, section_ids)?;

            let mut updated_stmt = tx.prepare(
                "SELECT id, name, is_default_all_day, sort_order
                 FROM sections
                 WHERE day_id = ?1
                 ORDER BY sort_order ASC",
            )?;
            let sec_rows: Vec<(String, String, bool, i64)> = updated_stmt
                .query_map(params![day_id], |row| {
                    let is_default: i64 = row.get(2)?;
                    Ok((row.get(0)?, row.get(1)?, is_default != 0, row.get(3)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            drop(updated_stmt);

            let mut sections = Vec::with_capacity(sec_rows.len());
            for (sec_id, name, is_default_all_day, sort_order) in sec_rows {
                let entries = load_section_entries(tx, &sec_id)?;
                sections.push(Section {
                    id: sec_id,
                    day_id: day_id.clone(),
                    name,
                    is_default_all_day,
                    sort_order,
                    entries,
                });
            }

            Ok((day_id, day_number, sections))
        })
    }
}

pub fn schedule_entry_display_title(entry: &ScheduleEntry) -> &str {
    match entry.linked_card.as_ref() {
        Some(card) => card_display_title(card),
        None => entry
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Untitled"),
    }
}

fn create_section_in_tx(
    tx: &Connection,
    day_id: &str,
    trimmed_name: String,
) -> Result<Section, VaultError> {
    let mut stmt = tx.prepare(
        "SELECT name, sort_order FROM sections WHERE day_id = ?1 ORDER BY sort_order ASC",
    )?;
    let existing: Vec<(String, i64)> = stmt
        .query_map(params![day_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let lowered = trimmed_name.to_lowercase();
    if existing
        .iter()
        .any(|(existing_name, _)| existing_name.to_lowercase() == lowered)
    {
        return Err(VaultError::Validation(format!(
            "Section \"{trimmed_name}\" already exists on this day"
        )));
    }

    let next_order = existing
        .iter()
        .map(|(_, order)| *order)
        .max()
        .unwrap_or(-1)
        + 1;
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO sections (id, day_id, name, is_default_all_day, sort_order)
         VALUES (?1, ?2, ?3, 0, ?4)",
        params![id, day_id, trimmed_name, next_order],
    )?;

    Ok(Section {
        id,
        day_id: day_id.to_string(),
        name: trimmed_name,
        is_default_all_day: false,
        sort_order: next_order,
        entries: Vec::new(),
    })
}

fn reorder_sections_in_tx(
    tx: &Connection,
    day_id: &str,
    section_ids: &[String],
) -> Result<(), VaultError> {
    let mut stmt = tx.prepare(
        "SELECT id, is_default_all_day FROM sections WHERE day_id = ?1 ORDER BY sort_order ASC",
    )?;
    let existing: Vec<(String, bool)> = stmt
        .query_map(params![day_id], |row| {
            let is_default: i64 = row.get(1)?;
            Ok((row.get::<_, String>(0)?, is_default != 0))
        })?
        .collect::<Result<Vec<_>, _>>()?;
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

    Ok(())
}

fn move_schedule_entry_in_tx(
    tx: &Connection,
    entry_id: &str,
    source_section_id: &str,
    target_section_id: &str,
    target_index: Option<usize>,
) -> Result<(), VaultError> {
    if source_section_id == target_section_id {
        let mut stmt = tx.prepare(
            "SELECT id FROM schedule_entries WHERE section_id = ?1 ORDER BY sort_order ASC",
        )?;
        let mut ids: Vec<String> = stmt
            .query_map(params![source_section_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        ids.retain(|id| id != entry_id);
        let insert_at = target_index.unwrap_or(ids.len()).min(ids.len());
        ids.insert(insert_at, entry_id.to_string());

        for (idx, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE schedule_entries SET sort_order = ?1 WHERE id = ?2",
                params![idx as i64, id],
            )?;
        }
    } else {
        tx.execute(
            "UPDATE schedule_entries SET section_id = ?1 WHERE id = ?2",
            params![target_section_id, entry_id],
        )?;
        reindex_section_entries(tx, source_section_id)?;

        let mut stmt = tx.prepare(
            "SELECT id FROM schedule_entries
             WHERE section_id = ?1 AND id != ?2
             ORDER BY sort_order ASC",
        )?;
        let mut target_ids: Vec<String> = stmt
            .query_map(params![target_section_id, entry_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        let insert_at = target_index.unwrap_or(target_ids.len()).min(target_ids.len());
        target_ids.insert(insert_at, entry_id.to_string());

        for (idx, id) in target_ids.iter().enumerate() {
            tx.execute(
                "UPDATE schedule_entries SET sort_order = ?1 WHERE id = ?2",
                params![idx as i64, id],
            )?;
        }
    }

    Ok(())
}

fn resolve_day_target_in_tx(
    conn: &Connection,
    target: &ScheduleDayTarget,
) -> Result<(String, usize), VaultError> {
    match target {
        ScheduleDayTarget::DayId(day_id) => {
            let trip_id: Option<String> = conn
                .query_row(
                    "SELECT trip_id FROM schedule_days WHERE id = ?1",
                    params![day_id],
                    |row| row.get(0),
                )
                .optional()?;
            let trip_id = trip_id
                .ok_or_else(|| VaultError::NotFound(format!("Schedule day {day_id} not found")))?;
            let day_ids = load_ordered_day_ids(conn, &trip_id)?;
            let day_number = day_ids
                .iter()
                .position(|id| id == day_id)
                .map(|idx| idx + 1)
                .ok_or_else(|| VaultError::Internal(format!("Day {day_id} missing from Trip")))?;
            Ok((day_id.clone(), day_number))
        }
        ScheduleDayTarget::TripDay {
            trip_id,
            day_number,
        } => {
            let day_ids = load_ordered_day_ids(conn, trip_id)?;
            if *day_number == 0 || *day_number > day_ids.len() {
                return Err(VaultError::Validation(format!(
                    "day_number must be between 1 and {} (got {day_number})",
                    day_ids.len()
                )));
            }
            Ok((day_ids[*day_number - 1].clone(), *day_number))
        }
    }
}

fn resolve_entry_context_in_tx(
    conn: &Connection,
    entry: ScheduleEntry,
) -> Result<ResolvedScheduleEntry, VaultError> {
    let (resolved, _) = resolve_or_create_section_in_tx(
        conn,
        &ScheduleSectionTarget::SectionId {
            section_id: entry.section_id.clone(),
            expected_trip_id: None,
        },
    )?;
    Ok(ResolvedScheduleEntry {
        entry,
        day_id: resolved.day_id,
        day_number: resolved.day_number,
        section_name: resolved.section_name,
    })
}

struct ResolvedSectionTarget {
    section_id: String,
    day_id: String,
    day_number: usize,
    trip_id: String,
    section_name: String,
}

fn load_ordered_day_ids(conn: &Connection, trip_id: &str) -> Result<Vec<String>, VaultError> {
    ensure_trip_exists(conn, trip_id)?;
    let mut stmt = conn.prepare(
        "SELECT id FROM schedule_days WHERE trip_id = ?1 ORDER BY sort_order ASC",
    )?;
    let ids = stmt
        .query_map(params![trip_id], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    Ok(ids)
}

fn resolve_or_create_section_in_tx(
    conn: &Connection,
    target: &ScheduleSectionTarget,
) -> Result<(ResolvedSectionTarget, Option<CreatedSectionSummary>), VaultError> {
    match target {
        ScheduleSectionTarget::SectionId {
            section_id,
            expected_trip_id,
        } => {
            let row: Option<(String, String, String, String)> = conn
                .query_row(
                    "SELECT s.id, s.day_id, s.name, d.trip_id
                     FROM sections s
                     JOIN schedule_days d ON s.day_id = d.id
                     WHERE s.id = ?1",
                    params![section_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()?;
            let (id, day_id, name, trip_id) = row
                .ok_or_else(|| VaultError::NotFound(format!("Section {section_id} not found")))?;

            if let Some(expected) = expected_trip_id {
                if expected != &trip_id {
                    return Err(VaultError::Validation(format!(
                        "Section {section_id} belongs to a different Trip"
                    )));
                }
            }

            let day_ids = load_ordered_day_ids(conn, &trip_id)?;
            let day_number = day_ids
                .iter()
                .position(|candidate| candidate == &day_id)
                .map(|idx| idx + 1)
                .ok_or_else(|| VaultError::Internal(format!("Day {day_id} missing from Trip")))?;

            Ok((
                ResolvedSectionTarget {
                    section_id: id,
                    day_id,
                    day_number,
                    trip_id,
                    section_name: name,
                },
                None,
            ))
        }
        ScheduleSectionTarget::DaySection {
            trip_id,
            day_number,
            section_name,
        } => {
            let day_ids = load_ordered_day_ids(conn, trip_id)?;
            if *day_number == 0 || *day_number > day_ids.len() {
                return Err(VaultError::Validation(format!(
                    "day_number must be between 1 and {} (got {day_number})",
                    day_ids.len()
                )));
            }
            let day_id = day_ids[*day_number - 1].clone();

            let mut stmt = conn.prepare(
                "SELECT id, name, is_default_all_day, sort_order
                 FROM sections
                 WHERE day_id = ?1
                 ORDER BY sort_order ASC",
            )?;
            let existing: Vec<(String, String, bool, i64)> = stmt
                .query_map(params![day_id], |row| {
                    let is_default: i64 = row.get(2)?;
                    Ok((row.get(0)?, row.get(1)?, is_default != 0, row.get(3)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            match section_name {
                None => {
                    let (sec_id, sec_name, _, _) = existing
                        .into_iter()
                        .find(|(_, _, is_default, _)| *is_default)
                        .ok_or_else(|| {
                            VaultError::Internal(format!(
                                "Default All-Day Section missing on day {day_id}"
                            ))
                        })?;
                    Ok((
                        ResolvedSectionTarget {
                            section_id: sec_id,
                            day_id,
                            day_number: *day_number,
                            trip_id: trip_id.clone(),
                            section_name: sec_name,
                        },
                        None,
                    ))
                }
                Some(raw_name) => {
                    let trimmed = raw_name.trim();
                    if trimmed.is_empty() {
                        return Err(VaultError::Validation(
                            "Section name cannot be empty".into(),
                        ));
                    }
                    let lowered = trimmed.to_lowercase();
                    if let Some((sec_id, sec_name, _, _)) = existing
                        .iter()
                        .find(|(_, name, _, _)| name.to_lowercase() == lowered)
                    {
                        return Ok((
                            ResolvedSectionTarget {
                                section_id: sec_id.clone(),
                                day_id,
                                day_number: *day_number,
                                trip_id: trip_id.clone(),
                                section_name: sec_name.clone(),
                            },
                            None,
                        ));
                    }

                    let next_order = existing
                        .iter()
                        .map(|(_, _, _, order)| *order)
                        .max()
                        .unwrap_or(-1)
                        + 1;
                    let new_section_id = Uuid::new_v4().to_string();
                    conn.execute(
                        "INSERT INTO sections (id, day_id, name, is_default_all_day, sort_order)
                         VALUES (?1, ?2, ?3, 0, ?4)",
                        params![new_section_id, day_id, trimmed, next_order],
                    )?;

                    let created = CreatedSectionSummary {
                        id: new_section_id.clone(),
                        day_id: day_id.clone(),
                        day_number: *day_number,
                        name: trimmed.to_string(),
                    };
                    Ok((
                        ResolvedSectionTarget {
                            section_id: new_section_id,
                            day_id,
                            day_number: *day_number,
                            trip_id: trip_id.clone(),
                            section_name: trimmed.to_string(),
                        },
                        Some(created),
                    ))
                }
            }
        }
    }
}

pub(super) fn reindex_section_entries(
    conn: &Connection,
    section_id: &str,
) -> Result<(), VaultError> {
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

pub(super) fn load_schedule_days(
    conn: &Connection,
    trip_id: &str,
) -> Result<Vec<ScheduleDay>, VaultError> {
    load_schedule_days_inner(conn, trip_id, None)
}

pub(super) fn load_schedule_days_with_cards(
    conn: &Connection,
    trip_id: &str,
    cards_by_id: &HashMap<&str, &Card>,
) -> Result<Vec<ScheduleDay>, VaultError> {
    load_schedule_days_inner(conn, trip_id, Some(cards_by_id))
}

fn load_schedule_days_inner(
    conn: &Connection,
    trip_id: &str,
    cards_by_id: Option<&HashMap<&str, &Card>>,
) -> Result<Vec<ScheduleDay>, VaultError> {
    let select_clause = if cards_by_id.is_some() {
        "SELECT e.id, e.section_id, e.card_id, e.title, e.notes,
                e.price_min_minor, e.price_max_minor, e.category_id,
                e.location_name, e.location_address, e.location_lat, e.location_lng,
                e.travel_mode_override, e.sort_order
         FROM schedule_entries e"
    } else {
        SCHEDULE_ENTRY_SELECT
    };
    let entries_sql = format!(
        "{select_clause}
         JOIN sections s ON e.section_id = s.id
         JOIN schedule_days d ON s.day_id = d.id
         WHERE d.trip_id = ?1
         ORDER BY d.sort_order ASC, s.sort_order ASC, e.sort_order ASC"
    );

    let mut entry_stmt = conn.prepare(&entries_sql)?;
    let entry_rows = entry_stmt.query_map(params![trip_id], |row| match cards_by_id {
        Some(cards) => {
            let card_id: Option<String> = row.get(2)?;
            let linked_card = card_id
                .as_deref()
                .and_then(|id| cards.get(id).copied().cloned());
            let location =
                location_from_columns(row.get(8)?, row.get(9)?, row.get(10)?, row.get(11)?);
            let raw_mode: Option<String> = row.get(12)?;
            let travel_mode_override = raw_mode
                .as_deref()
                .and_then(|m| TravelMode::parse_str(m).ok());
            Ok(ScheduleEntry {
                id: row.get(0)?,
                section_id: row.get(1)?,
                card_id,
                title: row.get(3)?,
                notes: row.get(4)?,
                price_min_minor: row.get(5)?,
                price_max_minor: row.get(6)?,
                category_id: row.get(7)?,
                location,
                travel_mode_override,
                sort_order: row.get(13)?,
                linked_card,
            })
        }
        None => row_to_schedule_entry(row),
    })?;
    let mut entries_by_section: HashMap<String, Vec<ScheduleEntry>> = HashMap::new();
    for entry_res in entry_rows {
        let entry = entry_res?;
        entries_by_section
            .entry(entry.section_id.clone())
            .or_default()
            .push(entry);
    }

    assemble_schedule_days(conn, trip_id, entries_by_section)
}

fn assemble_schedule_days(
    conn: &Connection,
    trip_id: &str,
    mut entries_by_section: HashMap<String, Vec<ScheduleEntry>>,
) -> Result<Vec<ScheduleDay>, VaultError> {
    let mut sec_stmt = conn.prepare(
        "SELECT s.id, s.day_id, s.name, s.is_default_all_day, s.sort_order
         FROM sections s
         JOIN schedule_days d ON s.day_id = d.id
         WHERE d.trip_id = ?1
         ORDER BY d.sort_order ASC, s.sort_order ASC",
    )?;
    let sec_rows = sec_stmt.query_map(params![trip_id], |row| {
        let is_default: i64 = row.get(3)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            is_default != 0,
            row.get::<_, i64>(4)?,
        ))
    })?;
    let mut sections_by_day: HashMap<String, Vec<Section>> = HashMap::new();
    for sec_res in sec_rows {
        let (sec_id, day_id, name, is_default_all_day, sort_order) = sec_res?;
        let entries = entries_by_section.remove(&sec_id).unwrap_or_default();
        sections_by_day
            .entry(day_id.clone())
            .or_default()
            .push(Section {
                id: sec_id,
                day_id,
                name,
                is_default_all_day,
                sort_order,
                entries,
            });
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

    let mut days = Vec::new();
    for day_res in day_rows {
        let (id, trip_id, sort_order) = day_res?;
        let sections = sections_by_day.remove(&id).unwrap_or_default();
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
    let location = location_from_columns(row.get(8)?, row.get(9)?, row.get(10)?, row.get(11)?);
    let raw_mode: Option<String> = row.get(12)?;
    let travel_mode_override = raw_mode
        .as_deref()
        .and_then(|m| TravelMode::parse_str(m).ok());
    let linked_card_id: Option<String> = row.get(14)?;
    let linked_card = match linked_card_id {
        Some(id) => {
            let card_location =
                location_from_columns(row.get(24)?, row.get(25)?, row.get(26)?, row.get(27)?);
            Some(Card {
                id,
                trip_id: row.get(15)?,
                group_id: row.get(16)?,
                category_id: row.get(17)?,
                sort_order: row.get(18)?,
                title: row.get(19)?,
                notes: row.get(20)?,
                source_url: row.get(21)?,
                price_min_minor: row.get(22)?,
                price_max_minor: row.get(23)?,
                location: card_location,
                image_path: row.get(28)?,
                image_fit: row.get(29)?,
                pos_x: row.get(30)?,
                pos_y: row.get(31)?,
                width: row.get(32)?,
                image_height: row.get(33)?,
                created_at: row.get(34)?,
                updated_at: row.get(35)?,
            })
        }
        None => None,
    };

    Ok(ScheduleEntry {
        id: row.get(0)?,
        section_id: row.get(1)?,
        card_id: row.get(2)?,
        title: row.get(3)?,
        notes: row.get(4)?,
        price_min_minor: row.get(5)?,
        price_max_minor: row.get(6)?,
        category_id: row.get(7)?,
        location,
        travel_mode_override,
        sort_order: row.get(13)?,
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

fn load_section_entries(
    conn: &Connection,
    section_id: &str,
) -> Result<Vec<ScheduleEntry>, VaultError> {
    let sql = format!("{SCHEDULE_ENTRY_SELECT} WHERE e.section_id = ?1 ORDER BY e.sort_order ASC");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![section_id], row_to_schedule_entry)?;
    let mut entries = Vec::new();
    for entry in rows {
        entries.push(entry?);
    }
    Ok(entries)
}

pub(super) fn insert_schedule_day_with_all_day_section(
    conn: &Connection,
    trip_id: &str,
    sort_order: i64,
) -> Result<ScheduleDay, VaultError> {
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
    Ok(ScheduleDay {
        id: day_id.clone(),
        trip_id: trip_id.to_string(),
        sort_order,
        sections: vec![Section {
            id: section_id,
            day_id,
            name: "All-Day".to_string(),
            is_default_all_day: true,
            sort_order: 0,
            entries: Vec::new(),
        }],
    })
}
