pub mod commands;
pub mod vault;

pub fn run() {
    let vault_root =
        vault::VaultService::default_vault_root().expect("Failed to resolve ~/TripVault");
    let service = vault::VaultService::open(vault_root).expect("Failed to initialize Vault");

    tauri::Builder::default()
        .manage(service)
        .invoke_handler(tauri::generate_handler![
            commands::get_vault_path,
            commands::list_trips,
            commands::create_trip,
            commands::update_trip,
            commands::delete_trip,
            commands::get_trip_schedule_days,
            commands::reorder_days,
            commands::create_section,
            commands::rename_section,
            commands::reorder_sections,
            commands::delete_section,
            commands::create_standalone_entry,
            commands::update_schedule_entry,
            commands::delete_schedule_entry,
            commands::move_schedule_entry,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
