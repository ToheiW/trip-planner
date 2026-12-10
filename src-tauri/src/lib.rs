pub mod commands;
pub use trip_planner_core::{itinerary, vault};

pub fn run() {
    let vault_root = boundary_vault_root().unwrap_or_else(|| {
        vault::VaultService::default_vault_root().expect("Failed to resolve ~/TripVault")
    });
    let service = vault::VaultService::open(vault_root).expect("Failed to initialize Vault");

    let builder = tauri::Builder::default();

    #[cfg(feature = "boundary-tests")]
    let builder = builder.plugin(tauri_plugin_wdio_webdriver::init());

    builder
        .manage(service)
        .invoke_handler(tauri::generate_handler![
            commands::get_vault_path,
            commands::list_trips,
            commands::create_trip,
            commands::update_trip,
            commands::delete_trip,
            commands::get_trip_snapshot,
            commands::get_trip_schedule_days,
            commands::reorder_days,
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
            commands::create_card_from_image_bytes,
            commands::create_card_from_image_file,
            commands::attach_image_bytes_to_card,
            commands::attach_image_file_to_card,
            commands::update_card_image_fit,
            commands::update_card_size,
            commands::list_groups,
            commands::create_group,
            commands::update_group,
            commands::update_group_position,
            commands::update_group_wrap_width,
            commands::move_group,
            commands::move_card,
            commands::delete_group,
            commands::open_external_url,
            commands::read_clipboard_text,
            commands::read_clipboard_image,
            commands::pick_image_files,
            commands::save_itinerary_html,
            commands::print_itinerary_pdf,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn boundary_vault_root() -> Option<std::path::PathBuf> {
    #[cfg(feature = "boundary-tests")]
    {
        return std::env::var_os("TRIP_PLANNER_BOUNDARY_VAULT_ROOT").map(std::path::PathBuf::from);
    }

    #[cfg(not(feature = "boundary-tests"))]
    None
}
