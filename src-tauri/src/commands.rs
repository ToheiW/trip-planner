use std::fs;
use std::process::Command;

use serde::Serialize;
use tauri::State;
use uuid::Uuid;

use crate::mapview::{NativeMapRegion, NativeMapState, NativeMapSyncInput};
use crate::vault::{
    haversine_meters, normalize_polyline, validate_coordinates, AttachImageBytesInput,
    AttachImageFileInput, Card, Category, CreateCardFromImageBytesInput,
    CreateCardFromImageFileInput, CreateCardInput, CreateCategoryInput, CreateGroupInput,
    CreateLinkedEntryInput, CreateStandaloneEntryInput, CreateTripInput, DeleteCardMode, Group,
    LocationSearchRegion, LocationSearchResult, MoveCardInput, MoveGroupInput,
    MoveScheduleEntryInput, RouteCacheKey, RouteEstimate, RoutePairQuery, RouteSource,
    ScheduleDay, ScheduleEntry, Section, TravelMode, Trip, TripSnapshot,
    UpdateCardCategoryInput, UpdateCardImageFitInput, UpdateCardInput, UpdateCardLocationInput,
    UpdateCardPositionInput, UpdateCardPriceInput, UpdateCardSizeInput, UpdateCategoryInput,
    UpdateGroupInput, UpdateGroupPositionInput, UpdateGroupWrapWidthInput,
    UpdateScheduleEntryInput, UpdateScheduleEntryTravelModeInput, UpdateTripCameraInput,
    UpdateTripInput, VaultService,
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
pub fn get_trip_snapshot(
    vault: State<'_, VaultService>,
    trip_id: String,
) -> Result<TripSnapshot, String> {
    vault.get_trip_snapshot(&trip_id).map_err(|e| e.to_string())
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
pub fn add_day(vault: State<'_, VaultService>, trip_id: String) -> Result<ScheduleDay, String> {
    vault.add_day(&trip_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_categories(
    vault: State<'_, VaultService>,
    trip_id: String,
) -> Result<Vec<Category>, String> {
    vault.list_categories(&trip_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_category(
    vault: State<'_, VaultService>,
    input: CreateCategoryInput,
) -> Result<Category, String> {
    vault.create_category(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_category(
    vault: State<'_, VaultService>,
    input: UpdateCategoryInput,
) -> Result<Category, String> {
    vault.update_category(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_category(
    vault: State<'_, VaultService>,
    category_id: String,
) -> Result<(), String> {
    vault
        .delete_category(&category_id)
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
pub fn create_linked_entry(
    vault: State<'_, VaultService>,
    input: CreateLinkedEntryInput,
) -> Result<ScheduleEntry, String> {
    vault.create_linked_entry(input).map_err(|e| e.to_string())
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
pub fn update_schedule_entry_travel_mode(
    vault: State<'_, VaultService>,
    input: UpdateScheduleEntryTravelModeInput,
) -> Result<ScheduleEntry, String> {
    vault
        .update_schedule_entry_travel_mode(input)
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
pub fn update_card_category(
    vault: State<'_, VaultService>,
    input: UpdateCardCategoryInput,
) -> Result<Card, String> {
    vault
        .update_card_category(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_card_price(
    vault: State<'_, VaultService>,
    input: UpdateCardPriceInput,
) -> Result<Card, String> {
    vault.update_card_price(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_card_location(
    vault: State<'_, VaultService>,
    input: UpdateCardLocationInput,
) -> Result<Card, String> {
    vault.update_card_location(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_locations(
    vault: State<'_, VaultService>,
    query: String,
    region: Option<LocationSearchRegion>,
) -> Result<Vec<LocationSearchResult>, String> {
    let trimmed = query.trim().to_string();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(ref r) = region {
        validate_coordinates(r.center_lat, r.center_lng).map_err(|e| e.to_string())?;
        if !r.span_lat_delta.is_finite() || !r.span_lng_delta.is_finite() {
            return Err("Search region span deltas must be finite numbers".into());
        }
    }
    let provider = vault.map_provider().clone();
    tauri::async_runtime::spawn_blocking(move || {
        provider
            .search_locations(&trimmed, region.as_ref())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Location search task failed: {e}"))?
}

#[tauri::command]
pub fn get_cached_routes(
    vault: State<'_, VaultService>,
    queries: Vec<RoutePairQuery>,
) -> Result<Vec<RouteEstimate>, String> {
    vault.get_cached_routes(&queries).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn resolve_route(
    vault: State<'_, VaultService>,
    query: RoutePairQuery,
) -> Result<RouteEstimate, String> {
    let wants_polyline = query.include_polyline && query.travel_mode != TravelMode::Transit;
    let cached_legacy = match vault
        .lookup_cached_or_same_spot(&query)
        .map_err(|e| e.to_string())?
    {
        Some(hit)
            if hit.source == RouteSource::SameSpot
                || !wants_polyline
                || hit.polyline.is_some() =>
        {
            return Ok(hit);
        }
        other => other,
    };

    let key = RouteCacheKey::from_coords(
        query.origin_lat,
        query.origin_lng,
        query.dest_lat,
        query.dest_lng,
        query.travel_mode,
    );
    let provider = vault.map_provider().clone();
    let query_clone = query.clone();
    let route_result = tauri::async_runtime::spawn_blocking(move || {
        provider.calculate_route(
            query_clone.origin_lat,
            query_clone.origin_lng,
            query_clone.dest_lat,
            query_clone.dest_lng,
            query_clone.travel_mode,
            wants_polyline,
        )
    })
    .await
    .map_err(|e| format!("Route resolution task failed: {e}"))?;

    match route_result {
        Ok(res) => {
            let polyline = if query.travel_mode == TravelMode::Transit {
                None
            } else {
                res.polyline.and_then(normalize_polyline)
            };
            if let Some(cached) = cached_legacy {
                if polyline.is_none() {
                    return Ok(cached);
                }
            }
            vault
                .store_cached_route_with_polyline(
                    key,
                    res.distance_meters,
                    res.duration_seconds,
                    polyline,
                )
                .map_err(|e| e.to_string())
        }
        Err(_) => {
            if let Some(cached) = cached_legacy {
                return Ok(cached);
            }
            let straight_meters = haversine_meters(
                query.origin_lat,
                query.origin_lng,
                query.dest_lat,
                query.dest_lng,
            );
            Ok(RouteEstimate {
                origin_lat_e5: key.origin_lat_e5,
                origin_lng_e5: key.origin_lng_e5,
                dest_lat_e5: key.dest_lat_e5,
                dest_lng_e5: key.dest_lng_e5,
                travel_mode: key.travel_mode,
                distance_meters: straight_meters.round() as i64,
                duration_seconds: None,
                source: RouteSource::StraightLineFallback,
                fetched_at: None,
                polyline: None,
            })
        }
    }
}

#[tauri::command]
pub fn update_card_position(
    vault: State<'_, VaultService>,
    input: UpdateCardPositionInput,
) -> Result<Card, String> {
    vault.update_card_position(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_card(
    vault: State<'_, VaultService>,
    card_id: String,
    mode: Option<DeleteCardMode>,
) -> Result<(), String> {
    vault.delete_card(&card_id, mode).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_card_from_image_bytes(
    vault: State<'_, VaultService>,
    input: CreateCardFromImageBytesInput,
) -> Result<Card, String> {
    vault
        .create_card_from_image_bytes(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_card_from_image_file(
    vault: State<'_, VaultService>,
    input: CreateCardFromImageFileInput,
) -> Result<Card, String> {
    vault
        .create_card_from_image_file(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn attach_image_bytes_to_card(
    vault: State<'_, VaultService>,
    input: AttachImageBytesInput,
) -> Result<Card, String> {
    vault
        .attach_image_bytes_to_card(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn attach_image_file_to_card(
    vault: State<'_, VaultService>,
    input: AttachImageFileInput,
) -> Result<Card, String> {
    vault
        .attach_image_file_to_card(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_card_image_fit(
    vault: State<'_, VaultService>,
    input: UpdateCardImageFitInput,
) -> Result<Card, String> {
    vault.update_card_image_fit(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_card_size(
    vault: State<'_, VaultService>,
    input: UpdateCardSizeInput,
) -> Result<Card, String> {
    vault.update_card_size(input).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardImage {
    pub bytes: Vec<u8>,
    pub extension: String,
}

#[tauri::command]
pub fn read_clipboard_image() -> Result<Option<ClipboardImage>, String> {
    let temp_path = std::env::temp_dir().join(format!("tp-clip-{}.png", Uuid::new_v4()));
    let path_str = temp_path.to_string_lossy().replace('"', "\\\"");
    let script = format!(
        "try\n\
            set imgData to the clipboard as «class PNGf»\n\
            set f to open for access POSIX file \"{path_str}\" with write permission\n\
            set eof of f to 0\n\
            write imgData to f\n\
            close access f\n\
            return \"ok\"\n\
        on error\n\
            try\n\
                close access POSIX file \"{path_str}\"\n\
            end try\n\
            return \"none\"\n\
        end try"
    );

    let output = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|e| format!("Failed to read clipboard image: {e}"))?;

    if !output.status.success() {
        let _ = fs::remove_file(&temp_path);
        return Ok(None);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    if stdout.trim() != "ok" || !temp_path.exists() {
        let _ = fs::remove_file(&temp_path);
        return Ok(None);
    }

    let bytes = fs::read(&temp_path).map_err(|e| format!("Failed to read temp image: {e}"))?;
    let _ = fs::remove_file(&temp_path);
    if bytes.is_empty() {
        return Ok(None);
    }

    Ok(Some(ClipboardImage {
        bytes,
        extension: "png".to_string(),
    }))
}

#[tauri::command]
pub fn pick_image_files(multiple: bool) -> Result<Vec<String>, String> {
    let script = if multiple {
        "try\n\
            set chosen to choose file of type {\"public.image\"} with multiple selections allowed\n\
            set out to \"\"\n\
            repeat with f in chosen\n\
                set out to out & POSIX path of f & linefeed\n\
            end repeat\n\
            return out\n\
        on error number -128\n\
            return \"\"\n\
        end try"
    } else {
        "try\n\
            set chosen to choose file of type {\"public.image\"}\n\
            return POSIX path of chosen\n\
        on error number -128\n\
            return \"\"\n\
        end try"
    };

    let output = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|e| format!("Failed to open file picker: {e}"))?;

    if !output.status.success() {
        return Ok(Vec::new());
    }

    let paths = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    Ok(paths)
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

#[tauri::command]
pub fn save_itinerary_html(
    vault: State<'_, VaultService>,
    trip_id: String,
    include_backup_ideas: bool,
    include_budget: Option<bool>,
    default_filename: String,
) -> Result<Option<String>, String> {
    let html = vault
        .export_itinerary_html(&trip_id, include_backup_ideas, include_budget.unwrap_or(false))
        .map_err(|e| e.to_string())?;

    let safe_name: String = default_filename
        .chars()
        .map(|c| match c {
            '"' | '\\' | '/' | ':' => '-',
            _ => c,
        })
        .collect();
    let safe_name = if safe_name.trim().is_empty() {
        "itinerary.html".to_string()
    } else if safe_name.to_lowercase().ends_with(".html") {
        safe_name
    } else {
        format!("{safe_name}.html")
    };

    let script = format!(
        "try\n\
            set chosen to choose file name with prompt \"Export Shareable Itinerary\" default name \"{safe_name}\"\n\
            return POSIX path of chosen\n\
        on error number -128\n\
            return \"\"\n\
        end try"
    );

    let output = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|e| format!("Failed to open Save dialog: {e}"))?;

    if !output.status.success() {
        return Ok(None);
    }

    let chosen_path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if chosen_path.is_empty() {
        return Ok(None);
    }

    let final_path = if chosen_path.to_lowercase().ends_with(".html")
        || chosen_path.to_lowercase().ends_with(".htm")
    {
        chosen_path
    } else {
        format!("{chosen_path}.html")
    };

    fs::write(&final_path, html.as_bytes())
        .map_err(|e| format!("Failed to write itinerary HTML: {e}"))?;

    Ok(Some(final_path))
}

#[tauri::command]
pub fn print_itinerary_pdf(
    vault: State<'_, VaultService>,
    app: tauri::AppHandle,
    trip_id: String,
    include_backup_ideas: bool,
    include_budget: Option<bool>,
) -> Result<(), String> {
    let html = vault
        .export_itinerary_html(&trip_id, include_backup_ideas, include_budget.unwrap_or(false))
        .map_err(|e| e.to_string())?;

    let temp_path = std::env::temp_dir().join(format!("tp-itinerary-{}.html", Uuid::new_v4()));
    let print_html = html.replace(
        "</body>",
        "<script>window.addEventListener('load', () => { setTimeout(() => window.print(), 150); });</script>\n</body>",
    );
    fs::write(&temp_path, print_html.as_bytes())
        .map_err(|e| format!("Failed to write temporary print HTML: {e}"))?;

    let file_url = tauri::Url::from_file_path(&temp_path)
        .map_err(|_| "Failed to construct file URL for print preview".to_string())?;

    let label = format!("itinerary-print-{}", Uuid::new_v4());
    let window = tauri::WebviewWindowBuilder::new(
        &app,
        label,
        tauri::WebviewUrl::External(file_url),
    )
    .title("Print Itinerary")
    .inner_size(860.0, 960.0)
    .visible(true)
    .build()
    .map_err(|e| format!("Failed to open print window: {e}"))?;

    let _ = window.set_focus();
    Ok(())
}

#[tauri::command]
pub fn sync_native_map(
    window: tauri::WebviewWindow,
    map_state: State<'_, NativeMapState>,
    input: NativeMapSyncInput,
) -> Result<(), String> {
    map_state.sync(&window, input)
}

#[tauri::command]
pub fn hide_native_map(
    window: tauri::WebviewWindow,
    map_state: State<'_, NativeMapState>,
) -> Result<(), String> {
    map_state.hide(&window)
}

#[tauri::command]
pub fn fit_native_map(
    window: tauri::WebviewWindow,
    map_state: State<'_, NativeMapState>,
    region: NativeMapRegion,
    animated: bool,
) -> Result<(), String> {
    map_state.fit_region(&window, region, animated)
}

#[tauri::command]
pub fn focus_native_map_marker(
    window: tauri::WebviewWindow,
    map_state: State<'_, NativeMapState>,
    marker_id: String,
    latitude: f64,
    longitude: f64,
    animated: bool,
) -> Result<(), String> {
    map_state.focus_marker(&window, marker_id, latitude, longitude, animated)
}
