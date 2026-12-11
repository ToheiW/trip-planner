use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::schedule::schedule_entry_display_title;
use super::types::{ScheduleDay, ScheduleEntry, VaultError};

pub const SAME_SPOT_THRESHOLD_METERS: f64 = 50.0;
pub const MAX_POLYLINE_POINTS: usize = 512;
const EARTH_RADIUS_METERS: f64 = 6_371_000.0;
const METERS_PER_MILE: f64 = 1_609.344;
const FEET_PER_METER: f64 = 3.280_839_895;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TravelMode {
    #[default]
    Driving,
    Transit,
    Walking,
}

impl TravelMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            TravelMode::Driving => "driving",
            TravelMode::Transit => "transit",
            TravelMode::Walking => "walking",
        }
    }

    pub fn parse_str(raw: &str) -> Result<Self, VaultError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "driving" => Ok(TravelMode::Driving),
            "transit" => Ok(TravelMode::Transit),
            "walking" => Ok(TravelMode::Walking),
            other => Err(VaultError::Validation(format!(
                "Invalid travel mode '{other}'; expected 'driving', 'transit', or 'walking'"
            ))),
        }
    }
}

impl fmt::Display for TravelMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DistanceUnit {
    #[default]
    Km,
    Mi,
}

impl DistanceUnit {
    pub fn as_str(&self) -> &'static str {
        match self {
            DistanceUnit::Km => "km",
            DistanceUnit::Mi => "mi",
        }
    }

    pub fn parse_str(raw: &str) -> Result<Self, VaultError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "km" => Ok(DistanceUnit::Km),
            "mi" => Ok(DistanceUnit::Mi),
            other => Err(VaultError::Validation(format!(
                "Invalid distance unit '{other}'; expected 'km' or 'mi'"
            ))),
        }
    }
}

impl fmt::Display for DistanceUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub name: String,
    pub address: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocationSearchRegion {
    pub center_lat: f64,
    pub center_lng: f64,
    pub span_lat_delta: f64,
    pub span_lng_delta: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocationSearchResult {
    pub name: String,
    pub address: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RouteSource {
    SameSpot,
    Cache,
    Mapkit,
    StraightLineFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteCacheKey {
    pub origin_lat_e5: i64,
    pub origin_lng_e5: i64,
    pub dest_lat_e5: i64,
    pub dest_lng_e5: i64,
    pub travel_mode: TravelMode,
}

impl RouteCacheKey {
    pub fn from_coords(
        origin_lat: f64,
        origin_lng: f64,
        dest_lat: f64,
        dest_lng: f64,
        travel_mode: TravelMode,
    ) -> Self {
        Self {
            origin_lat_e5: quantize_coord_e5(origin_lat),
            origin_lng_e5: quantize_coord_e5(origin_lng),
            dest_lat_e5: quantize_coord_e5(dest_lat),
            dest_lng_e5: quantize_coord_e5(dest_lng),
            travel_mode,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoutePairQuery {
    pub origin_lat: f64,
    pub origin_lng: f64,
    pub dest_lat: f64,
    pub dest_lng: f64,
    pub travel_mode: TravelMode,
    #[serde(default)]
    pub include_polyline: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RouteEstimate {
    pub origin_lat_e5: i64,
    pub origin_lng_e5: i64,
    pub dest_lat_e5: i64,
    pub dest_lng_e5: i64,
    pub travel_mode: TravelMode,
    pub distance_meters: i64,
    pub duration_seconds: Option<i64>,
    pub source: RouteSource,
    pub fetched_at: Option<String>,
    #[serde(default)]
    pub polyline: Option<Vec<[f64; 2]>>,
}

impl RouteEstimate {
    pub fn cache_key(&self) -> RouteCacheKey {
        RouteCacheKey {
            origin_lat_e5: self.origin_lat_e5,
            origin_lng_e5: self.origin_lng_e5,
            dest_lat_e5: self.dest_lat_e5,
            dest_lng_e5: self.dest_lng_e5,
            travel_mode: self.travel_mode,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TravelLeg {
    pub day_id: String,
    pub from_entry_id: String,
    pub from_title: String,
    pub from_section_id: String,
    pub to_entry_id: String,
    pub to_title: String,
    pub to_section_id: String,
    pub crosses_section: bool,
    pub origin: Location,
    pub destination: Location,
    pub travel_mode: TravelMode,
    pub is_mode_override: bool,
    pub distance_meters: i64,
    pub duration_seconds: Option<i64>,
    pub is_estimate: bool,
    pub is_same_spot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayTravelSummary {
    pub day_id: String,
    pub leg_count: usize,
    pub total_distance_meters: i64,
    pub total_duration_seconds: i64,
    pub routed_leg_count: usize,
    pub estimated_leg_count: usize,
    pub has_estimates: bool,
    pub legs: Vec<TravelLeg>,
}

pub fn validate_location(location: Location) -> Result<Location, VaultError> {
    let name = location.name.trim().to_string();
    if name.is_empty() {
        return Err(VaultError::Validation(
            "Location name cannot be empty".into(),
        ));
    }
    if !location.latitude.is_finite() || !(-90.0..=90.0).contains(&location.latitude) {
        return Err(VaultError::Validation(
            "Location latitude must be a finite number between -90 and 90".into(),
        ));
    }
    if !location.longitude.is_finite() || !(-180.0..=180.0).contains(&location.longitude) {
        return Err(VaultError::Validation(
            "Location longitude must be a finite number between -180 and 180".into(),
        ));
    }
    let address = location
        .address
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty());

    Ok(Location {
        name,
        address,
        latitude: location.latitude,
        longitude: location.longitude,
    })
}

pub fn validate_optional_location(
    location: Option<Location>,
) -> Result<Option<Location>, VaultError> {
    match location {
        None => Ok(None),
        Some(loc) => validate_location(loc).map(Some),
    }
}

pub fn validate_coordinates(lat: f64, lng: f64) -> Result<(), VaultError> {
    if !lat.is_finite() || !(-90.0..=90.0).contains(&lat) {
        return Err(VaultError::Validation(
            "Latitude must be a finite number between -90 and 90".into(),
        ));
    }
    if !lng.is_finite() || !(-180.0..=180.0).contains(&lng) {
        return Err(VaultError::Validation(
            "Longitude must be a finite number between -180 and 180".into(),
        ));
    }
    Ok(())
}

pub(super) fn location_from_columns(
    name: Option<String>,
    address: Option<String>,
    lat: Option<f64>,
    lng: Option<f64>,
) -> Option<Location> {
    match (name, lat, lng) {
        (Some(name), Some(latitude), Some(longitude)) => Some(Location {
            name,
            address,
            latitude,
            longitude,
        }),
        _ => None,
    }
}

pub fn quantize_coord_e5(value: f64) -> i64 {
    (value * 100_000.0).round() as i64
}

/// Validates, filters, and deterministically bounds a route polyline's point count.
/// Returns `None` if fewer than 2 valid coordinates remain.
pub fn normalize_polyline(points: Vec<[f64; 2]>) -> Option<Vec<[f64; 2]>> {
    let valid: Vec<[f64; 2]> = points
        .into_iter()
        .filter(|[lat, lng]| {
            lat.is_finite()
                && lng.is_finite()
                && (-90.0..=90.0).contains(lat)
                && (-180.0..=180.0).contains(lng)
        })
        .collect();

    if valid.len() < 2 {
        return None;
    }

    if valid.len() <= MAX_POLYLINE_POINTS {
        return Some(valid);
    }

    // Deterministic uniform downsampling preserving exact start and end coordinates.
    let last_idx = valid.len() - 1;
    let max_idx = MAX_POLYLINE_POINTS - 1;
    let mut sampled = Vec::with_capacity(MAX_POLYLINE_POINTS);
    for i in 0..MAX_POLYLINE_POINTS {
        let src_idx = (i * last_idx) / max_idx;
        sampled.push(valid[src_idx]);
    }
    Some(sampled)
}

pub fn serialize_polyline(points: &[[f64; 2]]) -> Result<String, VaultError> {
    serde_json::to_string(points)
        .map_err(|e| VaultError::Internal(format!("Failed to serialize route polyline: {e}")))
}

pub fn parse_polyline_json(raw: Option<String>) -> Option<Vec<[f64; 2]>> {
    let json = raw?;
    let trimmed = json.trim();
    if trimmed.is_empty() {
        return None;
    }
    serde_json::from_str::<Vec<[f64; 2]>>(trimmed)
        .ok()
        .and_then(normalize_polyline)
}

pub fn haversine_meters(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    let d_lat = (lat2 - lat1).to_radians();
    let d_lng = (lng2 - lng1).to_radians();
    let lat1_rad = lat1.to_radians();
    let lat2_rad = lat2.to_radians();

    let sin_half_lat = (d_lat / 2.0).sin();
    let sin_half_lng = (d_lng / 2.0).sin();
    let a = sin_half_lat * sin_half_lat
        + lat1_rad.cos() * lat2_rad.cos() * sin_half_lng * sin_half_lng;
    let c = 2.0 * a.sqrt().min(1.0).asin();
    EARTH_RADIUS_METERS * c
}

pub fn is_same_spot(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> bool {
    haversine_meters(lat1, lng1, lat2, lng2) < SAME_SPOT_THRESHOLD_METERS
}

pub fn build_apple_maps_url(location: &Location) -> String {
    let encoded_name = percent_encode_query_component(&location.name);
    format!(
        "https://maps.apple.com/?ll={:.6},{:.6}&q={}",
        location.latitude, location.longitude, encoded_name
    )
}

fn percent_encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    out
}

pub fn format_distance(meters: f64, unit: DistanceUnit) -> String {
    if !meters.is_finite() || meters < SAME_SPOT_THRESHOLD_METERS {
        return "Same spot".to_string();
    }
    match unit {
        DistanceUnit::Km => {
            if meters < 1000.0 {
                let rounded = ((meters / 10.0).round() as i64) * 10;
                if rounded >= 1000 {
                    "1.0 km".to_string()
                } else {
                    format!("{rounded} m")
                }
            } else {
                let km = meters / 1000.0;
                if km < 10.0 {
                    let one_dec = (km * 10.0).round() / 10.0;
                    if one_dec >= 10.0 {
                        "10 km".to_string()
                    } else {
                        format!("{one_dec:.1} km")
                    }
                } else {
                    format!("{} km", km.round() as i64)
                }
            }
        }
        DistanceUnit::Mi => {
            let miles = meters / METERS_PER_MILE;
            if miles < 0.1 {
                let feet = meters * FEET_PER_METER;
                let rounded = (((feet / 50.0).round() as i64) * 50).max(50);
                format!("{rounded} ft")
            } else if miles < 10.0 {
                let one_dec = (miles * 10.0).round() / 10.0;
                if one_dec >= 10.0 {
                    "10 mi".to_string()
                } else {
                    format!("{one_dec:.1} mi")
                }
            } else {
                format!("{} mi", miles.round() as i64)
            }
        }
    }
}

pub fn format_duration(seconds: i64) -> String {
    let clamped = seconds.max(0);
    if clamped < 60 {
        return "< 1 min".to_string();
    }
    let total_minutes = (clamped + 30) / 60;
    if total_minutes < 60 {
        return format!("{total_minutes} min");
    }
    let hours = total_minutes / 60;
    let mins = total_minutes % 60;
    if mins == 0 {
        format!("{hours}h")
    } else {
        format!("{hours}h {mins}m")
    }
}

pub fn resolve_effective_entry_location(entry: &ScheduleEntry) -> Option<&Location> {
    if entry.card_id.is_some() {
        entry
            .linked_card
            .as_ref()
            .and_then(|card| card.location.as_ref())
    } else {
        entry.location.as_ref()
    }
}

pub fn compute_day_travel_summary(
    day: &ScheduleDay,
    default_mode: TravelMode,
    cached_routes: &HashMap<RouteCacheKey, RouteEstimate>,
) -> DayTravelSummary {
    let mut legs = Vec::new();
    let mut prev: Option<(&ScheduleEntry, &Location, &str)> = None;

    for section in &day.sections {
        for entry in &section.entries {
            let Some(location) = resolve_effective_entry_location(entry) else {
                continue;
            };

            if let Some((prev_entry, prev_loc, prev_section_id)) = prev {
                let travel_mode = entry.travel_mode_override.unwrap_or(default_mode);
                let is_mode_override = entry.travel_mode_override.is_some();
                let straight_meters = haversine_meters(
                    prev_loc.latitude,
                    prev_loc.longitude,
                    location.latitude,
                    location.longitude,
                );

                let (distance_meters, duration_seconds, is_estimate, is_same_spot_leg) =
                    if straight_meters < SAME_SPOT_THRESHOLD_METERS {
                        (0_i64, Some(0_i64), false, true)
                    } else {
                        let key = RouteCacheKey::from_coords(
                            prev_loc.latitude,
                            prev_loc.longitude,
                            location.latitude,
                            location.longitude,
                            travel_mode,
                        );
                        if let Some(cached) = cached_routes.get(&key) {
                            match cached.source {
                                RouteSource::SameSpot => (0_i64, Some(0_i64), false, true),
                                RouteSource::Cache | RouteSource::Mapkit => (
                                    cached.distance_meters,
                                    cached.duration_seconds,
                                    cached.duration_seconds.is_none(),
                                    false,
                                ),
                                RouteSource::StraightLineFallback => {
                                    (straight_meters.round() as i64, None, true, false)
                                }
                            }
                        } else {
                            (straight_meters.round() as i64, None, true, false)
                        }
                    };

                legs.push(TravelLeg {
                    day_id: day.id.clone(),
                    from_entry_id: prev_entry.id.clone(),
                    from_title: schedule_entry_display_title(prev_entry).to_string(),
                    from_section_id: prev_section_id.to_string(),
                    to_entry_id: entry.id.clone(),
                    to_title: schedule_entry_display_title(entry).to_string(),
                    to_section_id: section.id.clone(),
                    crosses_section: prev_section_id != section.id,
                    origin: prev_loc.clone(),
                    destination: location.clone(),
                    travel_mode,
                    is_mode_override,
                    distance_meters,
                    duration_seconds,
                    is_estimate,
                    is_same_spot: is_same_spot_leg,
                });
            }

            prev = Some((entry, location, section.id.as_str()));
        }
    }

    let mut total_distance_meters = 0_i64;
    let mut total_duration_seconds = 0_i64;
    let mut routed_leg_count = 0_usize;
    let mut estimated_leg_count = 0_usize;

    for leg in &legs {
        total_distance_meters = total_distance_meters.saturating_add(leg.distance_meters);
        if let Some(secs) = leg.duration_seconds {
            total_duration_seconds = total_duration_seconds.saturating_add(secs);
        }
        if leg.is_estimate {
            estimated_leg_count += 1;
        } else if !leg.is_same_spot {
            routed_leg_count += 1;
        }
    }

    DayTravelSummary {
        day_id: day.id.clone(),
        leg_count: legs.len(),
        total_distance_meters,
        total_duration_seconds,
        routed_leg_count,
        estimated_leg_count,
        has_estimates: estimated_leg_count > 0,
        legs,
    }
}

pub fn compute_trip_travel_summaries(
    days: &[ScheduleDay],
    default_mode: TravelMode,
    cached_routes: &HashMap<RouteCacheKey, RouteEstimate>,
) -> Vec<DayTravelSummary> {
    days.iter()
        .map(|day| compute_day_travel_summary(day, default_mode, cached_routes))
        .collect()
}
