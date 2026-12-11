use std::fs;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use super::assets::{
    normalize_image_extension, queue_orphan_asset_cleanup, read_validated_image_file,
    resolve_vault_asset_path,
};
use super::bounds::{canvas_bounds, validate_group_wrap_width};
use super::budget::validate_price_bounds;
use super::layout::{
    estimate_card_fields_footprint, estimate_card_footprint, estimate_group_footprint,
    estimate_planned_group_tree_footprint, estimate_root_footprints,
    estimate_root_footprints_excluding, find_open_position_for_card, find_open_position_for_group,
    find_open_position_for_promoted_card, find_open_position_for_promoted_group,
    PlannedGroupFootprint, Rect, RootFootprint, RootItemKind, Size, DEFAULT_CARD_IMAGE_HEIGHT,
    DEFAULT_CARD_WIDTH, DEFAULT_GROUP_WRAP_WIDTH,
};
use super::categories::ensure_category_in_trip;
use super::location::{location_from_columns, validate_optional_location, Location};
use super::schedule::reindex_section_entries;
use super::trips::ensure_trip_exists;
use super::types::{
    AttachImageBytesInput, AttachImageFileInput, BatchCardInput, Card, CardImageAsset,
    CreateCardFromImageBytesInput, CreateCardFromImageFileInput, CreateCardInput,
    CreateCardsBatchInput, CreateGroupInput, CreateGroupNodeInput, CreateGroupTreeInput,
    CreatedGroupTree, DeleteCardMode, DeleteGroupResult, Group, MoveCardInput, MoveGroupInput,
    PreloadedImage, UpdateCardCategoryInput, UpdateCardFieldsInput, UpdateCardImageFitInput,
    UpdateCardInput, UpdateCardLocationInput, UpdateCardPositionInput, UpdateCardPriceInput,
    UpdateCardSizeInput, UpdateGroupFieldsInput, UpdateGroupInput, UpdateGroupPositionInput,
    UpdateGroupWrapWidthInput, VaultError,
};
use super::VaultService;

pub const VALID_GROUP_COLORS: &[&str] = &[
    "sky", "mint", "lavender", "peach", "rose", "lemon", "sand",
];

pub fn validate_pastel_group_color(color: Option<&str>) -> Result<String, VaultError> {
    match color {
        None => Ok("sky".to_string()),
        Some(raw) => {
            let normalized = raw.trim().to_ascii_lowercase();
            if VALID_GROUP_COLORS.contains(&normalized.as_str()) {
                Ok(normalized)
            } else {
                Err(VaultError::Validation(format!(
                    "Invalid Group color '{raw}'; expected one of: {}",
                    VALID_GROUP_COLORS.join(", ")
                )))
            }
        }
    }
}

pub fn validate_image_fit(fit: Option<&str>) -> Result<String, VaultError> {
    match fit {
        None => Ok("fill".to_string()),
        Some(raw) => {
            let normalized = raw.trim().to_ascii_lowercase();
            if normalized == "fill" || normalized == "fit" {
                Ok(normalized)
            } else {
                Err(VaultError::Validation(
                    "image_fit must be 'fill' or 'fit'".into(),
                ))
            }
        }
    }
}

impl VaultService {
    pub fn list_cards(&self, trip_id: &str) -> Result<Vec<Card>, VaultError> {
        self.with_read_tx(|tx| {
            ensure_trip_exists(tx, trip_id)?;
            load_cards(tx, trip_id)
        })
    }

    pub fn get_card(&self, card_id: &str) -> Result<Card, VaultError> {
        self.with_read(|conn| fetch_card_row(conn, card_id))
    }

    pub fn ensure_trip_and_optional_group(
        &self,
        trip_id: &str,
        group_id: Option<&str>,
        label: &str,
    ) -> Result<(), VaultError> {
        self.with_read(|conn| {
            ensure_trip_exists(conn, trip_id)?;
            if let Some(gid) = group_id {
                ensure_group_in_trip(conn, gid, trip_id, label)?;
            }
            Ok(())
        })
    }

    pub fn read_card_image(&self, card_id: &str) -> Result<CardImageAsset, VaultError> {
        let card = self.get_card(card_id)?;
        let rel_path = card.image_path.ok_or_else(|| {
            VaultError::Validation(format!("Card {} has no image attached", card.id))
        })?;
        let full_path = resolve_vault_asset_path(&self.vault_root, &rel_path)?;
        let bytes = fs::read(&full_path).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => VaultError::NotFound(format!(
                "Image asset for Card {} not found on disk ({rel_path})",
                card.id
            )),
            _ => VaultError::Io(err),
        })?;
        if bytes.is_empty() {
            return Err(VaultError::Validation(format!(
                "Image asset for Card {} is empty",
                card.id
            )));
        }
        Ok(CardImageAsset {
            card_id: card.id,
            relative_path: rel_path,
            bytes,
        })
    }

    pub fn create_card(&self, input: CreateCardInput) -> Result<Card, VaultError> {
        validate_finite_position("Card", input.pos_x, input.pos_y)?;
        let price = validate_price_bounds(input.price_min_minor, input.price_max_minor)?;
        let (price_min_minor, price_max_minor) = price
            .map(|p| (Some(p.min_minor), Some(p.max_minor)))
            .unwrap_or((None, None));
        let location = validate_optional_location(input.location)?;
        let (location_name, location_address, location_lat, location_lng) = match location {
            Some(loc) => (
                Some(loc.name),
                loc.address,
                Some(loc.latitude),
                Some(loc.longitude),
            ),
            None => (None, None, None, None),
        };

        self.with_tx(|tx, _effects| {
            ensure_trip_exists(tx, &input.trip_id)?;
            let category_id = normalize_optional_text(input.category_id);
            if let Some(ref cid) = category_id {
                ensure_category_in_trip(tx, cid, &input.trip_id)?;
            }

            let card_id = Uuid::new_v4().to_string();
            let now = Utc::now().to_rfc3339();
            let title = normalize_optional_text(input.title);
            let notes = normalize_optional_text(input.notes);
            let source_url = normalize_optional_text(input.source_url);

            tx.execute(
                "INSERT INTO cards (
                    id, trip_id, group_id, category_id, sort_order, title, notes, source_url,
                    price_min_minor, price_max_minor,
                    location_name, location_address, location_lat, location_lng,
                    image_path, image_fit, pos_x, pos_y, width, image_height,
                    created_at, updated_at
                 ) VALUES (?1, ?2, NULL, ?3, 0, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, NULL, 'fill', ?13, ?14, 240.0, 160.0, ?15, ?15)",
                params![
                    card_id,
                    input.trip_id,
                    category_id,
                    title,
                    notes,
                    source_url,
                    price_min_minor,
                    price_max_minor,
                    location_name,
                    location_address,
                    location_lat,
                    location_lng,
                    input.pos_x,
                    input.pos_y,
                    now
                ],
            )?;

            fetch_card_row(tx, &card_id)
        })
    }

    pub fn update_card(&self, input: UpdateCardInput) -> Result<Card, VaultError> {
        let validated_location = match input.location {
            Some(explicit) => Some(validate_optional_location(explicit)?),
            None => None,
        };

        self.with_tx(|tx, _effects| {
            let existing = fetch_card_row(tx, &input.id)?;
            let now = Utc::now().to_rfc3339();
            let title = normalize_optional_text(input.title);
            let notes = normalize_optional_text(input.notes);
            let source_url = normalize_optional_text(input.source_url);
            let category_id = match input.category_id {
                Some(explicit) => {
                    let normalized = normalize_optional_text(explicit);
                    if let Some(ref cid) = normalized {
                        ensure_category_in_trip(tx, cid, &existing.trip_id)?;
                    }
                    normalized
                }
                None => existing.category_id,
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
            let next_location = match validated_location {
                Some(explicit) => explicit,
                None => existing.location,
            };
            let (location_name, location_address, location_lat, location_lng) = match next_location
            {
                Some(loc) => (
                    Some(loc.name),
                    loc.address,
                    Some(loc.latitude),
                    Some(loc.longitude),
                ),
                None => (None, None, None, None),
            };

            tx.execute(
                "UPDATE cards
                 SET title = ?1, notes = ?2, source_url = ?3, category_id = ?4,
                     price_min_minor = ?5, price_max_minor = ?6,
                     location_name = ?7, location_address = ?8, location_lat = ?9, location_lng = ?10,
                     updated_at = ?11
                 WHERE id = ?12",
                params![
                    title,
                    notes,
                    source_url,
                    category_id,
                    price_min_minor,
                    price_max_minor,
                    location_name,
                    location_address,
                    location_lat,
                    location_lng,
                    now,
                    input.id
                ],
            )?;

            fetch_card_row(tx, &input.id)
        })
    }

    pub fn update_card_location(
        &self,
        input: UpdateCardLocationInput,
    ) -> Result<Card, VaultError> {
        let location = validate_optional_location(input.location)?;
        let (location_name, location_address, location_lat, location_lng) = match location {
            Some(loc) => (
                Some(loc.name),
                loc.address,
                Some(loc.latitude),
                Some(loc.longitude),
            ),
            None => (None, None, None, None),
        };

        self.with_tx(|tx, _effects| {
            let now = Utc::now().to_rfc3339();
            let updated = tx.execute(
                "UPDATE cards
                 SET location_name = ?1, location_address = ?2, location_lat = ?3, location_lng = ?4,
                     updated_at = ?5
                 WHERE id = ?6",
                params![
                    location_name,
                    location_address,
                    location_lat,
                    location_lng,
                    now,
                    input.card_id
                ],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!(
                    "Card {} not found",
                    input.card_id
                )));
            }
            fetch_card_row(tx, &input.card_id)
        })
    }

    pub fn update_card_category(
        &self,
        input: UpdateCardCategoryInput,
    ) -> Result<Card, VaultError> {
        self.with_tx(|tx, _effects| {
            let existing = fetch_card_row(tx, &input.card_id)?;
            let category_id = normalize_optional_text(input.category_id);
            if let Some(ref cid) = category_id {
                ensure_category_in_trip(tx, cid, &existing.trip_id)?;
            }
            let now = Utc::now().to_rfc3339();
            tx.execute(
                "UPDATE cards SET category_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![category_id, now, input.card_id],
            )?;
            fetch_card_row(tx, &input.card_id)
        })
    }

    pub fn update_card_price(&self, input: UpdateCardPriceInput) -> Result<Card, VaultError> {
        let price = validate_price_bounds(input.price_min_minor, input.price_max_minor)?;
        let (price_min_minor, price_max_minor) = price
            .map(|p| (Some(p.min_minor), Some(p.max_minor)))
            .unwrap_or((None, None));

        self.with_tx(|tx, _effects| {
            let now = Utc::now().to_rfc3339();
            let updated = tx.execute(
                "UPDATE cards
                 SET price_min_minor = ?1, price_max_minor = ?2, updated_at = ?3
                 WHERE id = ?4",
                params![price_min_minor, price_max_minor, now, input.card_id],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!(
                    "Card {} not found",
                    input.card_id
                )));
            }
            fetch_card_row(tx, &input.card_id)
        })
    }

    pub fn update_card_position(
        &self,
        input: UpdateCardPositionInput,
    ) -> Result<Card, VaultError> {
        validate_finite_position("Card", input.pos_x, input.pos_y)?;

        self.with_tx(|tx, _effects| {
            let now = Utc::now().to_rfc3339();
            let updated = tx.execute(
                "UPDATE cards SET pos_x = ?1, pos_y = ?2, updated_at = ?3 WHERE id = ?4",
                params![input.pos_x, input.pos_y, now, input.id],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!("Card {} not found", input.id)));
            }

            fetch_card_row(tx, &input.id)
        })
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

        self.with_tx(|tx, _effects| {
            let now = Utc::now().to_rfc3339();
            let updated = tx.execute(
                "UPDATE cards SET image_fit = ?1, updated_at = ?2 WHERE id = ?3",
                params![fit, now, input.id],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!("Card {} not found", input.id)));
            }

            fetch_card_row(tx, &input.id)
        })
    }

    pub fn update_card_size(&self, input: UpdateCardSizeInput) -> Result<Card, VaultError> {
        if !input.width.is_finite() || !input.image_height.is_finite() {
            return Err(VaultError::Validation(
                "Card dimensions must be finite numbers".into(),
            ));
        }
        let bounds = canvas_bounds();
        let width = bounds.card_width.clamp(input.width);
        let image_height = bounds.card_image_height.clamp(input.image_height);

        self.with_tx(|tx, _effects| {
            let now = Utc::now().to_rfc3339();
            let updated = tx.execute(
                "UPDATE cards SET width = ?1, image_height = ?2, updated_at = ?3 WHERE id = ?4",
                params![width, image_height, now, input.id],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!("Card {} not found", input.id)));
            }

            fetch_card_row(tx, &input.id)
        })
    }

    pub fn delete_card(
        &self,
        card_id: &str,
        mode: Option<DeleteCardMode>,
    ) -> Result<(), VaultError> {
        self.with_tx(|tx, effects| {
            let card = fetch_card_row(tx, card_id)?;

            let linked_entries: Vec<(String, String, Option<String>, Option<i64>, Option<i64>)> = {
                let mut stmt = tx.prepare(
                    "SELECT id, section_id, notes, price_min_minor, price_max_minor
                     FROM schedule_entries
                     WHERE card_id = ?1",
                )?;
                let rows = stmt.query_map(params![card_id], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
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
                            .map(|(_, sec_id, _, _, _)| sec_id)
                            .collect();
                        affected_sections.sort();
                        affected_sections.dedup();
                        for sec_id in affected_sections {
                            reindex_section_entries(tx, &sec_id)?;
                        }
                    }
                    Some(DeleteCardMode::DetachEntries) => {
                        let resolved_title = card_display_title(&card);
                        for (entry_id, _, entry_notes, entry_min, entry_max) in linked_entries {
                            let combined_notes =
                                match (card.notes.as_deref(), entry_notes.as_deref()) {
                                    (Some(c), Some(e)) => Some(format!("{c}\n\n{e}")),
                                    (Some(c), None) => Some(c.to_string()),
                                    (None, Some(e)) => Some(e.to_string()),
                                    (None, None) => None,
                                };
                            let (next_min, next_max) = match (entry_min, entry_max) {
                                (Some(min), Some(max)) => (Some(min), Some(max)),
                                _ => (card.price_min_minor, card.price_max_minor),
                            };
                            let (loc_name, loc_addr, loc_lat, loc_lng) = match card.location.as_ref()
                            {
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
                                 SET card_id = NULL, title = ?1, notes = ?2,
                                     price_min_minor = ?3, price_max_minor = ?4, category_id = ?5,
                                     location_name = ?6, location_address = ?7,
                                     location_lat = ?8, location_lng = ?9
                                 WHERE id = ?10",
                                params![
                                    resolved_title,
                                    combined_notes,
                                    next_min,
                                    next_max,
                                    card.category_id,
                                    loc_name,
                                    loc_addr,
                                    loc_lat,
                                    loc_lng,
                                    entry_id
                                ],
                            )?;
                        }
                    }
                }
            }

            tx.execute("DELETE FROM cards WHERE id = ?1", params![card_id])?;
            queue_orphan_asset_cleanup(tx, effects, card.image_path.as_deref())?;
            Ok(())
        })
    }

    pub fn attach_image_bytes_to_card(
        &self,
        input: AttachImageBytesInput,
    ) -> Result<Card, VaultError> {
        self.attach_card_image_bytes(
            &input.card_id,
            PreloadedImage {
                bytes: input.bytes,
                extension: input.extension,
            },
            None,
        )
    }

    pub fn attach_card_image_bytes(
        &self,
        card_id: &str,
        image: PreloadedImage,
        image_fit: Option<String>,
    ) -> Result<Card, VaultError> {
        if image.bytes.is_empty() {
            return Err(VaultError::Validation("Image data cannot be empty".into()));
        }
        let ext = normalize_image_extension(&image.extension)?;
        let validated_fit = match image_fit.as_deref() {
            Some(fit) => Some(validate_image_fit(Some(fit))?),
            None => None,
        };

        let trip_id: String = self.with_read(|conn| {
            conn.query_row(
                "SELECT trip_id FROM cards WHERE id = ?1",
                params![card_id],
                |row| row.get(0),
            )
            .map_err(|err| match err {
                rusqlite::Error::QueryReturnedNoRows => {
                    VaultError::NotFound(format!("Card {card_id} not found"))
                }
                other => VaultError::Db(other),
            })
        })?;

        let new_rel_path = self.write_trip_asset(&trip_id, &image.bytes, &ext)?;
        let now = Utc::now().to_rfc3339();

        let result = self.with_tx(|tx, effects| {
            let (old_image_path, existing_fit): (Option<String>, String) = tx
                .query_row(
                    "SELECT image_path, image_fit FROM cards WHERE id = ?1",
                    params![card_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(|err| match err {
                    rusqlite::Error::QueryReturnedNoRows => {
                        VaultError::NotFound(format!("Card {card_id} not found"))
                    }
                    other => VaultError::Db(other),
                })?;

            let next_fit = validated_fit.as_deref().unwrap_or(existing_fit.as_str());
            tx.execute(
                "UPDATE cards SET image_path = ?1, image_fit = ?2, updated_at = ?3 WHERE id = ?4",
                params![new_rel_path, next_fit, now, card_id],
            )?;

            queue_orphan_asset_cleanup(tx, effects, old_image_path.as_deref())?;

            fetch_card_row(tx, card_id)
        });

        if result.is_err() {
            let _ = fs::remove_file(self.vault_root.join(&new_rel_path));
        }

        result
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

    pub fn create_card_from_image_bytes(
        &self,
        input: CreateCardFromImageBytesInput,
    ) -> Result<Card, VaultError> {
        validate_finite_position("Card", input.pos_x, input.pos_y)?;
        if input.bytes.is_empty() {
            return Err(VaultError::Validation("Image data cannot be empty".into()));
        }
        let ext = normalize_image_extension(&input.extension)?;

        self.with_read(|conn| ensure_trip_exists(conn, &input.trip_id))?;

        let rel_path = self.write_trip_asset(&input.trip_id, &input.bytes, &ext)?;
        let card_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let title = normalize_optional_text(input.title);

        let result = self.with_tx(|tx, _effects| {
            ensure_trip_exists(tx, &input.trip_id)?;

            tx.execute(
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
            )?;

            fetch_card_row(tx, &card_id)
        });

        if result.is_err() {
            let _ = fs::remove_file(self.vault_root.join(&rel_path));
        }

        result
    }

    pub fn create_card_from_image_file(
        &self,
        input: CreateCardFromImageFileInput,
    ) -> Result<Card, VaultError> {
        validate_finite_position("Card", input.pos_x, input.pos_y)?;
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

    pub fn list_groups(&self, trip_id: &str) -> Result<Vec<Group>, VaultError> {
        self.with_read_tx(|tx| {
            ensure_trip_exists(tx, trip_id)?;
            load_groups(tx, trip_id)
        })
    }

    pub fn create_group(&self, input: CreateGroupInput) -> Result<Group, VaultError> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(VaultError::Validation(
                "Group title cannot be empty".into(),
            ));
        }
        validate_finite_position("Group", input.pos_x, input.pos_y)?;
        validate_group_wrap_width(input.wrap_width)?;
        let color = normalize_group_color(input.color.as_deref());

        self.with_tx(|tx, _effects| {
            ensure_trip_exists(tx, &input.trip_id)?;

            let sort_order = if let Some(ref parent_id) = input.parent_group_id {
                let parent_trip_id: Option<String> = tx
                    .query_row(
                        "SELECT trip_id FROM groups WHERE id = ?1",
                        params![parent_id],
                        |row| row.get(0),
                    )
                    .optional()?;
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
                next_group_child_sort_order(tx, parent_id)?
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

            fetch_group_row(tx, &group_id)
        })
    }

    pub fn update_group(&self, input: UpdateGroupInput) -> Result<Group, VaultError> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(VaultError::Validation(
                "Group title cannot be empty".into(),
            ));
        }
        let color = normalize_group_color(Some(&input.color));

        self.with_tx(|tx, _effects| {
            let now = Utc::now().to_rfc3339();
            let updated = tx.execute(
                "UPDATE groups SET title = ?1, color = ?2, updated_at = ?3 WHERE id = ?4",
                params![title, color, now, input.id],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!("Group {} not found", input.id)));
            }

            fetch_group_row(tx, &input.id)
        })
    }

    pub fn update_group_position(
        &self,
        input: UpdateGroupPositionInput,
    ) -> Result<Group, VaultError> {
        validate_finite_position("Group", input.pos_x, input.pos_y)?;

        self.with_tx(|tx, _effects| {
            let now = Utc::now().to_rfc3339();
            let updated = tx.execute(
                "UPDATE groups SET pos_x = ?1, pos_y = ?2, updated_at = ?3 WHERE id = ?4",
                params![input.pos_x, input.pos_y, now, input.id],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!("Group {} not found", input.id)));
            }

            fetch_group_row(tx, &input.id)
        })
    }

    pub fn update_group_wrap_width(
        &self,
        input: UpdateGroupWrapWidthInput,
    ) -> Result<Group, VaultError> {
        validate_group_wrap_width(input.wrap_width)?;

        self.with_tx(|tx, _effects| {
            let now = Utc::now().to_rfc3339();
            let updated = tx.execute(
                "UPDATE groups SET wrap_width = ?1, updated_at = ?2 WHERE id = ?3",
                params![input.wrap_width, now, input.id],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!("Group {} not found", input.id)));
            }

            fetch_group_row(tx, &input.id)
        })
    }

    pub fn move_group(&self, input: MoveGroupInput) -> Result<Group, VaultError> {
        let request = ReparentRequest {
            child: GroupChild::Group(input.group_id.clone()),
            target_parent_group_id: input.target_parent_group_id.as_deref(),
            target_index: input.target_index,
            pos_x: input.pos_x,
            pos_y: input.pos_y,
        };
        validate_reparent_coords(&request)?;

        self.with_tx(|tx, _effects| {
            reparent_canvas_item(tx, &request)?;
            fetch_group_row(tx, &input.group_id)
        })
    }

    pub fn move_card(&self, input: MoveCardInput) -> Result<Card, VaultError> {
        let request = ReparentRequest {
            child: GroupChild::Card(input.card_id.clone()),
            target_parent_group_id: input.target_group_id.as_deref(),
            target_index: input.target_index,
            pos_x: input.pos_x,
            pos_y: input.pos_y,
        };
        validate_reparent_coords(&request)?;

        self.with_tx(|tx, _effects| {
            reparent_canvas_item(tx, &request)?;
            fetch_card_row(tx, &input.card_id)
        })
    }

    pub fn delete_group(&self, group_id: &str) -> Result<(), VaultError> {
        self.delete_group_with_summary(group_id)?;
        Ok(())
    }

    pub fn delete_group_with_summary(&self, group_id: &str) -> Result<DeleteGroupResult, VaultError> {
        self.with_tx(|tx, _effects| {
            let existing = fetch_group_row(tx, group_id)?;

            let direct_children = list_group_direct_children(tx, &existing.id)?;
            let now = Utc::now().to_rfc3339();
            let mut promoted_card_ids = Vec::new();
            let mut promoted_group_ids = Vec::new();

            if let Some(ref parent_id) = existing.parent_group_id {
                // Promote direct children into parent_id at the deleted group's position
                let self_child = GroupChild::Group(existing.id.clone());
                let mut parent_children = list_group_direct_children(tx, parent_id)?;
                let insert_pos = parent_children
                    .iter()
                    .position(|c| c == &self_child)
                    .unwrap_or(parent_children.len());
                parent_children.retain(|c| c != &self_child);

                for child in &direct_children {
                    match child {
                        GroupChild::Card(id) => promoted_card_ids.push(id.clone()),
                        GroupChild::Group(id) => promoted_group_ids.push(id.clone()),
                    }
                    child.set_parent(tx, parent_id, &now)?;
                }

                tx.execute("DELETE FROM groups WHERE id = ?1", params![existing.id])?;

                for (offset, child) in direct_children.into_iter().enumerate() {
                    parent_children.insert(insert_pos + offset, child);
                }
                write_group_child_order(tx, &parent_children)?;
            } else {
                // Top-level group: promote direct children to root Canvas with overlap-safe auto-placement
                let all_cards = load_cards(tx, &existing.trip_id)?;
                let all_groups = load_groups(tx, &existing.trip_id)?;
                let mut obstacles = estimate_root_footprints_excluding(
                    &all_cards,
                    &all_groups,
                    Some(&existing.id),
                    None,
                );
                let anchor = (existing.pos_x, existing.pos_y);
                let band_width = existing.wrap_width.unwrap_or(DEFAULT_GROUP_WRAP_WIDTH);

                for child in &direct_children {
                    match child {
                        GroupChild::Card(cid) => {
                            promoted_card_ids.push(cid.clone());
                            let card = all_cards
                                .iter()
                                .find(|c| c.id == *cid)
                                .ok_or_else(|| {
                                    VaultError::NotFound(format!("Card {cid} not found"))
                                })?;
                            let size = estimate_card_footprint(card);
                            let (next_x, next_y) = find_open_position_for_promoted_card(
                                &obstacles,
                                size,
                                anchor,
                                band_width,
                            );
                            child.move_to_root(tx, next_x, next_y, &now)?;
                            obstacles.push(RootFootprint {
                                id: cid.clone(),
                                kind: RootItemKind::Card,
                                rect: Rect {
                                    x: next_x,
                                    y: next_y,
                                    width: size.width,
                                    height: size.height,
                                },
                            });
                        }
                        GroupChild::Group(gid) => {
                            promoted_group_ids.push(gid.clone());
                            let sub_group = all_groups
                                .iter()
                                .find(|g| g.id == *gid)
                                .ok_or_else(|| {
                                    VaultError::NotFound(format!("Group {gid} not found"))
                                })?;
                            let size = estimate_group_footprint(sub_group, &all_cards, &all_groups);
                            let (next_x, next_y) =
                                find_open_position_for_promoted_group(&obstacles, size, anchor);
                            child.move_to_root(tx, next_x, next_y, &now)?;
                            obstacles.push(RootFootprint {
                                id: gid.clone(),
                                kind: RootItemKind::Group,
                                rect: Rect {
                                    x: next_x,
                                    y: next_y,
                                    width: size.width,
                                    height: size.height,
                                },
                            });
                        }
                    }
                }

                tx.execute("DELETE FROM groups WHERE id = ?1", params![existing.id])?;
            }

            Ok(DeleteGroupResult {
                deleted_group_id: existing.id,
                promoted_to_parent_group_id: existing.parent_group_id,
                promoted_card_ids,
                promoted_group_ids,
            })
        })
    }

    pub fn update_card_fields(&self, input: UpdateCardFieldsInput) -> Result<Card, VaultError> {
        let validated_fit = match input.image_fit.as_deref() {
            Some(fit) => Some(validate_image_fit(Some(fit))?),
            None => None,
        };
        let validated_location = match input.location {
            Some(explicit) => Some(validate_optional_location(explicit)?),
            None => None,
        };

        self.with_tx(|tx, _effects| {
            let existing = fetch_card_row(tx, &input.id)?;
            let title = match input.title {
                Some(explicit) => normalize_optional_text(explicit),
                None => existing.title,
            };
            let notes = match input.notes {
                Some(explicit) => normalize_optional_text(explicit),
                None => existing.notes,
            };
            let source_url = match input.source_url {
                Some(explicit) => normalize_optional_text(explicit),
                None => existing.source_url,
            };
            let category_id = match input.category_id {
                Some(explicit) => {
                    let normalized = normalize_optional_text(explicit);
                    if let Some(ref cid) = normalized {
                        ensure_category_in_trip(tx, cid, &existing.trip_id)?;
                    }
                    normalized
                }
                None => existing.category_id,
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
            let next_location = match validated_location {
                Some(explicit) => explicit,
                None => existing.location,
            };
            let (location_name, location_address, location_lat, location_lng) = match next_location
            {
                Some(loc) => (
                    Some(loc.name),
                    loc.address,
                    Some(loc.latitude),
                    Some(loc.longitude),
                ),
                None => (None, None, None, None),
            };
            let image_fit = validated_fit.unwrap_or(existing.image_fit);
            let now = Utc::now().to_rfc3339();

            tx.execute(
                "UPDATE cards
                 SET title = ?1, notes = ?2, source_url = ?3, category_id = ?4,
                     price_min_minor = ?5, price_max_minor = ?6,
                     location_name = ?7, location_address = ?8, location_lat = ?9, location_lng = ?10,
                     image_fit = ?11, updated_at = ?12
                 WHERE id = ?13",
                params![
                    title,
                    notes,
                    source_url,
                    category_id,
                    price_min_minor,
                    price_max_minor,
                    location_name,
                    location_address,
                    location_lat,
                    location_lng,
                    image_fit,
                    now,
                    input.id
                ],
            )?;

            fetch_card_row(tx, &input.id)
        })
    }

    pub fn update_group_fields(&self, input: UpdateGroupFieldsInput) -> Result<Group, VaultError> {
        let validated_title = match input.title {
            Some(raw) => {
                let trimmed = raw.trim().to_string();
                if trimmed.is_empty() {
                    return Err(VaultError::Validation(
                        "Group title cannot be empty".into(),
                    ));
                }
                Some(trimmed)
            }
            None => None,
        };
        let validated_color = match input.color.as_deref() {
            Some(raw) => Some(validate_pastel_group_color(Some(raw))?),
            None => None,
        };

        self.with_tx(|tx, _effects| {
            let existing = fetch_group_row(tx, &input.id)?;
            let title = validated_title.unwrap_or(existing.title);
            let color = validated_color.unwrap_or(existing.color);
            let now = Utc::now().to_rfc3339();

            tx.execute(
                "UPDATE groups SET title = ?1, color = ?2, updated_at = ?3 WHERE id = ?4",
                params![title, color, now, input.id],
            )?;

            fetch_group_row(tx, &input.id)
        })
    }

    pub fn move_group_auto_placed(
        &self,
        group_id: &str,
        target_parent_group_id: Option<&str>,
        target_index: Option<usize>,
    ) -> Result<Group, VaultError> {
        self.with_tx(|tx, _effects| {
            let existing = fetch_group_row(tx, group_id)?;

            // Never move a Group that is already at the root Canvas.
            if target_parent_group_id.is_none() && existing.parent_group_id.is_none() {
                return Ok(existing);
            }

            let (pos_x, pos_y) = if target_parent_group_id.is_none() {
                let all_cards = load_cards(tx, &existing.trip_id)?;
                let all_groups = load_groups(tx, &existing.trip_id)?;
                let obstacles = estimate_root_footprints_excluding(
                    &all_cards,
                    &all_groups,
                    Some(&existing.id),
                    None,
                );
                let size = estimate_group_footprint(&existing, &all_cards, &all_groups);
                let (x, y) = find_open_position_for_group(&obstacles, size);
                (Some(x), Some(y))
            } else {
                (None, None)
            };

            let request = ReparentRequest {
                child: GroupChild::Group(existing.id.clone()),
                target_parent_group_id,
                target_index,
                pos_x,
                pos_y,
            };
            reparent_canvas_item(tx, &request)?;
            fetch_group_row(tx, &existing.id)
        })
    }

    pub fn move_card_auto_placed(
        &self,
        card_id: &str,
        target_group_id: Option<&str>,
        target_index: Option<usize>,
    ) -> Result<Card, VaultError> {
        self.with_tx(|tx, _effects| {
            let existing = fetch_card_row(tx, card_id)?;

            // Never move a Card that is already at the root Canvas.
            if target_group_id.is_none() && existing.group_id.is_none() {
                return Ok(existing);
            }

            let (pos_x, pos_y) = if target_group_id.is_none() {
                let all_cards = load_cards(tx, &existing.trip_id)?;
                let all_groups = load_groups(tx, &existing.trip_id)?;
                let obstacles = estimate_root_footprints_excluding(
                    &all_cards,
                    &all_groups,
                    None,
                    Some(&existing.id),
                );
                let size = estimate_card_footprint(&existing);
                let (x, y) = find_open_position_for_card(&obstacles, size);
                (Some(x), Some(y))
            } else {
                (None, None)
            };

            let request = ReparentRequest {
                child: GroupChild::Card(existing.id.clone()),
                target_parent_group_id: target_group_id,
                target_index,
                pos_x,
                pos_y,
            };
            reparent_canvas_item(tx, &request)?;
            fetch_card_row(tx, &existing.id)
        })
    }

    pub fn create_cards_auto_placed(
        &self,
        input: CreateCardsBatchInput,
    ) -> Result<Vec<Card>, VaultError> {
        if input.cards.is_empty() {
            return Err(VaultError::Validation(
                "At least one card is required".into(),
            ));
        }

        // Validate every card spec before touching disk or starting a write transaction.
        let validated_cards: Vec<ValidatedBatchCard> = input
            .cards
            .into_iter()
            .map(validate_batch_card)
            .collect::<Result<Vec<_>, _>>()?;

        // Pre-validate trip, target group & card categories before writing any image assets.
        self.with_read(|conn| {
            ensure_trip_exists(conn, &input.trip_id)?;
            if let Some(ref gid) = input.group_id {
                ensure_group_in_trip(conn, gid, &input.trip_id, "Target group")?;
            }
            for card in &validated_cards {
                if let Some(ref cid) = card.category_id {
                    ensure_category_in_trip(conn, cid, &input.trip_id)?;
                }
            }
            Ok(())
        })?;

        let mut written_assets: Vec<String> = Vec::new();
        let staged_cards = match self.stage_batch_card_assets(
            &input.trip_id,
            validated_cards,
            &mut written_assets,
        ) {
            Ok(staged) => staged,
            Err(err) => {
                cleanup_written_assets(&self.vault_root, &written_assets);
                return Err(err);
            }
        };

        let result = self.with_tx(|tx, _effects| {
            ensure_trip_exists(tx, &input.trip_id)?;
            let now = Utc::now().to_rfc3339();
            let mut created = Vec::with_capacity(staged_cards.len());

            if let Some(ref gid) = input.group_id {
                ensure_group_in_trip(tx, gid, &input.trip_id, "Target group")?;
                let mut sort_order = next_group_child_sort_order(tx, gid)?;
                for card_spec in &staged_cards {
                    let card_id = Uuid::new_v4().to_string();
                    insert_staged_card(
                        tx,
                        &card_id,
                        &input.trip_id,
                        Some(gid.as_str()),
                        sort_order,
                        0.0,
                        0.0,
                        card_spec,
                        &now,
                    )?;
                    sort_order += 1;
                    created.push(fetch_card_row(tx, &card_id)?);
                }
            } else {
                let all_cards = load_cards(tx, &input.trip_id)?;
                let all_groups = load_groups(tx, &input.trip_id)?;
                let mut obstacles = estimate_root_footprints(&all_cards, &all_groups);

                for card_spec in &staged_cards {
                    let size = card_spec.footprint();
                    let (pos_x, pos_y) = find_open_position_for_card(&obstacles, size);
                    let card_id = Uuid::new_v4().to_string();
                    insert_staged_card(
                        tx,
                        &card_id,
                        &input.trip_id,
                        None,
                        0,
                        pos_x,
                        pos_y,
                        card_spec,
                        &now,
                    )?;
                    obstacles.push(RootFootprint {
                        id: card_id.clone(),
                        kind: RootItemKind::Card,
                        rect: Rect {
                            x: pos_x,
                            y: pos_y,
                            width: size.width,
                            height: size.height,
                        },
                    });
                    created.push(fetch_card_row(tx, &card_id)?);
                }
            }

            Ok(created)
        });

        if result.is_err() {
            cleanup_written_assets(&self.vault_root, &written_assets);
        }

        result
    }

    pub fn create_group_tree_auto_placed(
        &self,
        input: CreateGroupTreeInput,
    ) -> Result<CreatedGroupTree, VaultError> {
        // Validate entire recursive tree up front before writing any assets or mutating SQLite.
        let validated_root = validate_group_node(input.root)?;

        self.with_read(|conn| {
            ensure_trip_exists(conn, &input.trip_id)?;
            if let Some(ref pid) = input.parent_group_id {
                ensure_group_in_trip(conn, pid, &input.trip_id, "Parent group")?;
            }
            ensure_group_node_categories_in_trip(conn, &validated_root, &input.trip_id)?;
            Ok(())
        })?;

        let mut written_assets: Vec<String> = Vec::new();
        let staged_root = match self.stage_group_node_assets(
            &input.trip_id,
            validated_root,
            &mut written_assets,
        ) {
            Ok(staged) => staged,
            Err(err) => {
                cleanup_written_assets(&self.vault_root, &written_assets);
                return Err(err);
            }
        };

        let result = self.with_tx(|tx, _effects| {
            ensure_trip_exists(tx, &input.trip_id)?;
            let now = Utc::now().to_rfc3339();

            let (root_sort_order, root_pos_x, root_pos_y) =
                if let Some(ref pid) = input.parent_group_id {
                    ensure_group_in_trip(tx, pid, &input.trip_id, "Parent group")?;
                    let sort_order = next_group_child_sort_order(tx, pid)?;
                    (sort_order, 0.0, 0.0)
                } else {
                    let all_cards = load_cards(tx, &input.trip_id)?;
                    let all_groups = load_groups(tx, &input.trip_id)?;
                    let obstacles = estimate_root_footprints(&all_cards, &all_groups);
                    let planned = staged_root.to_planned_footprint();
                    let tree_size = estimate_planned_group_tree_footprint(
                        None,
                        &planned.card_sizes,
                        &planned.subgroups,
                    );
                    let (x, y) = find_open_position_for_group(&obstacles, tree_size);
                    (0, x, y)
                };

            insert_staged_group_tree(
                tx,
                &input.trip_id,
                input.parent_group_id.as_deref(),
                root_sort_order,
                root_pos_x,
                root_pos_y,
                &staged_root,
                &now,
            )
        });

        if result.is_err() {
            cleanup_written_assets(&self.vault_root, &written_assets);
        }

        result
    }

    fn stage_batch_card_assets(
        &self,
        trip_id: &str,
        cards: Vec<ValidatedBatchCard>,
        written_assets: &mut Vec<String>,
    ) -> Result<Vec<StagedBatchCard>, VaultError> {
        let mut staged = Vec::with_capacity(cards.len());
        for card in cards {
            let image_path = if let Some((bytes, ext)) = card.image {
                let rel_path = self.write_trip_asset(trip_id, &bytes, &ext)?;
                written_assets.push(rel_path.clone());
                Some(rel_path)
            } else {
                None
            };
            staged.push(StagedBatchCard {
                title: card.title,
                notes: card.notes,
                source_url: card.source_url,
                category_id: card.category_id,
                price_min_minor: card.price_min_minor,
                price_max_minor: card.price_max_minor,
                location: card.location,
                image_fit: card.image_fit,
                image_path,
            });
        }
        Ok(staged)
    }

    fn stage_group_node_assets(
        &self,
        trip_id: &str,
        node: ValidatedGroupNode,
        written_assets: &mut Vec<String>,
    ) -> Result<StagedGroupNode, VaultError> {
        let cards = self.stage_batch_card_assets(trip_id, node.cards, written_assets)?;
        let mut subgroups = Vec::with_capacity(node.subgroups.len());
        for sub in node.subgroups {
            subgroups.push(self.stage_group_node_assets(trip_id, sub, written_assets)?);
        }
        Ok(StagedGroupNode {
            title: node.title,
            color: node.color,
            cards,
            subgroups,
        })
    }
}

pub fn card_display_title(card: &Card) -> &str {
    card.title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            card.source_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("Untitled Card")
}

fn validate_finite_position(label: &str, pos_x: f64, pos_y: f64) -> Result<(), VaultError> {
    if !pos_x.is_finite() || !pos_y.is_finite() {
        return Err(VaultError::Validation(format!(
            "{label} position must be finite numbers"
        )));
    }
    Ok(())
}

pub(super) fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub(super) fn load_cards(conn: &Connection, trip_id: &str) -> Result<Vec<Card>, VaultError> {
    let mut stmt = conn.prepare(
        "SELECT id, trip_id, group_id, category_id, sort_order, title, notes, source_url,
                price_min_minor, price_max_minor,
                location_name, location_address, location_lat, location_lng,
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

pub(super) fn load_groups(conn: &Connection, trip_id: &str) -> Result<Vec<Group>, VaultError> {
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

#[derive(Clone, PartialEq, Eq)]
enum GroupChild {
    Group(String),
    Card(String),
}

struct GroupChildMetadata {
    trip_id: String,
    parent_group_id: Option<String>,
    pos_x: f64,
    pos_y: f64,
}

impl GroupChild {
    fn id(&self) -> &str {
        match self {
            GroupChild::Group(id) | GroupChild::Card(id) => id,
        }
    }

    fn table_and_parent_col(&self) -> (&'static str, &'static str) {
        match self {
            GroupChild::Group(_) => ("groups", "parent_group_id"),
            GroupChild::Card(_) => ("cards", "group_id"),
        }
    }

    fn label(&self) -> &'static str {
        match self {
            GroupChild::Group(_) => "Group",
            GroupChild::Card(_) => "Card",
        }
    }

    fn target_label(&self) -> &'static str {
        match self {
            GroupChild::Group(_) => "Target parent group",
            GroupChild::Card(_) => "Target group",
        }
    }

    fn move_noun(&self) -> &'static str {
        match self {
            GroupChild::Group(_) => "group",
            GroupChild::Card(_) => "card",
        }
    }

    fn fetch_metadata(&self, conn: &Connection) -> Result<GroupChildMetadata, VaultError> {
        match self {
            GroupChild::Group(id) => {
                let existing = fetch_group_row(conn, id)?;
                Ok(GroupChildMetadata {
                    trip_id: existing.trip_id,
                    parent_group_id: existing.parent_group_id,
                    pos_x: existing.pos_x,
                    pos_y: existing.pos_y,
                })
            }
            GroupChild::Card(id) => {
                let existing = fetch_card_row(conn, id)?;
                Ok(GroupChildMetadata {
                    trip_id: existing.trip_id,
                    parent_group_id: existing.group_id,
                    pos_x: existing.pos_x,
                    pos_y: existing.pos_y,
                })
            }
        }
    }

    fn ensure_not_ancestor_of(
        &self,
        conn: &Connection,
        target_parent_id: &str,
    ) -> Result<(), VaultError> {
        if let GroupChild::Group(moving_group_id) = self {
            let mut cursor: Option<String> = Some(target_parent_id.to_string());
            while let Some(cid) = cursor {
                if &cid == moving_group_id {
                    return Err(VaultError::Validation(
                        "Cannot move a group into itself or its descendants".into(),
                    ));
                }
                cursor = conn
                    .query_row(
                        "SELECT parent_group_id FROM groups WHERE id = ?1",
                        params![cid],
                        |row| row.get(0),
                    )
                    .optional()?
                    .flatten();
            }
        }
        Ok(())
    }

    fn set_parent(
        &self,
        conn: &Connection,
        parent_id: &str,
        updated_at: &str,
    ) -> Result<(), VaultError> {
        let (table, parent_col) = self.table_and_parent_col();
        conn.execute(
            &format!("UPDATE {table} SET {parent_col} = ?1, updated_at = ?2 WHERE id = ?3"),
            params![parent_id, updated_at, self.id()],
        )?;
        Ok(())
    }

    fn move_to_root(
        &self,
        conn: &Connection,
        pos_x: f64,
        pos_y: f64,
        updated_at: &str,
    ) -> Result<(), VaultError> {
        let (table, parent_col) = self.table_and_parent_col();
        conn.execute(
            &format!(
                "UPDATE {table}
                 SET {parent_col} = NULL, sort_order = 0, pos_x = ?1, pos_y = ?2, updated_at = ?3
                 WHERE id = ?4"
            ),
            params![pos_x, pos_y, updated_at, self.id()],
        )?;
        Ok(())
    }

    fn set_sort_order(&self, conn: &Connection, sort_order: i64) -> Result<(), VaultError> {
        let (table, _) = self.table_and_parent_col();
        conn.execute(
            &format!("UPDATE {table} SET sort_order = ?1 WHERE id = ?2"),
            params![sort_order, self.id()],
        )?;
        Ok(())
    }
}

struct ReparentRequest<'a> {
    child: GroupChild,
    target_parent_group_id: Option<&'a str>,
    target_index: Option<usize>,
    pos_x: Option<f64>,
    pos_y: Option<f64>,
}

fn validate_reparent_coords(request: &ReparentRequest<'_>) -> Result<(), VaultError> {
    let label = request.child.label();
    if let Some(x) = request.pos_x {
        if !x.is_finite() {
            return Err(VaultError::Validation(format!("{label} posX must be finite")));
        }
    }
    if let Some(y) = request.pos_y {
        if !y.is_finite() {
            return Err(VaultError::Validation(format!("{label} posY must be finite")));
        }
    }
    Ok(())
}

fn reparent_canvas_item(
    tx: &Connection,
    request: &ReparentRequest<'_>,
) -> Result<(), VaultError> {
    validate_reparent_coords(request)?;

    let meta = request.child.fetch_metadata(tx)?;
    let now = Utc::now().to_rfc3339();

    if let Some(target_parent_id) = request.target_parent_group_id {
        let target_trip_id: Option<String> = tx
            .query_row(
                "SELECT trip_id FROM groups WHERE id = ?1",
                params![target_parent_id],
                |row| row.get(0),
            )
            .optional()?;
        match target_trip_id {
            None => {
                return Err(VaultError::NotFound(format!(
                    "{} {target_parent_id} not found",
                    request.child.target_label()
                )));
            }
            Some(tt) if tt != meta.trip_id => {
                return Err(VaultError::Validation(format!(
                    "Cannot move {} to a different trip",
                    request.child.move_noun()
                )));
            }
            _ => {}
        }

        request.child.ensure_not_ancestor_of(tx, target_parent_id)?;
        request.child.set_parent(tx, target_parent_id, &now)?;

        if let Some(ref old_pid) = meta.parent_group_id {
            if old_pid != target_parent_id {
                reindex_group_children(tx, old_pid)?;
            }
        }

        let mut target_children = list_group_direct_children(tx, target_parent_id)?;
        target_children.retain(|c| c != &request.child);
        let insert_idx = request
            .target_index
            .unwrap_or(target_children.len())
            .min(target_children.len());
        target_children.insert(insert_idx, request.child.clone());
        write_group_child_order(tx, &target_children)?;
    } else {
        let next_x = request.pos_x.unwrap_or(meta.pos_x);
        let next_y = request.pos_y.unwrap_or(meta.pos_y);

        request.child.move_to_root(tx, next_x, next_y, &now)?;

        if let Some(ref old_pid) = meta.parent_group_id {
            reindex_group_children(tx, old_pid)?;
        }
    }

    Ok(())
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

    let mut c_stmt =
        conn.prepare("SELECT id, sort_order, created_at FROM cards WHERE group_id = ?1")?;
    let c_rows = c_stmt.query_map(params![group_id], |row| {
        let id: String = row.get(0)?;
        let sort_order: i64 = row.get(1)?;
        let created_at: String = row.get(2)?;
        Ok((sort_order, created_at, id.clone(), GroupChild::Card(id)))
    })?;
    for row in c_rows {
        items.push(row?);
    }

    items.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    Ok(items.into_iter().map(|(_, _, _, child)| child).collect())
}

fn write_group_child_order(conn: &Connection, children: &[GroupChild]) -> Result<(), VaultError> {
    for (idx, child) in children.iter().enumerate() {
        child.set_sort_order(conn, idx as i64)?;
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

fn fetch_group_row(conn: &Connection, group_id: &str) -> Result<Group, VaultError> {
    conn.query_row(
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
    })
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

pub(super) fn fetch_card_row(conn: &Connection, card_id: &str) -> Result<Card, VaultError> {
    conn.query_row(
        "SELECT id, trip_id, group_id, category_id, sort_order, title, notes, source_url,
                price_min_minor, price_max_minor,
                location_name, location_address, location_lat, location_lng,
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

fn row_to_card(row: &rusqlite::Row<'_>) -> rusqlite::Result<Card> {
    let location = location_from_columns(row.get(10)?, row.get(11)?, row.get(12)?, row.get(13)?);
    Ok(Card {
        id: row.get(0)?,
        trip_id: row.get(1)?,
        group_id: row.get(2)?,
        category_id: row.get(3)?,
        sort_order: row.get(4)?,
        title: row.get(5)?,
        notes: row.get(6)?,
        source_url: row.get(7)?,
        price_min_minor: row.get(8)?,
        price_max_minor: row.get(9)?,
        location,
        image_path: row.get(14)?,
        image_fit: row.get(15)?,
        pos_x: row.get(16)?,
        pos_y: row.get(17)?,
        width: row.get(18)?,
        image_height: row.get(19)?,
        created_at: row.get(20)?,
        updated_at: row.get(21)?,
    })
}

struct ValidatedBatchCard {
    title: Option<String>,
    notes: Option<String>,
    source_url: Option<String>,
    category_id: Option<String>,
    price_min_minor: Option<i64>,
    price_max_minor: Option<i64>,
    location: Option<Location>,
    image_fit: String,
    image: Option<(Vec<u8>, String)>,
}

struct StagedBatchCard {
    title: Option<String>,
    notes: Option<String>,
    source_url: Option<String>,
    category_id: Option<String>,
    price_min_minor: Option<i64>,
    price_max_minor: Option<i64>,
    location: Option<Location>,
    image_fit: String,
    image_path: Option<String>,
}

impl StagedBatchCard {
    fn footprint(&self) -> Size {
        estimate_card_fields_footprint(
            DEFAULT_CARD_WIDTH,
            DEFAULT_CARD_IMAGE_HEIGHT,
            self.image_path.is_some(),
            self.title.as_deref(),
            self.notes.as_deref(),
            self.source_url.as_deref(),
            self.category_id.is_some(),
        )
    }
}

struct ValidatedGroupNode {
    title: String,
    color: String,
    cards: Vec<ValidatedBatchCard>,
    subgroups: Vec<ValidatedGroupNode>,
}

struct StagedGroupNode {
    title: String,
    color: String,
    cards: Vec<StagedBatchCard>,
    subgroups: Vec<StagedGroupNode>,
}

impl StagedGroupNode {
    fn to_planned_footprint(&self) -> PlannedGroupFootprint {
        PlannedGroupFootprint {
            card_sizes: self.cards.iter().map(StagedBatchCard::footprint).collect(),
            subgroups: self
                .subgroups
                .iter()
                .map(StagedGroupNode::to_planned_footprint)
                .collect(),
        }
    }
}

fn validate_batch_card(card: BatchCardInput) -> Result<ValidatedBatchCard, VaultError> {
    let image_fit = validate_image_fit(card.image_fit.as_deref())?;
    let price = validate_price_bounds(card.price_min_minor, card.price_max_minor)?;
    let (price_min_minor, price_max_minor) = price
        .map(|p| (Some(p.min_minor), Some(p.max_minor)))
        .unwrap_or((None, None));
    let location = validate_optional_location(card.location)?;
    let image = match card.image {
        None => None,
        Some(img) => {
            if img.bytes.is_empty() {
                return Err(VaultError::Validation("Image data cannot be empty".into()));
            }
            let ext = normalize_image_extension(&img.extension)?;
            Some((img.bytes, ext))
        }
    };
    Ok(ValidatedBatchCard {
        title: normalize_optional_text(card.title),
        notes: normalize_optional_text(card.notes),
        source_url: normalize_optional_text(card.source_url),
        category_id: normalize_optional_text(card.category_id),
        price_min_minor,
        price_max_minor,
        location,
        image_fit,
        image,
    })
}

fn validate_group_node(node: CreateGroupNodeInput) -> Result<ValidatedGroupNode, VaultError> {
    let title = node.title.trim().to_string();
    if title.is_empty() {
        return Err(VaultError::Validation(
            "Group title cannot be empty".into(),
        ));
    }
    let color = validate_pastel_group_color(node.color.as_deref())?;
    let cards = node
        .cards
        .into_iter()
        .map(validate_batch_card)
        .collect::<Result<Vec<_>, _>>()?;
    let subgroups = node
        .subgroups
        .into_iter()
        .map(validate_group_node)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ValidatedGroupNode {
        title,
        color,
        cards,
        subgroups,
    })
}

fn ensure_group_in_trip(
    conn: &Connection,
    group_id: &str,
    trip_id: &str,
    label: &str,
) -> Result<(), VaultError> {
    let group_trip_id: Option<String> = conn
        .query_row(
            "SELECT trip_id FROM groups WHERE id = ?1",
            params![group_id],
            |row| row.get(0),
        )
        .optional()?;
    match group_trip_id {
        None => Err(VaultError::NotFound(format!("{label} {group_id} not found"))),
        Some(gt) if gt != trip_id => Err(VaultError::Validation(format!(
            "{label} belongs to a different trip"
        ))),
        _ => Ok(()),
    }
}

fn ensure_group_node_categories_in_trip(
    conn: &Connection,
    node: &ValidatedGroupNode,
    trip_id: &str,
) -> Result<(), VaultError> {
    for card in &node.cards {
        if let Some(ref cid) = card.category_id {
            ensure_category_in_trip(conn, cid, trip_id)?;
        }
    }
    for sub in &node.subgroups {
        ensure_group_node_categories_in_trip(conn, sub, trip_id)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn insert_staged_card(
    tx: &Connection,
    card_id: &str,
    trip_id: &str,
    group_id: Option<&str>,
    sort_order: i64,
    pos_x: f64,
    pos_y: f64,
    spec: &StagedBatchCard,
    now: &str,
) -> Result<(), VaultError> {
    if let Some(ref cid) = spec.category_id {
        ensure_category_in_trip(tx, cid, trip_id)?;
    }
    let (loc_name, loc_addr, loc_lat, loc_lng) = match spec.location.as_ref() {
        Some(loc) => (
            Some(loc.name.as_str()),
            loc.address.as_deref(),
            Some(loc.latitude),
            Some(loc.longitude),
        ),
        None => (None, None, None, None),
    };
    tx.execute(
        "INSERT INTO cards (
            id, trip_id, group_id, category_id, sort_order, title, notes, source_url,
            price_min_minor, price_max_minor,
            location_name, location_address, location_lat, location_lng,
            image_path, image_fit, pos_x, pos_y, width, image_height,
            created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, 240.0, 160.0, ?19, ?19)",
        params![
            card_id,
            trip_id,
            group_id,
            spec.category_id,
            sort_order,
            spec.title,
            spec.notes,
            spec.source_url,
            spec.price_min_minor,
            spec.price_max_minor,
            loc_name,
            loc_addr,
            loc_lat,
            loc_lng,
            spec.image_path,
            spec.image_fit,
            pos_x,
            pos_y,
            now
        ],
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn insert_staged_group_tree(
    tx: &Connection,
    trip_id: &str,
    parent_group_id: Option<&str>,
    sort_order: i64,
    pos_x: f64,
    pos_y: f64,
    node: &StagedGroupNode,
    now: &str,
) -> Result<CreatedGroupTree, VaultError> {
    let group_id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO groups (
            id, trip_id, parent_group_id, title, color, sort_order,
            pos_x, pos_y, wrap_width, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, ?9)",
        params![
            group_id,
            trip_id,
            parent_group_id,
            node.title,
            node.color,
            sort_order,
            pos_x,
            pos_y,
            now
        ],
    )?;

    let mut next_child_order = 0_i64;
    let mut created_cards = Vec::with_capacity(node.cards.len());
    for card_spec in &node.cards {
        let card_id = Uuid::new_v4().to_string();
        insert_staged_card(
            tx,
            &card_id,
            trip_id,
            Some(group_id.as_str()),
            next_child_order,
            0.0,
            0.0,
            card_spec,
            now,
        )?;
        next_child_order += 1;
        created_cards.push(fetch_card_row(tx, &card_id)?);
    }

    let mut created_subgroups = Vec::with_capacity(node.subgroups.len());
    for sub_node in &node.subgroups {
        let sub_tree = insert_staged_group_tree(
            tx,
            trip_id,
            Some(group_id.as_str()),
            next_child_order,
            0.0,
            0.0,
            sub_node,
            now,
        )?;
        next_child_order += 1;
        created_subgroups.push(sub_tree);
    }

    let group = fetch_group_row(tx, &group_id)?;
    Ok(CreatedGroupTree {
        group,
        cards: created_cards,
        subgroups: created_subgroups,
    })
}

fn cleanup_written_assets(vault_root: &std::path::Path, rel_paths: &[String]) {
    for rel in rel_paths {
        let _ = fs::remove_file(vault_root.join(rel));
    }
}
