use std::process::Command;

use tauri::State;

use crate::vault::{
    Card, CreateCardInput, CreateGroupInput, CreateStandaloneEntryInput, CreateTripInput, Group,
    MoveCardInput, MoveGroupInput, MoveScheduleEntryInput, ScheduleDay, ScheduleEntry, Section,
    Trip, UpdateCardInput, UpdateCardPositionInput, UpdateGroupInput, UpdateGroupPositionInput,
    UpdateGroupWrapWidthInput, UpdateScheduleEntryInput, UpdateTripCameraInput, UpdateTripInput,
    VaultService,
};

#[tauri::command]
pub fn get_vault_path(vault: State<'_, VaultService>) -> Result<String, String> {
    Ok(vault.vault_root().to_string_lossy().into_owned())
}

#[tauri::command]
pub fn list_trips(vault: State<'_, VaultService>) -> Result<Vec<Trip>, String> {
    vault.list_trips().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_trip(
    vault: State<'_, VaultService>,
    input: CreateTripInput,
) -> Result<Trip, String> {
    vault.create_trip(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_trip(
    vault: State<'_, VaultService>,
    input: UpdateTripInput,
) -> Result<Trip, String> {
    vault.update_trip(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_trip(vault: State<'_, VaultService>, trip_id: String) -> Result<(), String> {
    vault.delete_trip(&trip_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_trip_schedule_days(
    vault: State<'_, VaultService>,
    trip_id: String,
) -> Result<Vec<ScheduleDay>, String> {
    vault
        .get_trip_schedule_days(&trip_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reorder_days(
    vault: State<'_, VaultService>,
    trip_id: String,
    day_ids: Vec<String>,
) -> Result<(), String> {
    vault
        .reorder_days(&trip_id, &day_ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_section(
    vault: State<'_, VaultService>,
    day_id: String,
    name: String,
) -> Result<Section, String> {
    vault.create_section(&day_id, &name).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn rename_section(
    vault: State<'_, VaultService>,
    section_id: String,
    name: String,
) -> Result<Section, String> {
    vault
        .rename_section(&section_id, &name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reorder_sections(
    vault: State<'_, VaultService>,
    day_id: String,
    section_ids: Vec<String>,
) -> Result<(), String> {
    vault
        .reorder_sections(&day_id, &section_ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_section(vault: State<'_, VaultService>, section_id: String) -> Result<(), String> {
    vault.delete_section(&section_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_standalone_entry(
    vault: State<'_, VaultService>,
    input: CreateStandaloneEntryInput,
) -> Result<ScheduleEntry, String> {
    vault
        .create_standalone_entry(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_schedule_entry(
    vault: State<'_, VaultService>,
    input: UpdateScheduleEntryInput,
) -> Result<ScheduleEntry, String> {
    vault
        .update_schedule_entry(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_schedule_entry(
    vault: State<'_, VaultService>,
    entry_id: String,
) -> Result<(), String> {
    vault
        .delete_schedule_entry(&entry_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn move_schedule_entry(
    vault: State<'_, VaultService>,
    input: MoveScheduleEntryInput,
) -> Result<(), String> {
    vault.move_schedule_entry(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_trip_camera(
    vault: State<'_, VaultService>,
    input: UpdateTripCameraInput,
) -> Result<Trip, String> {
    vault.update_trip_camera(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_cards(vault: State<'_, VaultService>, trip_id: String) -> Result<Vec<Card>, String> {
    vault.list_cards(&trip_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_card(
    vault: State<'_, VaultService>,
    input: CreateCardInput,
) -> Result<Card, String> {
    vault.create_card(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_card(
    vault: State<'_, VaultService>,
    input: UpdateCardInput,
) -> Result<Card, String> {
    vault.update_card(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_card_position(
    vault: State<'_, VaultService>,
    input: UpdateCardPositionInput,
) -> Result<Card, String> {
    vault.update_card_position(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_card(vault: State<'_, VaultService>, card_id: String) -> Result<(), String> {
    vault.delete_card(&card_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_groups(vault: State<'_, VaultService>, trip_id: String) -> Result<Vec<Group>, String> {
    vault.list_groups(&trip_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_group(
    vault: State<'_, VaultService>,
    input: CreateGroupInput,
) -> Result<Group, String> {
    vault.create_group(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_group(
    vault: State<'_, VaultService>,
    input: UpdateGroupInput,
) -> Result<Group, String> {
    vault.update_group(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_group_position(
    vault: State<'_, VaultService>,
    input: UpdateGroupPositionInput,
) -> Result<Group, String> {
    vault.update_group_position(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_group_wrap_width(
    vault: State<'_, VaultService>,
    input: UpdateGroupWrapWidthInput,
) -> Result<Group, String> {
    vault
        .update_group_wrap_width(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn move_group(
    vault: State<'_, VaultService>,
    input: MoveGroupInput,
) -> Result<Group, String> {
    vault.move_group(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn move_card(vault: State<'_, VaultService>, input: MoveCardInput) -> Result<Card, String> {
    vault.move_card(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_group(vault: State<'_, VaultService>, group_id: String) -> Result<(), String> {
    vault.delete_group(&group_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return Err("Only http:// and https:// URLs are supported".to_string());
    }
    Command::new("open")
        .arg(trimmed)
        .spawn()
        .map_err(|e| format!("Failed to open URL: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn read_clipboard_text() -> Result<Option<String>, String> {
    let output = Command::new("pbpaste")
        .output()
        .map_err(|e| format!("Failed to read clipboard: {e}"))?;
    if !output.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if text.trim().is_empty() {
        Ok(None)
    } else {
        Ok(Some(text))
    }
}
