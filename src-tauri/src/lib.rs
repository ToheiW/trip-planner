pub mod commands;
pub mod mapview;
pub use trip_planner_core::{itinerary, vault};

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager, RunEvent};

pub const VAULT_CHANGED_EVENT: &str = "vault-changed";
const VAULT_POLL_INTERVAL: Duration = Duration::from_millis(750);

pub fn run() {
    let vault_root = boundary_vault_root().unwrap_or_else(|| {
        vault::VaultService::default_vault_root().expect("Failed to resolve ~/TripVault")
    });
    let service = vault::VaultService::open(vault_root).expect("Failed to initialize Vault");

    let builder = tauri::Builder::default();

    #[cfg(feature = "boundary-tests")]
    let builder = builder.plugin(tauri_plugin_wdio_webdriver::init());

    let stop_watcher = Arc::new(AtomicBool::new(false));
    let watcher_flag = Arc::clone(&stop_watcher);

    let app = builder
        .manage(service)
        .manage(mapview::NativeMapState::default())
        .setup(move |app| {
            spawn_vault_watcher(app.handle().clone(), Arc::clone(&watcher_flag));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_vault_path,
            commands::list_trips,
            commands::create_trip,
            commands::update_trip,
            commands::delete_trip,
            commands::get_trip_snapshot,
            commands::get_trip_schedule_days,
            commands::add_day,
            commands::list_categories,
            commands::create_category,
            commands::update_category,
            commands::delete_category,
            commands::reorder_days,
            commands::create_section,
            commands::rename_section,
            commands::reorder_sections,
            commands::delete_section,
            commands::create_standalone_entry,
            commands::create_linked_entry,
            commands::update_schedule_entry,
            commands::update_schedule_entry_travel_mode,
            commands::delete_schedule_entry,
            commands::move_schedule_entry,
            commands::update_trip_camera,
            commands::list_cards,
            commands::create_card,
            commands::update_card,
            commands::update_card_category,
            commands::update_card_price,
            commands::update_card_location,
            commands::search_locations,
            commands::get_cached_routes,
            commands::resolve_route,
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
            commands::sync_native_map,
            commands::hide_native_map,
            commands::fit_native_map,
            commands::focus_native_map_marker,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(move |handle, event| {
        if matches!(event, RunEvent::Exit | RunEvent::ExitRequested { .. }) {
            stop_watcher.store(true, Ordering::Relaxed);
            handle.state::<mapview::NativeMapState>().destroy();
        }
    });
}

fn poll_vault_version_changed(
    service: &vault::VaultService,
    last_version: &mut Option<i64>,
) -> bool {
    let Ok(current) = service.data_version() else {
        return false;
    };
    match *last_version {
        Some(prev) if current != prev => {
            *last_version = Some(current);
            true
        }
        None => {
            *last_version = Some(current);
            false
        }
        Some(_) => false,
    }
}

fn spawn_vault_watcher(app_handle: tauri::AppHandle, stop_flag: Arc<AtomicBool>) {
    let spawn_result = std::thread::Builder::new()
        .name("vault-change-watcher".into())
        .spawn(move || {
            let mut last_version = app_handle
                .state::<vault::VaultService>()
                .data_version()
                .ok();
            while !stop_flag.load(Ordering::Relaxed) {
                std::thread::sleep(VAULT_POLL_INTERVAL);
                if stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                let service = app_handle.state::<vault::VaultService>();
                if poll_vault_version_changed(service.inner(), &mut last_version) {
                    let _ = app_handle.emit(VAULT_CHANGED_EVENT, ());
                }
            }
        });
    if let Err(err) = spawn_result {
        eprintln!("Failed to spawn vault-change-watcher thread: {err}");
    }
}

fn boundary_vault_root() -> Option<std::path::PathBuf> {
    #[cfg(feature = "boundary-tests")]
    {
        return std::env::var_os("TRIP_PLANNER_BOUNDARY_VAULT_ROOT").map(std::path::PathBuf::from);
    }

    #[cfg(not(feature = "boundary-tests"))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_vault_version_changed_emits_only_on_external_commits() {
        let vault_root = std::env::temp_dir().join(format!(
            "trip-planner-watcher-test-{}",
            uuid::Uuid::new_v4()
        ));
        let desktop_vault = vault::VaultService::open(vault_root.clone()).unwrap();
        let external_vault = vault::VaultService::open(vault_root.clone()).unwrap();

        let mut last_version = None;
        // First poll seeds the baseline without emitting a spurious change
        assert!(!poll_vault_version_changed(&desktop_vault, &mut last_version));
        assert!(last_version.is_some());

        // Same-connection write must not report a change
        let trip = desktop_vault
            .create_trip(vault::CreateTripInput {
                title: "Palawan".into(),
                start_date: None,
                day_count: Some(2),
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
            })
            .unwrap();
        assert!(!poll_vault_version_changed(&desktop_vault, &mut last_version));

        // External write reports a change exactly once until another external write commits
        external_vault
            .create_card(vault::CreateCardInput {
                trip_id: trip.id,
                title: Some("El Nido".into()),
                notes: None,
                source_url: None,
                category_id: None,
                price_min_minor: None,
                price_max_minor: None,
                location: None,
                pos_x: 80.0,
                pos_y: 80.0,
            })
            .unwrap();
        assert!(poll_vault_version_changed(&desktop_vault, &mut last_version));
        assert!(!poll_vault_version_changed(&desktop_vault, &mut last_version));

        let _ = std::fs::remove_dir_all(&vault_root);
    }
}
