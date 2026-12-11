use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tempfile::TempDir;
use trip_planner_core::vault::{
    AttachImageBytesInput, CreateCardInput, CreateGroupInput, CreateLinkedEntryInput,
    CreateStandaloneEntryInput, CreateTripInput, MoveCardInput, UpdateCardImageFitInput,
    VaultService,
};
use trip_planner_mcp::config::{parse_cli_and_resolve_vault_root, CliAction};
use trip_planner_mcp::server::McpServer;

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

#[test]
fn resolves_vault_root_from_cli_flag_env_var_or_default() {
    let cli_wins = parse_cli_and_resolve_vault_root(
        ["trip-planner-mcp", "--vault", "/tmp/cli-vault"],
        |_| Some("/tmp/env-vault".into()),
        || Ok(PathBuf::from("/Users/test/TripVault")),
    )
    .expect("CLI --vault should succeed");
    assert_eq!(
        cli_wins,
        CliAction::Run {
            vault_root: PathBuf::from("/tmp/cli-vault")
        }
    );

    let cli_equals = parse_cli_and_resolve_vault_root(
        ["trip-planner-mcp", "--vault=/tmp/equals-vault"],
        |_| None,
        || Ok(PathBuf::from("/Users/test/TripVault")),
    )
    .expect("CLI --vault=<path> should succeed");
    assert_eq!(
        cli_equals,
        CliAction::Run {
            vault_root: PathBuf::from("/tmp/equals-vault")
        }
    );

    let env_fallback = parse_cli_and_resolve_vault_root(
        ["trip-planner-mcp"],
        |key| (key == "TRIP_PLANNER_VAULT_ROOT").then(|| "/tmp/env-vault".into()),
        || Ok(PathBuf::from("/Users/test/TripVault")),
    )
    .expect("env var fallback should succeed");
    assert_eq!(
        env_fallback,
        CliAction::Run {
            vault_root: PathBuf::from("/tmp/env-vault")
        }
    );

    let default_fallback = parse_cli_and_resolve_vault_root(
        ["trip-planner-mcp"],
        |_| None,
        || Ok(PathBuf::from("/Users/test/TripVault")),
    )
    .expect("default vault root should succeed");
    assert_eq!(
        default_fallback,
        CliAction::Run {
            vault_root: PathBuf::from("/Users/test/TripVault")
        }
    );
}

#[test]
fn initializes_responds_to_ping_and_lists_trip_tools_without_delete_trip() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);

    let responses = send_stdio_messages(
        &server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": { "name": "test-client", "version": "0.1.0" }
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized"
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "ping"
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/list"
            }),
        ],
    );

    // notifications/initialized must not emit a response
    assert_eq!(responses.len(), 3);

    // 1. initialize response
    let init = &responses[0];
    assert_eq!(init["id"], 1);
    assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    assert_eq!(init["result"]["serverInfo"]["name"], "trip-planner-mcp");
    let instructions = init["result"]["instructions"]
        .as_str()
        .expect("server_instructions must be returned during initialize");
    assert!(instructions.contains("Trip"));
    assert!(instructions.contains("Group"));
    assert!(instructions.contains("Card"));
    assert!(instructions.contains("Schedule"));
    assert!(instructions.contains("get_card_image"));

    // 2. ping response
    assert_eq!(responses[1]["id"], 2);
    assert_eq!(responses[1]["result"], json!({}));

    // 3. tools/list response
    let tools = responses[2]["result"]["tools"]
        .as_array()
        .expect("tools/list must return an array");
    let tool_names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(tool_names.contains(&"list_trips"));
    assert!(tool_names.contains(&"get_trip"));
    assert!(tool_names.contains(&"create_trip"));
    assert!(tool_names.contains(&"update_trip"));
    assert!(
        !tool_names.contains(&"delete_trip"),
        "delete_trip must never be exposed via MCP"
    );

    // Verify no tool exposes raw pixel coordinates or dimensions
    let forbidden_fields = ["pos_x", "pos_y", "posX", "posY", "width", "image_height", "wrap_width"];
    for tool in tools {
        let props = tool["inputSchema"]["properties"].as_object();
        if let Some(props) = props {
            for field in forbidden_fields {
                assert!(
                    !props.contains_key(field),
                    "tool {} must not accept raw geometry field {}",
                    tool["name"],
                    field
                );
            }
        }
    }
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

fn assert_no_camera_fields(trip: &Value) {
    let obj = trip.as_object().expect("trip summary must be a JSON object");
    for forbidden in ["cameraX", "cameraY", "cameraZoom", "cameraInitialized"] {
        assert!(
            !obj.contains_key(forbidden),
            "trip summary must omit camera field {forbidden}: {trip}"
        );
    }
}

#[test]
fn create_trip_and_list_trips_omit_camera_fields_and_validate_inputs() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);

    let empty = parse_tool_json(&call_tool(&server, 1, "list_trips", json!({})));
    assert_eq!(empty["trips"], json!([]));

    let created_kyoto = parse_tool_json(&call_tool(
        &server,
        2,
        "create_trip",
        json!({
            "title": "Kyoto Autumn",
            "start_date": "2026-11-10",
            "day_count": 5
        }),
    ));
    let kyoto = &created_kyoto["trip"];
    assert_eq!(kyoto["title"], "Kyoto Autumn");
    assert_eq!(kyoto["startDate"], "2026-11-10");
    assert_eq!(kyoto["dayCount"], 5);
    assert!(kyoto["id"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(kyoto["createdAt"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(kyoto["updatedAt"].as_str().is_some_and(|s| !s.is_empty()));
    assert_no_camera_fields(kyoto);

    let created_lisbon = parse_tool_json(&call_tool(
        &server,
        3,
        "create_trip",
        json!({ "title": "Lisbon Weekend" }),
    ));
    assert_eq!(created_lisbon["trip"]["dayCount"], 3);
    assert!(created_lisbon["trip"]["startDate"].is_null());
    assert_no_camera_fields(&created_lisbon["trip"]);

    let listed = parse_tool_json(&call_tool(&server, 4, "list_trips", json!({})));
    let trips = listed["trips"].as_array().unwrap();
    assert_eq!(trips.len(), 2);
    for trip in trips {
        assert_no_camera_fields(trip);
    }

    // Invalid empty title returns tool error (isError: true)
    let invalid = call_tool(&server, 5, "create_trip", json!({ "title": "   " }));
    assert_eq!(invalid["result"]["isError"], Value::Bool(true));

    // delete_trip is rejected as unknown tool
    let deleted = call_tool(
        &server,
        6,
        "delete_trip",
        json!({ "trip_id": kyoto["id"] }),
    );
    assert_eq!(deleted["error"]["code"], -32602);
}

fn assert_no_card_geometry_fields(card: &Value) {
    let obj = card.as_object().expect("semantic card must be a JSON object");
    for forbidden in ["posX", "posY", "width", "imageHeight", "pos_x", "pos_y", "image_height"] {
        assert!(
            !obj.contains_key(forbidden),
            "semantic card must omit geometry field {forbidden}: {card}"
        );
    }
}

fn assert_no_group_geometry_fields(group: &Value) {
    let obj = group.as_object().expect("semantic group must be a JSON object");
    for forbidden in ["posX", "posY", "wrapWidth", "pos_x", "pos_y", "wrap_width"] {
        assert!(
            !obj.contains_key(forbidden),
            "semantic group must omit geometry field {forbidden}: {group}"
        );
    }
}

#[test]
fn get_trip_returns_coordinate_free_semantic_hierarchy_and_resolved_schedule() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let vault = VaultService::open(vault_root.clone()).unwrap();

    let trip = vault
        .create_trip(CreateTripInput {
            title: "Kyoto Spring".into(),
            start_date: Some("2026-05-01".into()),
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    // Top-level Groups and nested sub-Group
    let stays = vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Stays".into(),
            color: Some("mint".into()),
            pos_x: 120.0,
            pos_y: 80.0,
            wrap_width: Some(600.0),
        })
        .unwrap();
    let gion = vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: Some(stays.id.clone()),
            title: "Gion".into(),
            color: Some("lavender".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            wrap_width: None,
        })
        .unwrap();
    let _food = vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Food".into(),
            color: Some("peach".into()),
            pos_x: 800.0,
            pos_y: 80.0,
            wrap_width: None,
        })
        .unwrap();

    // Cards inside Groups and ungrouped
    let hotel_a = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Hotel A".into()),
            notes: Some("Near station".into()),
            source_url: Some("https://example.com/hotel-a".into()),
            pos_x: 50.0,
            pos_y: 50.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let hotel_a = vault
        .attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: hotel_a.id.clone(),
            bytes: vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
            extension: "png".into(),
        })
        .unwrap();
    let hotel_a = vault
        .update_card_image_fit(UpdateCardImageFitInput {
            id: hotel_a.id.clone(),
            image_fit: "fit".into(),
        })
        .unwrap();

    let hotel_b = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Hotel B".into()),
            notes: None,
            source_url: None,
            pos_x: 350.0,
            pos_y: 50.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let ryokan = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: None,
            notes: Some("Traditional inn".into()),
            source_url: Some("https://example.com/ryokan".into()),
            pos_x: 400.0,
            pos_y: 400.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let airport = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Airport Express".into()),
            notes: None,
            source_url: None,
            pos_x: 100.0,
            pos_y: 600.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    // Place Cards inside Groups in explicit order
    vault
        .move_card(MoveCardInput {
            card_id: hotel_a.id.clone(),
            target_group_id: Some(stays.id.clone()),
            target_index: Some(0),
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    vault
        .move_card(MoveCardInput {
            card_id: hotel_b.id.clone(),
            target_group_id: Some(stays.id.clone()),
            target_index: Some(1),
            pos_x: None,
            pos_y: None,
        })
        .unwrap();
    vault
        .move_card(MoveCardInput {
            card_id: ryokan.id.clone(),
            target_group_id: Some(gion.id.clone()),
            target_index: Some(0),
            pos_x: None,
            pos_y: None,
        })
        .unwrap();

    // Build Schedule across Day 1 and Day 2
    let days = vault.get_trip_schedule_days(&trip.id).unwrap();
    let day1_all_day = &days[0].sections[0];
    let day1_evening = vault.create_section(&days[0].id, "Evening").unwrap();
    let day2_all_day = &days[1].sections[0];

    // Schedule Hotel A on Day 1 twice (should dedupe) and Day 2 once -> [1, 2]
    vault
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_all_day.id.clone(),
            card_id: hotel_a.id.clone(),
            notes: Some("Drop luggage".into()),
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    vault
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_evening.id.clone(),
            card_id: hotel_a.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    vault
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day1_evening.id.clone(),
            title: "Check-in & Dinner".into(),
            notes: Some("7pm reservation".into()),
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();
    vault
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_evening.id.clone(),
            card_id: ryokan.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    vault
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day2_all_day.id.clone(),
            card_id: hotel_a.id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Also create a dateless Trip to verify date is null when startDate is unset
    let dateless = vault
        .create_trip(CreateTripInput {
            title: "Undated Ideas".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let server = McpServer::new(vault);
    let payload = parse_tool_json(&call_tool(
        &server,
        10,
        "get_trip",
        json!({ "trip_id": trip.id }),
    ));

    // Trip metadata (no camera fields)
    assert_no_camera_fields(&payload["trip"]);
    assert_eq!(payload["trip"]["title"], "Kyoto Spring");
    assert_eq!(payload["trip"]["startDate"], "2026-05-01");
    assert_eq!(payload["trip"]["dayCount"], 2);

    // Canvas hierarchy
    let groups = payload["canvas"]["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    let stays_json = groups.iter().find(|g| g["title"] == "Stays").unwrap();
    assert_no_group_geometry_fields(stays_json);
    assert_eq!(stays_json["color"], "mint");

    let stays_cards = stays_json["cards"].as_array().unwrap();
    assert_eq!(stays_cards.len(), 2);
    assert_eq!(stays_cards[0]["title"], "Hotel A");
    assert_eq!(stays_cards[0]["notes"], "Near station");
    assert_eq!(stays_cards[0]["sourceUrl"], "https://example.com/hotel-a");
    assert_eq!(stays_cards[0]["hasImage"], true);
    assert_eq!(stays_cards[0]["imageFit"], "fit");
    assert_eq!(stays_cards[0]["scheduledDays"], json!([1, 2]));
    let image_path = stays_cards[0]["imagePath"]
        .as_str()
        .expect("card with image must include absolute imagePath");
    assert!(
        std::path::Path::new(image_path).is_absolute(),
        "imagePath must be absolute: {image_path}"
    );
    assert!(
        std::path::Path::new(image_path).exists(),
        "imagePath must point to the persisted asset file: {image_path}"
    );
    assert_no_card_geometry_fields(&stays_cards[0]);

    assert_eq!(stays_cards[1]["title"], "Hotel B");
    assert_eq!(stays_cards[1]["hasImage"], false);
    assert!(stays_cards[1]["imagePath"].is_null());
    assert_eq!(stays_cards[1]["scheduledDays"], json!([]));
    assert_no_card_geometry_fields(&stays_cards[1]);

    let subgroups = stays_json["subgroups"].as_array().unwrap();
    assert_eq!(subgroups.len(), 1);
    assert_no_group_geometry_fields(&subgroups[0]);
    assert_eq!(subgroups[0]["title"], "Gion");
    assert_eq!(subgroups[0]["color"], "lavender");
    assert_eq!(subgroups[0]["cards"].as_array().unwrap().len(), 1);
    assert_eq!(subgroups[0]["cards"][0]["id"], ryokan.id);
    assert_eq!(subgroups[0]["cards"][0]["scheduledDays"], json!([1]));

    let ungrouped = payload["canvas"]["ungroupedCards"].as_array().unwrap();
    assert_eq!(ungrouped.len(), 1);
    assert_eq!(ungrouped[0]["id"], airport.id);
    assert_eq!(ungrouped[0]["title"], "Airport Express");
    assert_eq!(ungrouped[0]["scheduledDays"], json!([]));
    assert_no_card_geometry_fields(&ungrouped[0]);

    // Schedule days
    let sched_days = payload["schedule"]["days"].as_array().unwrap();
    assert_eq!(sched_days.len(), 2);
    assert_eq!(sched_days[0]["dayNumber"], 1);
    assert_eq!(sched_days[0]["date"], "2026-05-01");
    assert_eq!(sched_days[0]["dayId"], days[0].id);

    let day1_sections = sched_days[0]["sections"].as_array().unwrap();
    assert_eq!(day1_sections.len(), 2);
    assert_eq!(day1_sections[0]["name"], "All-Day");
    assert_eq!(day1_sections[0]["isDefaultAllDay"], true);
    assert_eq!(day1_sections[0]["entries"][0]["cardId"], hotel_a.id);
    assert_eq!(day1_sections[0]["entries"][0]["title"], "Hotel A");
    assert_eq!(day1_sections[0]["entries"][0]["notes"], "Drop luggage");

    assert_eq!(day1_sections[1]["name"], "Evening");
    assert_eq!(day1_sections[1]["isDefaultAllDay"], false);
    let evening_entries = day1_sections[1]["entries"].as_array().unwrap();
    assert_eq!(evening_entries.len(), 3);
    assert_eq!(evening_entries[0]["title"], "Hotel A");
    assert_eq!(evening_entries[1]["title"], "Check-in & Dinner");
    assert!(evening_entries[1]["cardId"].is_null());
    assert_eq!(evening_entries[1]["notes"], "7pm reservation");
    assert_eq!(evening_entries[2]["cardId"], ryokan.id);
    assert_eq!(evening_entries[2]["title"], "https://example.com/ryokan");

    assert_eq!(sched_days[1]["dayNumber"], 2);
    assert_eq!(sched_days[1]["date"], "2026-05-02");
    assert_eq!(sched_days[1]["dayId"], days[1].id);

    // Dateless Trip has null date
    let dateless_payload = parse_tool_json(&call_tool(
        &server,
        11,
        "get_trip",
        json!({ "trip_id": dateless.id }),
    ));
    assert_eq!(dateless_payload["schedule"]["days"][0]["dayNumber"], 1);
    assert!(dateless_payload["schedule"]["days"][0]["date"].is_null());

    // Missing Trip returns tool error
    let missing = call_tool(&server, 12, "get_trip", json!({ "trip_id": "nonexistent" }));
    assert_eq!(missing["result"]["isError"], Value::Bool(true));
}

#[test]
fn update_trip_supports_partial_updates_and_safe_trim_mode_validation() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let trip = vault
        .create_trip(CreateTripInput {
            title: "Original Trip".into(),
            start_date: Some("2026-06-01".into()),
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let server = McpServer::new(vault);

    // Partial update: change title only -> preserves startDate & dayCount
    let renamed = parse_tool_json(&call_tool(
        &server,
        20,
        "update_trip",
        json!({
            "trip_id": trip.id,
            "title": "Renamed Trip"
        }),
    ));
    assert_no_camera_fields(&renamed["trip"]);
    assert_eq!(renamed["trip"]["title"], "Renamed Trip");
    assert_eq!(renamed["trip"]["startDate"], "2026-06-01");
    assert_eq!(renamed["trip"]["dayCount"], 2);

    // Clear start_date explicitly with null and expand to 4 days
    let expanded = parse_tool_json(&call_tool(
        &server,
        21,
        "update_trip",
        json!({
            "trip_id": trip.id,
            "start_date": null,
            "day_count": 4
        }),
    ));
    assert_eq!(expanded["trip"]["title"], "Renamed Trip");
    assert!(expanded["trip"]["startDate"].is_null());
    assert_eq!(expanded["trip"]["dayCount"], 4);

    // Put a Schedule Entry on Day 4
    let days = server.vault().get_trip_schedule_days(&trip.id).unwrap();
    let day4_all_day = &days[3].sections[0];
    server
        .vault()
        .create_standalone_entry(CreateStandaloneEntryInput {
            section_id: day4_all_day.id.clone(),
            title: "Flight Home".into(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            category_id: None,
            location: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Shortening to 3 days without trim_mode must fail safely and keep 4 days
    let unsafe_trim = call_tool(
        &server,
        22,
        "update_trip",
        json!({
            "trip_id": trip.id,
            "day_count": 3
        }),
    );
    assert_eq!(unsafe_trim["result"]["isError"], Value::Bool(true));
    assert_eq!(
        server.vault().get_trip_schedule_days(&trip.id).unwrap().len(),
        4
    );

    // Shortening with move_to_last_day_all_day rescues the entry into Day 3's All-Day section
    let rescued = parse_tool_json(&call_tool(
        &server,
        23,
        "update_trip",
        json!({
            "trip_id": trip.id,
            "day_count": 3,
            "trim_mode": "move_to_last_day_all_day"
        }),
    ));
    assert_eq!(rescued["trip"]["dayCount"], 3);
    let after_rescue = parse_tool_json(&call_tool(
        &server,
        24,
        "get_trip",
        json!({ "trip_id": trip.id }),
    ));
    let day3_entries = after_rescue["schedule"]["days"][2]["sections"][0]["entries"]
        .as_array()
        .unwrap();
    assert_eq!(day3_entries.len(), 1);
    assert_eq!(day3_entries[0]["title"], "Flight Home");

    // Shortening to 2 days with delete_entries deletes the rescued entry
    let deleted = parse_tool_json(&call_tool(
        &server,
        25,
        "update_trip",
        json!({
            "trip_id": trip.id,
            "day_count": 2,
            "trim_mode": "delete_entries"
        }),
    ));
    assert_eq!(deleted["trip"]["dayCount"], 2);
    let after_delete = parse_tool_json(&call_tool(
        &server,
        26,
        "get_trip",
        json!({ "trip_id": trip.id }),
    ));
    assert_eq!(after_delete["schedule"]["days"].as_array().unwrap().len(), 2);
}

#[test]
fn handles_malformed_json_and_unknown_methods_without_breaking_stdio_stream() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);

    let input = concat!(
        "{not valid json\n",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"unknown/method\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n"
    );
    let mut output = Vec::new();
    server
        .run_stdio(Cursor::new(input.as_bytes()), &mut output)
        .expect("stdio loop should recover from malformed lines");

    let responses: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(responses.len(), 3);
    assert_eq!(responses[0]["error"]["code"], -32700);
    assert_eq!(responses[1]["error"]["code"], -32601);
    assert_eq!(responses[2]["id"], 2);
    assert_eq!(responses[2]["result"], json!({}));
}

#[test]
fn spawned_binary_communicates_over_stdio_pipes_with_vault_flag_and_env_var() {
    let tmp = TempDir::new().unwrap();
    let vault_dir = tmp.path().join("PipedVault");
    let bin = env!("CARGO_BIN_EXE_trip-planner-mcp");

    // 1. Run binary with --vault flag over real stdin/stdout pipes
    let mut child = Command::new(bin)
        .arg("--vault")
        .arg(&vault_dir)
        .env_remove("TRIP_PLANNER_VAULT_ROOT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("trip-planner-mcp binary should spawn");

    {
        let stdin = child.stdin.as_mut().expect("stdin should be piped");
        let requests = [
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": { "name": "pipe-test", "version": "1.0" }
                }
            }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "create_trip",
                    "arguments": {
                        "title": "Oaxaca Food Trail",
                        "start_date": "2026-09-12",
                        "day_count": 4
                    }
                }
            }),
        ];
        for req in requests {
            writeln!(stdin, "{}", serde_json::to_string(&req).unwrap()).unwrap();
        }
    }

    let output = child.wait_with_output().expect("child should exit cleanly");
    assert!(
        output.status.success(),
        "binary failed with stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "expected clean stderr on normal stdio session, got: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let responses: Vec<Value> = String::from_utf8(output.stdout)
        .expect("stdout must be UTF-8")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("every stdout line must be JSON-RPC"))
        .collect();
    assert_eq!(responses.len(), 3);
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "trip-planner-mcp");
    let tool_names: Vec<&str> = responses[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(!tool_names.contains(&"delete_trip"));
    let created = parse_tool_json(&responses[2]);
    let trip_id = created["trip"]["id"].as_str().unwrap().to_string();

    // 2. Run binary again using TRIP_PLANNER_VAULT_ROOT env var and verify SQLite persistence
    let mut second = Command::new(bin)
        .env("TRIP_PLANNER_VAULT_ROOT", &vault_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("second trip-planner-mcp process should spawn");

    {
        let stdin = second.stdin.as_mut().unwrap();
        let requests = [
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": { "name": "list_trips", "arguments": {} }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "update_trip",
                    "arguments": {
                        "trip_id": trip_id,
                        "title": "Oaxaca & Coast",
                        "day_count": 5
                    }
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "get_trip",
                    "arguments": { "trip_id": trip_id }
                }
            }),
        ];
        for req in requests {
            writeln!(stdin, "{}", serde_json::to_string(&req).unwrap()).unwrap();
        }
    }

    let second_output = second.wait_with_output().unwrap();
    assert!(
        second_output.status.success(),
        "second run failed: {}",
        String::from_utf8_lossy(&second_output.stderr)
    );
    let second_responses: Vec<Value> = String::from_utf8(second_output.stdout)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(second_responses.len(), 3);

    let listed = parse_tool_json(&second_responses[0]);
    assert_eq!(listed["trips"].as_array().unwrap().len(), 1);
    assert_eq!(listed["trips"][0]["title"], "Oaxaca Food Trail");

    let updated = parse_tool_json(&second_responses[1]);
    assert_eq!(updated["trip"]["title"], "Oaxaca & Coast");
    assert_eq!(updated["trip"]["dayCount"], 5);

    let fetched = parse_tool_json(&second_responses[2]);
    assert_eq!(fetched["trip"]["title"], "Oaxaca & Coast");
    assert_eq!(fetched["schedule"]["days"].as_array().unwrap().len(), 5);
    assert_eq!(fetched["schedule"]["days"][0]["date"], "2026-09-12");
    assert_eq!(fetched["schedule"]["days"][4]["date"], "2026-09-16");
}

#[test]
fn all_advertised_tool_array_schemas_define_items_including_nested_subgroups() {
    fn assert_arrays_have_items(schema: &Value, path: &str) {
        match schema {
            Value::Object(map) => {
                let is_array_type = match map.get("type") {
                    Some(Value::String(s)) => s == "array",
                    Some(Value::Array(arr)) => arr.iter().any(|v| v.as_str() == Some("array")),
                    _ => false,
                };
                if is_array_type {
                    assert!(
                        map.get("items").is_some_and(|v| v.is_object()),
                        "JSON Schema array at {path} is missing an 'items' object: {schema}"
                    );
                }
                for (key, value) in map {
                    assert_arrays_have_items(value, &format!("{path}.{key}"));
                }
            }
            Value::Array(items) => {
                for (idx, item) in items.iter().enumerate() {
                    assert_arrays_have_items(item, &format!("{path}[{idx}]"));
                }
            }
            _ => {}
        }
    }

    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);
    let responses = send_stdio_messages(
        &server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list"
        })],
    );
    let tools = responses[0]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 29);
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        assert_arrays_have_items(&tool["inputSchema"], name);
    }
}

#[test]
fn jsonrpc_strict_validation_and_protocol_version_negotiation_fallback() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);

    // 1. Valid JSON missing "method" -> INVALID_REQUEST (-32600) preserving id
    let missing_method: Value = serde_json::from_str(
        &server
            .handle_request_line(r#"{"jsonrpc":"2.0","id":42}"#)
            .expect("missing method must return error"),
    )
    .unwrap();
    assert_eq!(missing_method["error"]["code"], -32600);
    assert_eq!(missing_method["id"], 42);

    // 2. Omitted "jsonrpc" -> INVALID_REQUEST (-32600) preserving id
    let missing_jsonrpc: Value = serde_json::from_str(
        &server
            .handle_request_line(r#"{"id":"req-1","method":"ping"}"#)
            .expect("missing jsonrpc must return error"),
    )
    .unwrap();
    assert_eq!(missing_jsonrpc["error"]["code"], -32600);
    assert_eq!(missing_jsonrpc["id"], "req-1");

    // 3. Explicit "id": null -> INVALID_REQUEST (-32600), NOT silently dropped as notification
    let null_id: Value = serde_json::from_str(
        &server
            .handle_request_line(r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#)
            .expect("explicit null id must not be treated as notification"),
    )
    .unwrap();
    assert_eq!(null_id["error"]["code"], -32600);
    assert_eq!(null_id["id"], Value::Null);

    // 4. Valid notification (omitted id) -> no response
    assert!(server
        .handle_request_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
        .is_none());

    // 5. Unsupported newer protocol version falls back to latest supported version (2025-06-18)
    let init_future: Value = serde_json::from_str(
        &server
            .handle_request_line(
                r#"{"jsonrpc":"2.0","id":9,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#,
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(init_future["result"]["protocolVersion"], "2025-06-18");
}

#[test]
fn cli_and_env_expand_tilde_and_absolutize_relative_vault_paths_for_absolute_image_paths() {
    let relative = parse_cli_and_resolve_vault_root(
        ["trip-planner-mcp", "--vault", "./relative-vault"],
        |_| None,
        || Ok(PathBuf::from("/Users/test/TripVault")),
    )
    .expect("relative --vault should succeed");
    let CliAction::Run { vault_root } = relative else {
        panic!("expected CliAction::Run");
    };
    assert!(
        vault_root.is_absolute(),
        "resolved --vault path must be absolute: {}",
        vault_root.display()
    );
    assert!(vault_root.ends_with("relative-vault"));

    let tilde = parse_cli_and_resolve_vault_root(
        ["trip-planner-mcp"],
        |key| (key == "TRIP_PLANNER_VAULT_ROOT").then(|| "~/CustomTripVault".into()),
        || Ok(PathBuf::from("/Users/test/TripVault")),
    )
    .expect("tilde env path should expand");
    let CliAction::Run {
        vault_root: tilde_root,
    } = tilde
    else {
        panic!("expected CliAction::Run");
    };
    assert!(tilde_root.is_absolute());
    assert!(
        !tilde_root.to_string_lossy().contains('~'),
        "tilde must be expanded: {}",
        tilde_root.display()
    );
    assert!(tilde_root.ends_with("CustomTripVault"));

    // End-to-end check: opening VaultService with a relative PathBuf yields absolute imagePath in get_trip
    let tmp = TempDir::new_in(std::env::current_dir().unwrap()).unwrap();
    let rel_dir = tmp
        .path()
        .strip_prefix(std::env::current_dir().unwrap())
        .unwrap()
        .join("RelVault");
    assert!(!rel_dir.is_absolute());

    let vault = VaultService::open(rel_dir).unwrap();
    assert!(vault.vault_root().is_absolute());
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Relative Path Trip".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Photo".into()),
            notes: None,
            source_url: None,
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    vault
        .attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: card.id,
            bytes: b"\x89PNG\r\n\x1a\n1234".to_vec(),
            extension: "png".into(),
        })
        .unwrap();

    let server = McpServer::new(vault);
    let responses = send_stdio_messages(
        &server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "get_trip",
                "arguments": { "trip_id": trip.id }
            }
        })],
    );
    let text = responses[0]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    let payload: Value = serde_json::from_str(text).unwrap();
    let image_path = payload["canvas"]["ungroupedCards"][0]["imagePath"]
        .as_str()
        .unwrap();
    assert!(
        std::path::Path::new(image_path).is_absolute(),
        "get_trip imagePath must always be absolute, got: {image_path}"
    );
}

#[test]
fn tool_annotations_only_require_confirmation_for_deletes_and_create_trip() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);

    let responses = send_stdio_messages(
        &server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list"
        })],
    );
    let tools = responses[0]["result"]["tools"]
        .as_array()
        .expect("tools/list must return an array");
    assert_eq!(tools.len(), 29);

    let read_only_tools = [
        "list_trips",
        "get_trip",
        "list_categories",
        "get_card_image",
        "search_locations",
    ];
    let confirmation_tools = [
        "create_trip",
        "delete_category",
        "delete_group",
        "delete_card",
        "delete_schedule_entry",
        "delete_section",
    ];

    let mut seen_confirmation = Vec::new();
    let mut seen_read_only = Vec::new();

    for tool in tools {
        let name = tool["name"].as_str().expect("tool name");
        let annotations = tool["annotations"]
            .as_object()
            .unwrap_or_else(|| panic!("tool {name} must advertise MCP annotations"));

        assert!(
            annotations
                .get("title")
                .and_then(Value::as_str)
                .is_some_and(|t| !t.trim().is_empty()),
            "tool {name} must have a non-empty annotations.title"
        );
        assert_eq!(
            annotations.get("openWorldHint"),
            Some(&Value::Bool(false)),
            "tool {name} must set openWorldHint=false"
        );

        let is_read_only = annotations
            .get("readOnlyHint")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| panic!("tool {name} missing boolean readOnlyHint"));
        let is_destructive = annotations
            .get("destructiveHint")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| panic!("tool {name} missing boolean destructiveHint"));
        assert!(
            annotations
                .get("idempotentHint")
                .and_then(Value::as_bool)
                .is_some(),
            "tool {name} missing boolean idempotentHint"
        );

        if read_only_tools.contains(&name) {
            assert!(is_read_only, "tool {name} must be readOnlyHint=true");
            assert!(
                !is_destructive,
                "read-only tool {name} must be destructiveHint=false"
            );
            seen_read_only.push(name);
        } else if confirmation_tools.contains(&name) {
            assert!(!is_read_only, "tool {name} must be readOnlyHint=false");
            assert!(
                is_destructive,
                "confirmation tool {name} must be destructiveHint=true"
            );
            seen_confirmation.push(name);
        } else {
            assert!(!is_read_only, "write tool {name} must be readOnlyHint=false");
            assert!(
                !is_destructive,
                "non-destructive write tool {name} must be destructiveHint=false"
            );
        }
    }

    seen_read_only.sort_unstable();
    let mut expected_read_only = read_only_tools.to_vec();
    expected_read_only.sort_unstable();
    assert_eq!(seen_read_only, expected_read_only);

    seen_confirmation.sort_unstable();
    let mut expected_confirmation = confirmation_tools.to_vec();
    expected_confirmation.sort_unstable();
    assert_eq!(seen_confirmation, expected_confirmation);
}
