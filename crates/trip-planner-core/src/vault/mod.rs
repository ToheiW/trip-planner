mod assets;
mod bounds;
mod budget;
mod canvas;
mod categories;
mod db;
pub mod layout;
mod location;
mod mapkit;
mod routes;
mod schedule;
mod trips;
mod types;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;

pub use assets::{
    absolutize_path, decode_image_with_limits, expand_tilde_path, read_validated_image_file,
    resolve_vault_asset_path, MAX_IMAGE_DECODE_ALLOC_BYTES, MAX_IMAGE_DIMENSION,
    MAX_IMAGE_FILE_BYTES,
};
pub use budget::{
    compute_day_budget, compute_section_budget, compute_trip_budget_summary,
    evaluate_budget_status, normalize_and_validate_currency, resolve_effective_entry_category_id,
    resolve_effective_entry_price, validate_budget_minor, validate_price_bounds, BudgetRollup,
    BudgetStatus, CategoryBudgetSummary, DayBudgetSummary, EffectiveEntryPrice, PriceRange,
    SectionBudgetSummary, TripBudgetSummary, DEFAULT_TRIP_CURRENCY, MAX_MONETARY_MINOR,
};
pub use canvas::{
    card_display_title, validate_image_fit, validate_pastel_group_color, VALID_GROUP_COLORS,
};
pub use categories::{validate_category_color, DEFAULT_CATEGORIES};
pub use location::{
    build_apple_maps_url, compute_day_travel_summary, compute_trip_travel_summaries,
    format_distance, format_duration, haversine_meters, is_same_spot, normalize_polyline,
    quantize_coord_e5, resolve_effective_entry_location, validate_coordinates, validate_location,
    validate_optional_location, DayTravelSummary, DistanceUnit, Location, LocationSearchRegion,
    LocationSearchResult, RouteCacheKey, RouteEstimate, RoutePairQuery, RouteSource, TravelLeg,
    TravelMode, MAX_POLYLINE_POINTS, SAME_SPOT_THRESHOLD_METERS,
};
pub use mapkit::{default_map_provider, MapError, MapProvider, MapRouteResult, StubMapProvider};
#[cfg(target_os = "macos")]
pub use mapkit::NativeMapKitProvider;
pub use schedule::schedule_entry_display_title;
pub use types::*;

pub struct VaultService {
    pub(super) vault_root: PathBuf,
    pub(super) conn: Mutex<Connection>,
    pub(super) map_provider: Arc<dyn MapProvider>,
}

impl VaultService {
    pub fn default_vault_root() -> Result<PathBuf, VaultError> {
        let home = dirs::home_dir()
            .ok_or_else(|| VaultError::Internal("Could not resolve home directory".into()))?;
        Ok(home.join("TripVault"))
    }

    pub fn open(vault_root: PathBuf) -> Result<Self, VaultError> {
        Self::open_with_map_provider(vault_root, default_map_provider())
    }

    pub fn open_with_map_provider(
        vault_root: PathBuf,
        map_provider: Arc<dyn MapProvider>,
    ) -> Result<Self, VaultError> {
        let vault_root = absolutize_path(vault_root)?;
        fs::create_dir_all(&vault_root)?;
        fs::create_dir_all(vault_root.join("assets"))?;

        let db_path = vault_root.join("trip_planner.db");
        let conn = db::open_connection(&db_path)?;

        Ok(Self {
            vault_root,
            conn: Mutex::new(conn),
            map_provider,
        })
    }

    pub fn map_provider(&self) -> &Arc<dyn MapProvider> {
        &self.map_provider
    }

    pub fn vault_root(&self) -> &PathBuf {
        &self.vault_root
    }

    pub fn trip_assets_dir(&self, trip_id: &str) -> PathBuf {
        assets::trip_assets_dir_for(&self.vault_root, trip_id)
    }
}
