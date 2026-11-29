use std::fs;

use chrono::Utc;
use rusqlite::{params, Connection};
use uuid::Uuid;

use super::assets::{
    normalize_image_extension, queue_orphan_asset_cleanup, read_validated_image_file,
};
use super::schedule::reindex_section_entries;
use super::trips::ensure_trip_exists;
use super::types::{
    AttachImageBytesInput, AttachImageFileInput, Card, CreateCardFromImageBytesInput,
    CreateCardFromImageFileInput, CreateCardInput, CreateGroupInput, DeleteCardMode, Group,
    MoveCardInput, MoveGroupInput, UpdateCardImageFitInput, UpdateCardInput,
    UpdateCardPositionInput, UpdateCardSizeInput, UpdateGroupInput, UpdateGroupPositionInput,
    UpdateGroupWrapWidthInput, VaultError,
};
use super::VaultService;

impl VaultService {
    pub fn list_cards(&self, trip_id: &str) -> Result<Vec<Card>, VaultError> {
        self.with_read_tx(|tx| {
            ensure_trip_exists(tx, trip_id)?;
            load_cards(tx, trip_id)
        })
    }

    pub fn create_card(&self, input: CreateCardInput) -> Result<Card, VaultError> {
        self.with_tx(|tx, _effects| {
            ensure_trip_exists(tx, &input.trip_id)?;

            let card_id = Uuid::new_v4().to_string();
            let now = Utc::now().to_rfc3339();
            let title = normalize_optional_text(input.title);
            let notes = normalize_optional_text(input.notes);
            let source_url = normalize_optional_text(input.source_url);

            tx.execute(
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

            fetch_card_row(tx, &card_id)
        })
    }

    pub fn update_card(&self, input: UpdateCardInput) -> Result<Card, VaultError> {
        self.with_tx(|tx, _effects| {
            let now = Utc::now().to_rfc3339();
            let title = normalize_optional_text(input.title);
            let notes = normalize_optional_text(input.notes);
            let source_url = normalize_optional_text(input.source_url);

            let updated = tx.execute(
                "UPDATE cards
                 SET title = ?1, notes = ?2, source_url = ?3, updated_at = ?4
                 WHERE id = ?5",
                params![title, notes, source_url, now, input.id],
            )?;
            if updated == 0 {
                return Err(VaultError::NotFound(format!("Card {} not found", input.id)));
            }

            fetch_card_row(tx, &input.id)
        })
    }

    pub fn update_card_position(
        &self,
        input: UpdateCardPositionInput,
    ) -> Result<Card, VaultError> {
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
        let width = input.width.clamp(180.0, 640.0);
        let image_height = input.image_height.clamp(100.0, 600.0);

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
                            reindex_section_entries(tx, &sec_id)?;
                        }
                    }
                    Some(DeleteCardMode::DetachEntries) => {
                        let resolved_title = card
                            .title
                            .clone()
                            .or_else(|| card.source_url.clone())
                            .unwrap_or_else(|| "Untitled Card".to_string());
                        for (entry_id, _, entry_notes) in linked_entries {
                            let combined_notes =
                                match (card.notes.as_deref(), entry_notes.as_deref()) {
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
            queue_orphan_asset_cleanup(tx, effects, card.image_path.as_deref())?;
            Ok(())
        })
    }

    pub fn attach_image_bytes_to_card(
        &self,
        input: AttachImageBytesInput,
    ) -> Result<Card, VaultError> {
        if input.bytes.is_empty() {
            return Err(VaultError::Validation("Image data cannot be empty".into()));
        }
        let ext = normalize_image_extension(&input.extension)?;

        let trip_id: String = self.with_read(|conn| {
            conn.query_row(
                "SELECT trip_id FROM cards WHERE id = ?1",
                params![input.card_id],
                |row| row.get(0),
            )
            .map_err(|err| match err {
                rusqlite::Error::QueryReturnedNoRows => {
                    VaultError::NotFound(format!("Card {} not found", input.card_id))
                }
                other => VaultError::Db(other),
            })
        })?;

        let new_rel_path = self.write_trip_asset(&trip_id, &input.bytes, &ext)?;
        let now = Utc::now().to_rfc3339();

        let result = self.with_tx(|tx, effects| {
            let old_image_path: Option<String> = tx
                .query_row(
                    "SELECT image_path FROM cards WHERE id = ?1",
                    params![input.card_id],
                    |row| row.get(0),
                )
                .map_err(|err| match err {
                    rusqlite::Error::QueryReturnedNoRows => {
                        VaultError::NotFound(format!("Card {} not found", input.card_id))
                    }
                    other => VaultError::Db(other),
                })?;

            tx.execute(
                "UPDATE cards SET image_path = ?1, updated_at = ?2 WHERE id = ?3",
                params![new_rel_path, now, input.card_id],
            )?;

            queue_orphan_asset_cleanup(tx, effects, old_image_path.as_deref())?;

            fetch_card_row(tx, &input.card_id)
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

        self.with_tx(|tx, _effects| {
            ensure_trip_exists(tx, &input.trip_id)?;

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
        if !input.pos_x.is_finite() || !input.pos_y.is_finite() {
            return Err(VaultError::Validation(
                "Group position must be finite numbers".into(),
            ));
        }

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
        if let Some(w) = input.wrap_width {
            if !w.is_finite() || w < 120.0 {
                return Err(VaultError::Validation(
                    "Group wrap width must be at least 120px".into(),
                ));
            }
        }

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

        self.with_tx(|tx, _effects| {
            let existing = fetch_group_row(tx, &input.group_id)?;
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
                        reindex_group_children(tx, old_pid)?;
                    }
                }

                let mut target_children = list_group_direct_children(tx, target_parent_id)?;
                target_children
                    .retain(|c| !matches!(c, GroupChild::Group(id) if id == &existing.id));
                let insert_idx = input
                    .target_index
                    .unwrap_or(target_children.len())
                    .min(target_children.len());
                target_children.insert(insert_idx, GroupChild::Group(existing.id.clone()));
                write_group_child_order(tx, &target_children)?;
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
                    reindex_group_children(tx, old_pid)?;
                }
            }

            fetch_group_row(tx, &existing.id)
        })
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

        self.with_tx(|tx, _effects| {
            let existing = fetch_card_row(tx, &input.card_id)?;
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
                        reindex_group_children(tx, old_gid)?;
                    }
                }

                let mut target_children = list_group_direct_children(tx, target_group_id)?;
                target_children.retain(|c| !matches!(c, GroupChild::Card(id) if id == &existing.id));
                let insert_idx = input
                    .target_index
                    .unwrap_or(target_children.len())
                    .min(target_children.len());
                target_children.insert(insert_idx, GroupChild::Card(existing.id.clone()));
                write_group_child_order(tx, &target_children)?;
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
                    reindex_group_children(tx, old_gid)?;
                }
            }

            fetch_card_row(tx, &existing.id)
        })
    }

    pub fn delete_group(&self, group_id: &str) -> Result<(), VaultError> {
        self.with_tx(|tx, _effects| {
            let existing = fetch_group_row(tx, group_id)?;

            let direct_children = list_group_direct_children(tx, &existing.id)?;
            let now = Utc::now().to_rfc3339();

            if let Some(ref parent_id) = existing.parent_group_id {
                // Promote direct children into parent_id at the deleted group's position
                let mut parent_children = list_group_direct_children(tx, parent_id)?;
                let insert_pos = parent_children
                    .iter()
                    .position(|c| matches!(c, GroupChild::Group(id) if id == &existing.id))
                    .unwrap_or(parent_children.len());
                parent_children
                    .retain(|c| !matches!(c, GroupChild::Group(id) if id == &existing.id));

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
                write_group_child_order(tx, &parent_children)?;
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

            Ok(())
        })
    }
}

pub(super) fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub(super) fn load_cards(conn: &Connection, trip_id: &str) -> Result<Vec<Card>, VaultError> {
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
