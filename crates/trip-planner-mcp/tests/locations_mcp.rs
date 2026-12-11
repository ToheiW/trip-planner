use std::io::Cursor;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tempfile::TempDir;
use trip_planner_core::vault::{
    LocationSearchRegion, LocationSearchResult, MapError, MapProvider, MapRouteResult,
    RouteCacheKey, TravelMode, VaultService,
};
use trip_planner_mcp::server::McpServer;

struct RecordingMapProvider {
    last_region: Mutex<Option<LocationSearchRegion>>,
}

impl RecordingMapProvider {
    fn new() -> Self {
        Self {
            last_region: Mutex::new(None),
        }
    }
}

impl MapProvider for RecordingMapProvider {
    fn search_locations(
        &self,
        query: &str,
        region: Option<&LocationSearchRegion>,
    ) -> Result<Vec<LocationSearchResult>, MapError> {
        *self.last_region.lock().unwrap() = region.cloned();
        Ok(vec![LocationSearchResult {
            name: format!("{query} (Verified)"),
            address: Some("Kyoto, Japan".into()),
            latitude: 34.985849,
            longitude: 135.758767,
        }])
    }

    fn calculate_route(
        &self,
        _origin_lat: f64,
        _origin_lng: f64,
        _dest_lat: f64,
        _dest_lng: f64,
        _travel_mode: TravelMode,
        _include_polyline: bool,
    ) -> Result<MapRouteResult, MapError> {
        Err(MapError::Unavailable("stub".into()))
    }
}

fn send_stdio_messages(server: &McpServer, messages: &[Value]) -> Vec<Value> {
    let mut input = String::new();
    for msg in messages {
        input.push_str(&serde_json::to_string(msg).unwrap());
        input.push('\n');
    }
    let mut output = Vec::new();
    server
        .run_stdio(Cursor::new(input.into_bytes()), &mut output)
        .expect("stdio session should succeed");

    let text = String::from_utf8(output).expect("MCP stdout must be valid UTF-8");
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<Value>(line).expect("each stdout line must be JSON"))
        .collect()
}

fn call_tool(server: &McpServer, id: i64, name: &str, arguments: Value) -> Value {
    let responses = send_stdio_messages(
        server,
        &[json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {
                "name": name,
                "arguments": arguments
            }
        })],
    );
    assert_eq!(responses.len(), 1);
    responses.into_iter().next().unwrap()
}

fn parse_tool_json(response: &Value) -> Value {
    assert!(
        response.get("error").is_none(),
        "expected tool success, got JSON-RPC error: {response}"
    );
    let result = &response["result"];
    assert_ne!(
        result.get("isError"),
        Some(&Value::Bool(true)),
        "expected tool success, got tool error: {result}"
    );
    let text = result["content"][0]["text"]
        .as_str()
        .expect("tool result must contain text content");
    serde_json::from_str(text).expect("tool text content must be JSON")
}

fn assert_tool_error(response: &Value) -> String {
    assert!(
        response.get("error").is_none(),
        "expected MCP tool error (isError: true), got JSON-RPC error: {response}"
    );
    assert_eq!(
        response["result"]["isError"],
        Value::Bool(true),
        "expected isError: true, got: {response}"
    );
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn mcp_locations_search_trip_defaults_cards_schedule_and_travel_legs() {
    let tmp = TempDir::new().unwrap();
    let provider = Arc::new(RecordingMapProvider::new());
    let vault =
        VaultService::open_with_map_provider(tmp.path().join("TripVault"), provider.clone())
            .unwrap();
    let server = McpServer::new(vault);

    // 1. Create Trip with default_travel_mode and distance_unit
    let created_trip = parse_tool_json(&call_tool(
        &server,
        1,
        "create_trip",
        json!({
            "title": "Kyoto Explorer",
            "day_count": 2,
            "default_travel_mode": "transit",
            "distance_unit": "mi"
        }),
    ));
    let trip_id = created_trip["trip"]["id"].as_str().unwrap().to_string();
    assert_eq!(created_trip["trip"]["defaultTravelMode"], "transit");
    assert_eq!(created_trip["trip"]["distanceUnit"], "mi");

    // 2. Update Trip travel defaults
    let updated_trip = parse_tool_json(&call_tool(
        &server,
        2,
        "update_trip",
        json!({
            "trip_id": trip_id,
            "default_travel_mode": "driving",
            "distance_unit": "km"
        }),
    ));
    assert_eq!(updated_trip["trip"]["defaultTravelMode"], "driving");
    assert_eq!(updated_trip["trip"]["distanceUnit"], "km");

    // 3. Create Cards with Location via create_cards
    let created_cards = parse_tool_json(&call_tool(
        &server,
        3,
        "create_cards",
        json!({
            "trip_id": trip_id,
            "cards": [
                {
                    "title": "Fushimi Inari",
                    "location": {
                        "name": "Fushimi Inari Taisha",
                        "address": "68 Fukakusa, Kyoto",
                        "latitude": 34.967140,
                        "longitude": 135.772672
                    }
                }
            ]
        }),
    ));
    let card_id = created_cards["cards"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(
        created_cards["cards"][0]["location"]["name"],
        "Fushimi Inari Taisha"
    );

    // 4. search_locations with trip_id auto-biases region toward the Trip's existing Card Location
    let search_res = parse_tool_json(&call_tool(
        &server,
        4,
        "search_locations",
        json!({
            "query": "Kyoto Station",
            "trip_id": trip_id
        }),
    ));
    assert_eq!(search_res["results"][0]["name"], "Kyoto Station (Verified)");
    assert!(search_res["regionBias"].is_object());
    let recorded_region = provider.last_region.lock().unwrap().clone().unwrap();
    assert!((recorded_region.center_lat - 34.967140).abs() < 1e-4);

    // 5. Add standalone located entry + linked Card entry (with travel_mode_override) on Day 1
    let added_entries = parse_tool_json(&call_tool(
        &server,
        5,
        "add_schedule_entries",
        json!({
            "trip_id": trip_id,
            "entries": [
                {
                    "day_number": 1,
                    "title": "Arrive Kyoto Station",
                    "location": {
                        "name": "Kyoto Station",
                        "latitude": 34.985849,
                        "longitude": 135.758767
                    }
                },
                {
                    "day_number": 1,
                    "section_name": "Morning",
                    "card_id": card_id,
                    "travel_mode_override": "transit"
                }
            ]
        }),
    ));
    let linked_entry_id = added_entries["entries"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        added_entries["entries"][1]["location"]["name"],
        "Fushimi Inari Taisha"
    );
    assert_eq!(
        added_entries["entries"][1]["travelModeOverride"],
        "transit"
    );

    // 6. Reject setting location on a Card-linked Schedule Entry
    let linked_loc_err = assert_tool_error(&call_tool(
        &server,
        6,
        "update_schedule_entry",
        json!({
            "entry_id": linked_entry_id,
            "location": {
                "name": "Override Attempt",
                "latitude": 35.0,
                "longitude": 135.0
            }
        }),
    ));
    assert!(linked_loc_err.to_lowercase().contains("location"));

    // 7. Seed SQLite route cache for Station -> Fushimi Inari (Transit) and inspect get_trip
    let key = RouteCacheKey::from_coords(
        34.985849,
        135.758767,
        34.967140,
        135.772672,
        TravelMode::Transit,
    );
    server.vault().store_cached_route(key, 3_100, 600).unwrap();

    let trip_view = parse_tool_json(&call_tool(
        &server,
        7,
        "get_trip",
        json!({ "trip_id": trip_id }),
    ));
    assert_eq!(trip_view["trip"]["defaultTravelMode"], "driving");
    assert_eq!(trip_view["trip"]["distanceUnit"], "km");

    let day1 = &trip_view["schedule"]["days"][0];
    assert_eq!(day1["travelSummary"]["legCount"], 1);
    assert_eq!(day1["travelSummary"]["totalDistanceMeters"], 3100);
    assert_eq!(day1["travelSummary"]["totalDurationSeconds"], 600);
    assert_eq!(day1["travelSummary"]["hasEstimates"], false);
    assert_eq!(day1["travelLegs"][0]["travelMode"], "transit");
    assert_eq!(day1["travelLegs"][0]["isModeOverride"], true);
    assert_eq!(day1["travelLegs"][0]["crossesSection"], true);
    assert_eq!(day1["travelLegs"][0]["distanceFormatted"], "3.1 km");
    assert_eq!(day1["travelLegs"][0]["durationFormatted"], "10 min");

    // 8. Clear Card location via update_card(location: null)
    let cleared = parse_tool_json(&call_tool(
        &server,
        8,
        "update_card",
        json!({
            "card_id": card_id,
            "location": null
        }),
    ));
    assert!(cleared["card"]["location"].is_null());
}
