use std::sync::Arc;

use thiserror::Error;

use super::location::{
    haversine_meters, LocationSearchRegion, LocationSearchResult, TravelMode,
};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MapError {
    #[error("Map search/routing unavailable: {0}")]
    Unavailable(String),
    #[error("Map request timed out: {0}")]
    Timeout(String),
    #[error("Invalid map request: {0}")]
    InvalidInput(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapRouteResult {
    pub distance_meters: i64,
    pub duration_seconds: i64,
    pub polyline: Option<Vec<[f64; 2]>>,
}

pub trait MapProvider: Send + Sync {
    fn search_locations(
        &self,
        query: &str,
        region: Option<&LocationSearchRegion>,
    ) -> Result<Vec<LocationSearchResult>, MapError>;

    fn calculate_route(
        &self,
        origin_lat: f64,
        origin_lng: f64,
        dest_lat: f64,
        dest_lng: f64,
        travel_mode: TravelMode,
        include_polyline: bool,
    ) -> Result<MapRouteResult, MapError>;
}

/// Deterministic stub provider for non-macOS builds and automated tests.
#[derive(Debug, Default, Clone)]
pub struct StubMapProvider {
    pub deterministic_routes: bool,
}

impl StubMapProvider {
    pub fn with_deterministic_routes() -> Self {
        Self {
            deterministic_routes: true,
        }
    }
}

impl MapProvider for StubMapProvider {
    fn search_locations(
        &self,
        _query: &str,
        _region: Option<&LocationSearchRegion>,
    ) -> Result<Vec<LocationSearchResult>, MapError> {
        Ok(Vec::new())
    }

    fn calculate_route(
        &self,
        origin_lat: f64,
        origin_lng: f64,
        dest_lat: f64,
        dest_lng: f64,
        travel_mode: TravelMode,
        include_polyline: bool,
    ) -> Result<MapRouteResult, MapError> {
        if !self.deterministic_routes {
            return Err(MapError::Unavailable(
                "Native MapKit routing is only available on macOS".into(),
            ));
        }

        let straight = haversine_meters(origin_lat, origin_lng, dest_lat, dest_lng);
        let route_factor = match travel_mode {
            TravelMode::Driving => 1.25,
            TravelMode::Walking => 1.15,
            TravelMode::Transit => 1.2,
        };
        let speed_mps = match travel_mode {
            TravelMode::Driving => 11.0,
            TravelMode::Walking => 1.35,
            TravelMode::Transit => 8.0,
        };
        let distance_meters = (straight * route_factor).round().max(0.0) as i64;
        let duration_seconds = ((distance_meters as f64) / speed_mps).round().max(0.0) as i64;

        let polyline = if include_polyline && travel_mode != TravelMode::Transit {
            let mid_lat = (origin_lat + dest_lat) / 2.0;
            let mid_lng = (origin_lng + dest_lng) / 2.0;
            let d_lat = dest_lat - origin_lat;
            let d_lng = dest_lng - origin_lng;
            // Slight perpendicular offset so synthetic polylines are distinct from a geodesic straight line.
            let bend_lat = (mid_lat - d_lng * 0.08).clamp(-90.0, 90.0);
            let bend_lng = (mid_lng + d_lat * 0.08).clamp(-180.0, 180.0);
            Some(vec![
                [origin_lat, origin_lng],
                [bend_lat, bend_lng],
                [dest_lat, dest_lng],
            ])
        } else {
            None
        };

        Ok(MapRouteResult {
            distance_meters,
            duration_seconds,
            polyline,
        })
    }
}

pub fn default_map_provider() -> Arc<dyn MapProvider> {
    #[cfg(target_os = "macos")]
    {
        Arc::new(NativeMapKitProvider::default())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Arc::new(StubMapProvider::default())
    }
}

#[cfg(target_os = "macos")]
#[derive(Debug, Clone)]
pub struct NativeMapKitProvider {
    pub timeout_seconds: f64,
}

#[cfg(target_os = "macos")]
impl Default for NativeMapKitProvider {
    fn default() -> Self {
        Self {
            timeout_seconds: 8.0,
        }
    }
}

#[cfg(target_os = "macos")]
mod macos_ffi {
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_double, c_int};

    use super::{MapError, MapProvider, MapRouteResult, NativeMapKitProvider};
    use crate::vault::location::{
        parse_polyline_json, LocationSearchRegion, LocationSearchResult, TravelMode,
    };

    extern "C" {
        fn tp_mapkit_search_locations(
            query: *const c_char,
            has_region: c_int,
            center_lat: c_double,
            center_lng: c_double,
            span_lat_delta: c_double,
            span_lng_delta: c_double,
            timeout_seconds: c_double,
            error_out: *mut *mut c_char,
        ) -> *mut c_char;

        fn tp_mapkit_calculate_route(
            origin_lat: c_double,
            origin_lng: c_double,
            dest_lat: c_double,
            dest_lng: c_double,
            travel_mode: *const c_char,
            include_polyline: c_int,
            timeout_seconds: c_double,
            distance_meters_out: *mut c_double,
            duration_seconds_out: *mut c_double,
            polyline_json_out: *mut *mut c_char,
            error_out: *mut *mut c_char,
        ) -> c_int;

        fn tp_mapkit_free_string(ptr: *mut c_char);
    }

    unsafe fn take_c_string(ptr: *mut c_char) -> Option<String> {
        if ptr.is_null() {
            return None;
        }
        let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        tp_mapkit_free_string(ptr);
        Some(s)
    }

    impl MapProvider for NativeMapKitProvider {
        fn search_locations(
            &self,
            query: &str,
            region: Option<&LocationSearchRegion>,
        ) -> Result<Vec<LocationSearchResult>, MapError> {
            let trimmed = query.trim();
            if trimmed.is_empty() {
                return Ok(Vec::new());
            }
            let c_query = CString::new(trimmed)
                .map_err(|_| MapError::InvalidInput("Search query contains NUL byte".into()))?;
            let (has_region, center_lat, center_lng, span_lat, span_lng) = match region {
                Some(r) => (1, r.center_lat, r.center_lng, r.span_lat_delta, r.span_lng_delta),
                None => (0, 0.0, 0.0, 0.0, 0.0),
            };
            let mut err_ptr: *mut c_char = std::ptr::null_mut();
            let json_ptr = unsafe {
                tp_mapkit_search_locations(
                    c_query.as_ptr(),
                    has_region,
                    center_lat,
                    center_lng,
                    span_lat,
                    span_lng,
                    self.timeout_seconds,
                    &mut err_ptr,
                )
            };
            if json_ptr.is_null() {
                let msg = unsafe { take_c_string(err_ptr) }
                    .unwrap_or_else(|| "MapKit location search failed".into());
                if msg.to_ascii_lowercase().contains("timed out") {
                    return Err(MapError::Timeout(msg));
                }
                return Err(MapError::Unavailable(msg));
            }
            let json = unsafe { take_c_string(json_ptr) }.unwrap_or_else(|| "[]".into());
            serde_json::from_str::<Vec<LocationSearchResult>>(&json)
                .map_err(|e| MapError::Unavailable(format!("Failed to parse MapKit results: {e}")))
        }

        fn calculate_route(
            &self,
            origin_lat: f64,
            origin_lng: f64,
            dest_lat: f64,
            dest_lng: f64,
            travel_mode: TravelMode,
            include_polyline: bool,
        ) -> Result<MapRouteResult, MapError> {
            let c_mode = CString::new(travel_mode.as_str()).expect("travel mode is static ASCII");
            let mut distance_meters: c_double = 0.0;
            let mut duration_seconds: c_double = 0.0;
            let mut polyline_ptr: *mut c_char = std::ptr::null_mut();
            let mut err_ptr: *mut c_char = std::ptr::null_mut();

            let status = unsafe {
                tp_mapkit_calculate_route(
                    origin_lat,
                    origin_lng,
                    dest_lat,
                    dest_lng,
                    c_mode.as_ptr(),
                    if include_polyline && travel_mode != TravelMode::Transit {
                        1
                    } else {
                        0
                    },
                    self.timeout_seconds,
                    &mut distance_meters,
                    &mut duration_seconds,
                    &mut polyline_ptr,
                    &mut err_ptr,
                )
            };

            if status != 0 {
                let _ = unsafe { take_c_string(polyline_ptr) };
                let msg = unsafe { take_c_string(err_ptr) }
                    .unwrap_or_else(|| "MapKit route calculation failed".into());
                if status == 2 || msg.to_ascii_lowercase().contains("timed out") {
                    return Err(MapError::Timeout(msg));
                }
                return Err(MapError::Unavailable(msg));
            }

            let polyline_json = unsafe { take_c_string(polyline_ptr) };

            if !distance_meters.is_finite()
                || distance_meters < 0.0
                || !duration_seconds.is_finite()
                || duration_seconds < 0.0
            {
                return Err(MapError::Unavailable(
                    "MapKit returned invalid route metrics".into(),
                ));
            }

            let polyline = if travel_mode == TravelMode::Transit {
                None
            } else {
                parse_polyline_json(polyline_json)
            };

            Ok(MapRouteResult {
                distance_meters: distance_meters.round() as i64,
                duration_seconds: duration_seconds.round() as i64,
                polyline,
            })
        }
    }
}
