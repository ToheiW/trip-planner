use tauri::State;

use crate::vault::{
    CreateStandaloneEntryInput, CreateTripInput, MoveScheduleEntryInput, ScheduleDay,
    ScheduleEntry, Section, Trip, UpdateScheduleEntryInput, UpdateTripInput, VaultService,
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
