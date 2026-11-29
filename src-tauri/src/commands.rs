use tauri::State;

use crate::vault::{CreateTripInput, ScheduleDay, Trip, UpdateTripInput, VaultService};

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
