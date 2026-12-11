use std::sync::Arc;

use thiserror::Error;

use super::location::{
    LocationSearchRegion, LocationSearchResult, TravelMode,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapRouteResult {
    pub distance_meters: i64,
    pub duration_seconds: i64,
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
    ) -> Result<MapRouteResult, MapError>;
}

/// Deterministic stub provider for non-macOS builds and automated tests.
#[derive(Debug, Default, Clone)]
pub struct StubMapProvider;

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
        _origin_lat: f64,
        _origin_lng: f64,
        _dest_lat: f64,
        _dest_lng: f64,
        _travel_mode: TravelMode,
    ) -> Result<MapRouteResult, MapError> {
        Err(MapError::Unavailable(
            "Native MapKit routing is only available on macOS".into(),
        ))
    }
}

pub fn default_map_provider() -> Arc<dyn MapProvider> {
    #[cfg(target_os = "macos")]
    {
        Arc::new(NativeMapKitProvider::default())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Arc::new(StubMapProvider)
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
    use crate::vault::location::{LocationSearchRegion, LocationSearchResult, TravelMode};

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
            timeout_seconds: c_double,
            distance_meters_out: *mut c_double,
            duration_seconds_out: *mut c_double,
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
        ) -> Result<MapRouteResult, MapError> {
            let c_mode = CString::new(travel_mode.as_str()).expect("travel mode is static ASCII");
            let mut distance_meters: c_double = 0.0;
            let mut duration_seconds: c_double = 0.0;
            let mut err_ptr: *mut c_char = std::ptr::null_mut();

            let status = unsafe {
                tp_mapkit_calculate_route(
                    origin_lat,
                    origin_lng,
                    dest_lat,
                    dest_lng,
                    c_mode.as_ptr(),
                    self.timeout_seconds,
                    &mut distance_meters,
                    &mut duration_seconds,
                    &mut err_ptr,
                )
            };

            if status != 0 {
                let msg = unsafe { take_c_string(err_ptr) }
                    .unwrap_or_else(|| "MapKit route calculation failed".into());
                if status == 2 || msg.to_ascii_lowercase().contains("timed out") {
                    return Err(MapError::Timeout(msg));
                }
                return Err(MapError::Unavailable(msg));
            }

            if !distance_meters.is_finite()
                || distance_meters < 0.0
                || !duration_seconds.is_finite()
                || duration_seconds < 0.0
            {
                return Err(MapError::Unavailable(
                    "MapKit returned invalid route metrics".into(),
                ));
            }

            Ok(MapRouteResult {
                distance_meters: distance_meters.round() as i64,
                duration_seconds: duration_seconds.round() as i64,
            })
        }
    }
}
