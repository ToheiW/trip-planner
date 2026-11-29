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
            commands::create_section,
            commands::rename_section,
            commands::reorder_sections,
            commands::delete_section,
            commands::create_standalone_entry,
            commands::create_linked_entry,
            commands::update_schedule_entry,
            commands::delete_schedule_entry,
            commands::move_schedule_entry,
            commands::update_trip_camera,
            commands::list_cards,
            commands::create_card,
            commands::update_card,
            commands::update_card_position,
            commands::delete_card,
            commands::open_external_url,
            commands::read_clipboard_text,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
