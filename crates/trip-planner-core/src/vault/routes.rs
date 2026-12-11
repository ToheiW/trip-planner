use std::collections::{HashMap, HashSet};

use chrono::Utc;
use rusqlite::{params, OptionalExtension};

use super::location::{
    haversine_meters, normalize_polyline, parse_polyline_json, resolve_effective_entry_location,
    serialize_polyline, validate_coordinates, LocationSearchRegion, LocationSearchResult,
    RouteCacheKey, RouteEstimate, RoutePairQuery, RouteSource, TravelMode,
    SAME_SPOT_THRESHOLD_METERS,
};
use super::mapkit::MapProvider;
use super::types::{ScheduleDay, VaultError};
use super::VaultService;

impl VaultService {
    pub fn search_locations(
        &self,
        query: &str,
        region: Option<&LocationSearchRegion>,
    ) -> Result<Vec<LocationSearchResult>, VaultError> {
        self.search_locations_with_provider(query, region, self.map_provider.as_ref())
    }

    pub fn search_locations_with_provider(
        &self,
        query: &str,
        region: Option<&LocationSearchRegion>,
        provider: &dyn MapProvider,
    ) -> Result<Vec<LocationSearchResult>, VaultError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(r) = region {
            validate_coordinates(r.center_lat, r.center_lng)?;
            if !r.span_lat_delta.is_finite() || !r.span_lng_delta.is_finite() {
                return Err(VaultError::Validation(
                    "Search region span deltas must be finite numbers".into(),
                ));
            }
        }
        provider
            .search_locations(trimmed, region)
            .map_err(|err| VaultError::Internal(err.to_string()))
    }

    pub fn resolve_route(&self, query: &RoutePairQuery) -> Result<RouteEstimate, VaultError> {
        self.resolve_route_with_provider(query, self.map_provider.as_ref())
    }

    pub fn resolve_route_with_provider(
        &self,
        query: &RoutePairQuery,
        provider: &dyn MapProvider,
    ) -> Result<RouteEstimate, VaultError> {
        validate_coordinates(query.origin_lat, query.origin_lng)?;
        validate_coordinates(query.dest_lat, query.dest_lng)?;

        let key = RouteCacheKey::from_coords(
            query.origin_lat,
            query.origin_lng,
            query.dest_lat,
            query.dest_lng,
            query.travel_mode,
        );
        let straight_meters = haversine_meters(
            query.origin_lat,
            query.origin_lng,
            query.dest_lat,
            query.dest_lng,
        );

        if straight_meters < SAME_SPOT_THRESHOLD_METERS {
            return Ok(RouteEstimate {
                origin_lat_e5: key.origin_lat_e5,
                origin_lng_e5: key.origin_lng_e5,
                dest_lat_e5: key.dest_lat_e5,
                dest_lng_e5: key.dest_lng_e5,
                travel_mode: key.travel_mode,
                distance_meters: 0,
                duration_seconds: Some(0),
                source: RouteSource::SameSpot,
                fetched_at: None,
                polyline: None,
            });
        }

        let wants_polyline = query.include_polyline && query.travel_mode != TravelMode::Transit;
        let cached_legacy = match self.lookup_cached_route(key)? {
            Some(cached) if !wants_polyline || cached.polyline.is_some() => {
                return Ok(cached);
            }
            other => other,
        };

        // Invoke MapProvider outside the SQLite lock so network I/O never blocks other DB operations.
        match provider.calculate_route(
            query.origin_lat,
            query.origin_lng,
            query.dest_lat,
            query.dest_lng,
            query.travel_mode,
            wants_polyline,
        ) {
            Ok(result) => {
                let polyline = if query.travel_mode == TravelMode::Transit {
                    None
                } else {
                    result.polyline.and_then(normalize_polyline)
                };
                if let Some(cached) = cached_legacy {
                    if polyline.is_none() {
                        return Ok(cached);
                    }
                }
                self.store_cached_route_with_polyline(
                    key,
                    result.distance_meters,
                    result.duration_seconds,
                    polyline,
                )
            }
            Err(_) => {
                if let Some(cached) = cached_legacy {
                    return Ok(cached);
                }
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

    pub fn lookup_cached_or_same_spot(
        &self,
        query: &RoutePairQuery,
    ) -> Result<Option<RouteEstimate>, VaultError> {
        validate_coordinates(query.origin_lat, query.origin_lng)?;
        validate_coordinates(query.dest_lat, query.dest_lng)?;

        let key = RouteCacheKey::from_coords(
            query.origin_lat,
            query.origin_lng,
            query.dest_lat,
            query.dest_lng,
            query.travel_mode,
        );
        let straight_meters = haversine_meters(
            query.origin_lat,
            query.origin_lng,
            query.dest_lat,
            query.dest_lng,
        );
        if straight_meters < SAME_SPOT_THRESHOLD_METERS {
            return Ok(Some(RouteEstimate {
                origin_lat_e5: key.origin_lat_e5,
                origin_lng_e5: key.origin_lng_e5,
                dest_lat_e5: key.dest_lat_e5,
                dest_lng_e5: key.dest_lng_e5,
                travel_mode: key.travel_mode,
                distance_meters: 0,
                duration_seconds: Some(0),
                source: RouteSource::SameSpot,
                fetched_at: None,
                polyline: None,
            }));
        }
        self.lookup_cached_route(key)
    }

    pub fn store_cached_route(
        &self,
        key: RouteCacheKey,
        distance_meters: i64,
        duration_seconds: i64,
    ) -> Result<RouteEstimate, VaultError> {
        self.store_cached_route_with_polyline(key, distance_meters, duration_seconds, None)
    }

    pub fn store_cached_route_with_polyline(
        &self,
        key: RouteCacheKey,
        distance_meters: i64,
        duration_seconds: i64,
        polyline: Option<Vec<[f64; 2]>>,
    ) -> Result<RouteEstimate, VaultError> {
        let fetched_at = Utc::now().to_rfc3339();
        let distance_meters = distance_meters.max(0);
        let duration_seconds = duration_seconds.max(0);
        let normalized_polyline = if key.travel_mode == TravelMode::Transit {
            None
        } else {
            polyline.and_then(normalize_polyline)
        };
        let polyline_json = match normalized_polyline.as_deref() {
            Some(points) => Some(serialize_polyline(points)?),
            None => None,
        };
        self.with_tx(|tx, _effects| {
            tx.execute(
                "INSERT OR REPLACE INTO route_cache (
                    origin_lat_e5, origin_lng_e5, dest_lat_e5, dest_lng_e5,
                    travel_mode, distance_meters, duration_seconds, fetched_at, polyline
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    key.origin_lat_e5,
                    key.origin_lng_e5,
                    key.dest_lat_e5,
                    key.dest_lng_e5,
                    key.travel_mode.as_str(),
                    distance_meters,
                    duration_seconds,
                    fetched_at,
                    polyline_json,
                ],
            )?;
            Ok(())
        })?;
        Ok(RouteEstimate {
            origin_lat_e5: key.origin_lat_e5,
            origin_lng_e5: key.origin_lng_e5,
            dest_lat_e5: key.dest_lat_e5,
            dest_lng_e5: key.dest_lng_e5,
            travel_mode: key.travel_mode,
            distance_meters,
            duration_seconds: Some(duration_seconds),
            source: RouteSource::Mapkit,
            fetched_at: Some(fetched_at),
            polyline: normalized_polyline,
        })
    }

    pub fn get_cached_routes(
        &self,
        queries: &[RoutePairQuery],
    ) -> Result<Vec<RouteEstimate>, VaultError> {
        if queries.is_empty() {
            return Ok(Vec::new());
        }
        let mut seen = HashSet::new();
        let mut keys_to_query = Vec::new();
        let mut results = Vec::new();

        for query in queries {
            validate_coordinates(query.origin_lat, query.origin_lng)?;
            validate_coordinates(query.dest_lat, query.dest_lng)?;
            let key = RouteCacheKey::from_coords(
                query.origin_lat,
                query.origin_lng,
                query.dest_lat,
                query.dest_lng,
                query.travel_mode,
            );
            if !seen.insert(key) {
                continue;
            }
            let straight_meters = haversine_meters(
                query.origin_lat,
                query.origin_lng,
                query.dest_lat,
                query.dest_lng,
            );
            if straight_meters < SAME_SPOT_THRESHOLD_METERS {
                results.push(RouteEstimate {
                    origin_lat_e5: key.origin_lat_e5,
                    origin_lng_e5: key.origin_lng_e5,
                    dest_lat_e5: key.dest_lat_e5,
                    dest_lng_e5: key.dest_lng_e5,
                    travel_mode: key.travel_mode,
                    distance_meters: 0,
                    duration_seconds: Some(0),
                    source: RouteSource::SameSpot,
                    fetched_at: None,
                    polyline: None,
                });
            } else {
                keys_to_query.push(key);
            }
        }

        if !keys_to_query.is_empty() {
            let db_hits = self.with_read(|conn| {
                let mut stmt = conn.prepare(
                    "SELECT distance_meters, duration_seconds, fetched_at, polyline
                     FROM route_cache
                     WHERE origin_lat_e5 = ?1
                       AND origin_lng_e5 = ?2
                       AND dest_lat_e5 = ?3
                       AND dest_lng_e5 = ?4
                       AND travel_mode = ?5",
                )?;
                let mut hits = Vec::new();
                for key in &keys_to_query {
                    let row: Option<(i64, i64, String, Option<String>)> = stmt
                        .query_row(
                            params![
                                key.origin_lat_e5,
                                key.origin_lng_e5,
                                key.dest_lat_e5,
                                key.dest_lng_e5,
                                key.travel_mode.as_str(),
                            ],
                            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                        )
                        .optional()?;
                    if let Some((distance_meters, duration_seconds, fetched_at, polyline_raw)) = row
                    {
                        let polyline = if key.travel_mode == TravelMode::Transit {
                            None
                        } else {
                            parse_polyline_json(polyline_raw)
                        };
                        hits.push(RouteEstimate {
                            origin_lat_e5: key.origin_lat_e5,
                            origin_lng_e5: key.origin_lng_e5,
                            dest_lat_e5: key.dest_lat_e5,
                            dest_lng_e5: key.dest_lng_e5,
                            travel_mode: key.travel_mode,
                            distance_meters,
                            duration_seconds: Some(duration_seconds),
                            source: RouteSource::Cache,
                            fetched_at: Some(fetched_at),
                            polyline,
                        });
                    }
                }
                Ok(hits)
            })?;
            results.extend(db_hits);
        }

        Ok(results)
    }

    pub fn load_schedule_cached_routes_map(
        &self,
        days: &[ScheduleDay],
        default_mode: TravelMode,
    ) -> Result<HashMap<RouteCacheKey, RouteEstimate>, VaultError> {
        let mut queries = Vec::new();
        for day in days {
            let mut prev: Option<(f64, f64)> = None;
            for section in &day.sections {
                for entry in &section.entries {
                    let Some(loc) = resolve_effective_entry_location(entry) else {
                        continue;
                    };
                    if let Some((orig_lat, orig_lng)) = prev {
                        let mode = entry.travel_mode_override.unwrap_or(default_mode);
                        queries.push(RoutePairQuery {
                            origin_lat: orig_lat,
                            origin_lng: orig_lng,
                            dest_lat: loc.latitude,
                            dest_lng: loc.longitude,
                            travel_mode: mode,
                            include_polyline: false,
                        });
                    }
                    prev = Some((loc.latitude, loc.longitude));
                }
            }
        }
        let cached = self.get_cached_routes(&queries)?;
        Ok(cached
            .into_iter()
            .map(|est| (est.cache_key(), est))
            .collect())
    }

    fn lookup_cached_route(&self, key: RouteCacheKey) -> Result<Option<RouteEstimate>, VaultError> {
        self.with_read(|conn| {
            let row: Option<(i64, i64, String, Option<String>)> = conn
                .query_row(
                    "SELECT distance_meters, duration_seconds, fetched_at, polyline
                     FROM route_cache
                     WHERE origin_lat_e5 = ?1
                       AND origin_lng_e5 = ?2
                       AND dest_lat_e5 = ?3
                       AND dest_lng_e5 = ?4
                       AND travel_mode = ?5",
                    params![
                        key.origin_lat_e5,
                        key.origin_lng_e5,
                        key.dest_lat_e5,
                        key.dest_lng_e5,
                        key.travel_mode.as_str(),
                    ],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()?;
            Ok(row.map(
                |(distance_meters, duration_seconds, fetched_at, polyline_raw)| {
                    let polyline = if key.travel_mode == TravelMode::Transit {
                        None
                    } else {
                        parse_polyline_json(polyline_raw)
                    };
                    RouteEstimate {
                        origin_lat_e5: key.origin_lat_e5,
                        origin_lng_e5: key.origin_lng_e5,
                        dest_lat_e5: key.dest_lat_e5,
                        dest_lng_e5: key.dest_lng_e5,
                        travel_mode: key.travel_mode,
                        distance_meters,
                        duration_seconds: Some(duration_seconds),
                        source: RouteSource::Cache,
                        fetched_at: Some(fetched_at),
                        polyline,
                    }
                },
            ))
        })
    }
}
