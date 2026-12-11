use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use trip_planner_core::vault::{
    format_distance, format_duration, resolve_effective_entry_location, DayTravelSummary,
    DistanceUnit, Location, LocationSearchRegion, TravelLeg, TravelMode,
};

use crate::protocol::{parse_tool_args, ToolAnnotations, ToolCallResult, ToolDefinition, ToolError};

use super::{ToolContext, ToolRegistry};

pub fn location_input_schema(nullable: bool) -> Value {
    let type_val = if nullable {
        json!(["object", "null"])
    } else {
        json!("object")
    };
    json!({
        "type": type_val,
        "properties": {
            "name": {
                "type": "string",
                "description": "Display name of the Location (non-empty)."
            },
            "address": {
                "type": ["string", "null"],
                "description": "Optional formatted street address."
            },
            "latitude": {
                "type": "number",
                "minimum": -90,
                "maximum": 90,
                "description": "WGS-84 latitude in [-90, 90]."
            },
            "longitude": {
                "type": "number",
                "minimum": -180,
                "maximum": 180,
                "description": "WGS-84 longitude in [-180, 180]."
            }
        },
        "required": ["name", "latitude", "longitude"],
        "additionalProperties": false
    })
}

pub fn travel_mode_schema(nullable: bool) -> Value {
    if nullable {
        json!({
            "type": ["string", "null"],
            "enum": ["driving", "transit", "walking", null],
            "description": "Travel mode ('driving', 'transit', or 'walking'), or null to use Trip default."
        })
    } else {
        json!({
            "type": "string",
            "enum": ["driving", "transit", "walking"],
            "description": "Travel mode ('driving', 'transit', or 'walking')."
        })
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticTravelLeg {
    pub from_entry_id: String,
    pub from_title: String,
    pub from_section_id: String,
    pub to_entry_id: String,
    pub to_title: String,
    pub to_section_id: String,
    pub crosses_section: bool,
    pub travel_mode: TravelMode,
    pub is_mode_override: bool,
    pub distance_meters: i64,
    pub distance_formatted: String,
    pub duration_seconds: Option<i64>,
    pub duration_formatted: Option<String>,
    pub is_estimate: bool,
    pub is_same_spot: bool,
}

impl SemanticTravelLeg {
    pub fn from_leg(leg: &TravelLeg, unit: DistanceUnit) -> Self {
        let distance_formatted = if leg.is_same_spot {
            "Same spot".to_string()
        } else {
            let base = format_distance(leg.distance_meters as f64, unit);
            if leg.is_estimate {
                format!("~{base}")
            } else {
                base
            }
        };
        let duration_formatted = if leg.is_same_spot || leg.is_estimate {
            None
        } else {
            leg.duration_seconds.map(format_duration)
        };
        Self {
            from_entry_id: leg.from_entry_id.clone(),
            from_title: leg.from_title.clone(),
            from_section_id: leg.from_section_id.clone(),
            to_entry_id: leg.to_entry_id.clone(),
            to_title: leg.to_title.clone(),
            to_section_id: leg.to_section_id.clone(),
            crosses_section: leg.crosses_section,
            travel_mode: leg.travel_mode,
            is_mode_override: leg.is_mode_override,
            distance_meters: leg.distance_meters,
            distance_formatted,
            duration_seconds: leg.duration_seconds,
            duration_formatted,
            is_estimate: leg.is_estimate,
            is_same_spot: leg.is_same_spot,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticDayTravelSummary {
    pub leg_count: usize,
    pub total_distance_meters: i64,
    pub total_distance_formatted: String,
    pub total_duration_seconds: i64,
    pub total_duration_formatted: Option<String>,
    pub routed_leg_count: usize,
    pub estimated_leg_count: usize,
    pub has_estimates: bool,
}

impl SemanticDayTravelSummary {
    pub fn from_summary(summary: &DayTravelSummary, unit: DistanceUnit) -> Self {
        let total_distance_formatted = if summary.leg_count == 0 {
            "0 m".to_string()
        } else if summary.total_distance_meters == 0 && !summary.has_estimates {
            "Same spot".to_string()
        } else {
            let base = format_distance(summary.total_distance_meters as f64, unit);
            if summary.has_estimates {
                format!("~{base}")
            } else {
                base
            }
        };
        let total_duration_formatted = if summary.routed_leg_count > 0 {
            Some(format_duration(summary.total_duration_seconds))
        } else {
            None
        };
        Self {
            leg_count: summary.leg_count,
            total_distance_meters: summary.total_distance_meters,
            total_distance_formatted,
            total_duration_seconds: summary.total_duration_seconds,
            total_duration_formatted,
            routed_leg_count: summary.routed_leg_count,
            estimated_leg_count: summary.estimated_leg_count,
            has_estimates: summary.has_estimates,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchRegionInput {
    #[serde(alias = "centerLat")]
    center_lat: f64,
    #[serde(alias = "centerLng")]
    center_lng: f64,
    #[serde(default, alias = "spanLatDelta")]
    span_lat_delta: Option<f64>,
    #[serde(default, alias = "spanLngDelta")]
    span_lng_delta: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchLocationsArgs {
    query: String,
    #[serde(default, alias = "tripId")]
    trip_id: Option<String>,
    #[serde(default)]
    region: Option<SearchRegionInput>,
}

pub fn register(registry: &mut ToolRegistry) {
    registry.register(
        ToolDefinition {
            name: "search_locations",
            description: "Search for real-world places using native macOS MapKit (zero paid APIs) to obtain verified display names, formatted addresses, and WGS-84 coordinates ready to attach to Cards or standalone Schedule Entries. Optionally pass trip_id to automatically bias results toward existing Locations in that Trip, or pass an explicit region hint.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Place name, landmark, or address to search for."
                    },
                    "trip_id": {
                        "type": "string",
                        "description": "Optional Trip ID used to automatically bias search results toward existing Locations in that Trip."
                    },
                    "region": {
                        "type": "object",
                        "description": "Optional explicit geographic search region bias (takes precedence over trip_id).",
                        "properties": {
                            "center_lat": { "type": "number", "minimum": -90, "maximum": 90 },
                            "center_lng": { "type": "number", "minimum": -180, "maximum": 180 },
                            "span_lat_delta": { "type": "number", "minimum": 0.01, "maximum": 180 },
                            "span_lng_delta": { "type": "number", "minimum": 0.01, "maximum": 360 }
                        },
                        "required": ["center_lat", "center_lng"],
                        "additionalProperties": false
                    }
                },
                "required": ["query"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only("Search Locations"),
        },
        handle_search_locations,
    );
}

fn compute_region_from_locations(locations: &[&Location]) -> Option<LocationSearchRegion> {
    if locations.is_empty() {
        return None;
    }
    let mut min_lat = f64::INFINITY;
    let mut max_lat = f64::NEG_INFINITY;
    let mut min_lng = f64::INFINITY;
    let mut max_lng = f64::NEG_INFINITY;
    for loc in locations {
        min_lat = min_lat.min(loc.latitude);
        max_lat = max_lat.max(loc.latitude);
        min_lng = min_lng.min(loc.longitude);
        max_lng = max_lng.max(loc.longitude);
    }
    if !min_lat.is_finite() || !min_lng.is_finite() {
        return None;
    }
    Some(LocationSearchRegion {
        center_lat: (min_lat + max_lat) / 2.0,
        center_lng: (min_lng + max_lng) / 2.0,
        span_lat_delta: ((max_lat - min_lat) * 1.35).clamp(0.2, 180.0),
        span_lng_delta: ((max_lng - min_lng) * 1.35).clamp(0.2, 360.0),
    })
}

fn handle_search_locations(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: SearchLocationsArgs = parse_tool_args(arguments)?;
    let trimmed = args.query.trim();
    if trimmed.is_empty() {
        return Err(ToolError::InvalidParams(
            "Search query cannot be empty".into(),
        ));
    }

    let region_bias = if let Some(explicit) = args.region {
        Some(LocationSearchRegion {
            center_lat: explicit.center_lat,
            center_lng: explicit.center_lng,
            span_lat_delta: explicit.span_lat_delta.unwrap_or(0.25).clamp(0.01, 180.0),
            span_lng_delta: explicit.span_lng_delta.unwrap_or(0.25).clamp(0.01, 360.0),
        })
    } else if let Some(ref trip_id) = args.trip_id {
        let snapshot = ctx.vault.load_full_trip_snapshot(trip_id)?;
        let mut locs: Vec<&Location> = snapshot
            .cards
            .iter()
            .filter_map(|c| c.location.as_ref())
            .collect();
        for day in &snapshot.schedule_days {
            for section in &day.sections {
                for entry in &section.entries {
                    if entry.card_id.is_none() {
                        if let Some(loc) = resolve_effective_entry_location(entry) {
                            locs.push(loc);
                        }
                    }
                }
            }
        }
        compute_region_from_locations(&locs)
    } else {
        None
    };

    let results = ctx
        .vault
        .search_locations(trimmed, region_bias.as_ref())?;

    ToolCallResult::json(&json!({
        "query": trimmed,
        "regionBias": region_bias,
        "results": results
    }))
}
