use std::io::{Cursor, Write};
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tempfile::TempDir;
use trip_planner_core::vault::{CreateCardInput, CreateTripInput, VaultService};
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

fn assert_tool_error(response: &Value, expected_substring: &str) {
    assert!(
        response.get("error").is_none(),
        "expected MCP tool error result, got JSON-RPC protocol error: {response}"
    );
    let result = &response["result"];
    assert_eq!(
        result.get("isError"),
        Some(&Value::Bool(true)),
        "expected isError=true, got: {result}"
    );
    let msg = result["content"][0]["text"]
        .as_str()
        .expect("tool error must contain text");
    assert!(
        msg.to_lowercase().contains(&expected_substring.to_lowercase()),
        "expected error containing {expected_substring:?}, got {msg:?}"
    );
}

#[test]
fn add_schedule_entries_supports_semantic_targeting_batching_and_atomic_rollback() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let trip = vault
        .create_trip(CreateTripInput {
            title: "Kyoto Trip".into(),
            start_date: Some("2026-11-10".into()),
            day_count: Some(3),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let other_trip = vault
        .create_trip(CreateTripInput {
            title: "Osaka Trip".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let shrine_card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Fushimi Inari".into()),
            notes: Some("Arrive early".into()),
            source_url: None,
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let ramen_card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Ichiran Ramen".into()),
            notes: None,
            source_url: None,
            pos_x: 300.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let foreign_card = vault
        .create_card(CreateCardInput {
            trip_id: other_trip.id.clone(),
            title: Some("Dotonbori".into()),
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

    let days = vault.get_trip_schedule_days(&trip.id).unwrap();
    let day1_all_day_id = days[0].sections[0].id.clone();
    let day2_dinner = vault.create_section(&days[1].id, "Dinner").unwrap();

    let server = McpServer::new(vault);

    // 1. Atomic batch covering:
    //    - direct section_id (standalone)
    //    - semantic day_number defaulting to All-Day (linked card)
    //    - semantic day_number + new custom section_name "Morning" (auto-created)
    //    - semantic day_number + case-insensitive "morning" reusing the section created earlier in the SAME batch
    //    - semantic day_number + case-insensitive "DINNER" matching existing Day 2 "Dinner" section
    //    - semantic day_number + case-insensitive "all-day" matching default All-Day section
    let batch = parse_tool_json(&call_tool(
        &server,
        1,
        "add_schedule_entries",
        json!({
            "trip_id": trip.id,
            "entries": [
                {
                    "section_id": day1_all_day_id,
                    "title": "Buy ICOCA card",
                    "notes": "At Kyoto Station"
                },
                {
                    "day_number": 1,
                    "card_id": shrine_card.id,
                    "notes": "Bring water"
                },
                {
                    "day_number": 1,
                    "section_name": "Morning",
                    "card_id": shrine_card.id,
                    "notes": "6:30am start"
                },
                {
                    "day_number": 1,
                    "section_name": "morning",
                    "title": "Matcha stop"
                },
                {
                    "day_number": 2,
                    "section_name": "DINNER",
                    "card_id": ramen_card.id
                },
                {
                    "day_number": 3,
                    "section_name": "all-day",
                    "title": "Pack souvenirs"
                }
            ]
        }),
    ));

    let created_entries = batch["entries"].as_array().unwrap();
    assert_eq!(created_entries.len(), 6);
    assert_eq!(created_entries[0]["sectionId"], day1_all_day_id);
    assert_eq!(created_entries[0]["dayNumber"], 1);
    assert_eq!(created_entries[0]["sectionName"], "All-Day");
    assert_eq!(created_entries[0]["title"], "Buy ICOCA card");
    assert_eq!(created_entries[0]["notes"], "At Kyoto Station");
    assert!(created_entries[0]["cardId"].is_null());

    assert_eq!(created_entries[1]["sectionId"], day1_all_day_id);
    assert_eq!(created_entries[1]["cardId"], shrine_card.id);
    assert_eq!(created_entries[1]["title"], "Fushimi Inari");

    assert_eq!(created_entries[2]["dayNumber"], 1);
    assert_eq!(created_entries[2]["sectionName"], "Morning");
    assert_eq!(created_entries[3]["sectionId"], created_entries[2]["sectionId"]);
    assert_eq!(created_entries[3]["sectionName"], "Morning");

    assert_eq!(created_entries[4]["sectionId"], day2_dinner.id);
    assert_eq!(created_entries[4]["dayNumber"], 2);
    assert_eq!(created_entries[4]["sectionName"], "Dinner");
    assert_eq!(created_entries[4]["title"], "Ichiran Ramen");

    assert_eq!(created_entries[5]["dayNumber"], 3);
    assert_eq!(created_entries[5]["sectionName"], "All-Day");

    let created_sections = batch["createdSections"].as_array().unwrap();
    assert_eq!(created_sections.len(), 1);
    assert_eq!(created_sections[0]["dayNumber"], 1);
    assert_eq!(created_sections[0]["name"], "Morning");

    // Verify via get_trip semantic view
    let fetched = parse_tool_json(&call_tool(
        &server,
        2,
        "get_trip",
        json!({ "trip_id": trip.id }),
    ));
    let d1_sections = fetched["schedule"]["days"][0]["sections"].as_array().unwrap();
    assert_eq!(d1_sections.len(), 2);
    assert_eq!(d1_sections[0]["name"], "All-Day");
    assert_eq!(d1_sections[0]["entries"].as_array().unwrap().len(), 2);
    assert_eq!(d1_sections[1]["name"], "Morning");
    assert_eq!(d1_sections[1]["entries"].as_array().unwrap().len(), 2);

    // 2. Atomic rollback: first item would auto-create "Evening" on Day 3 and add a valid entry,
    //    second item references a Card from another Trip -> ENTIRE batch must roll back!
    let failed_batch = call_tool(
        &server,
        3,
        "add_schedule_entries",
        json!({
            "trip_id": trip.id,
            "entries": [
                {
                    "day_number": 3,
                    "section_name": "Evening",
                    "title": "Should roll back"
                },
                {
                    "day_number": 3,
                    "section_name": "Evening",
                    "card_id": foreign_card.id
                }
            ]
        }),
    );
    assert_tool_error(&failed_batch, "different Trip");

    // Verify Day 3 STILL has only All-Day with 1 entry (no "Evening" section, no "Should roll back")
    let after_rollback = parse_tool_json(&call_tool(
        &server,
        4,
        "get_trip",
        json!({ "trip_id": trip.id }),
    ));
    let d3_sections = after_rollback["schedule"]["days"][2]["sections"]
        .as_array()
        .unwrap();
    assert_eq!(d3_sections.len(), 1);
    assert_eq!(d3_sections[0]["name"], "All-Day");
    assert_eq!(d3_sections[0]["entries"].as_array().unwrap().len(), 1);

    // 3. Validation error cases
    assert_tool_error(
        &call_tool(&server, 5, "add_schedule_entries", json!({ "trip_id": trip.id, "entries": [] })),
        "at least one",
    );
    assert_tool_error(
        &call_tool(
            &server,
            6,
            "add_schedule_entries",
            json!({
                "trip_id": trip.id,
                "entries": [{ "day_number": 0, "title": "Invalid day" }]
            }),
        ),
        "day_number",
    );
    assert_tool_error(
        &call_tool(
            &server,
            7,
            "add_schedule_entries",
            json!({
                "trip_id": trip.id,
                "entries": [{ "day_number": 9, "title": "Out of range day" }]
            }),
        ),
        "day_number",
    );
    assert_tool_error(
        &call_tool(
            &server,
            8,
            "add_schedule_entries",
            json!({
                "trip_id": trip.id,
                "entries": [{
                    "section_id": day1_all_day_id,
                    "day_number": 1,
                    "title": "Ambiguous target"
                }]
            }),
        ),
        "not both",
    );
    assert_tool_error(
        &call_tool(
            &server,
            9,
            "add_schedule_entries",
            json!({
                "trip_id": trip.id,
                "entries": [{
                    "day_number": 1,
                    "card_id": shrine_card.id,
                    "title": "Ambiguous content"
                }]
            }),
        ),
        "not both",
    );
}

#[test]
fn update_move_and_delete_schedule_entries_preserve_cards_and_support_semantic_targets() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let trip = vault
        .create_trip(CreateTripInput {
            title: "Tokyo Week".into(),
            start_date: Some("2026-05-01".into()),
            day_count: Some(3),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let other_trip = vault
        .create_trip(CreateTripInput {
            title: "Sapporo".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let other_trip_all_day = vault.get_trip_schedule_days(&other_trip.id).unwrap()[0].sections[0]
        .id
        .clone();

    let card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("TeamLab Borderless".into()),
            notes: Some("Book tickets ahead".into()),
            source_url: None,
            pos_x: 10.0,
            pos_y: 20.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let server = McpServer::new(vault);

    // Seed 3 entries on Day 1 All-Day
    let seeded = parse_tool_json(&call_tool(
        &server,
        1,
        "add_schedule_entries",
        json!({
            "trip_id": trip.id,
            "entries": [
                { "day_number": 1, "title": "Check in hotel", "notes": "Leave bags" },
                { "day_number": 1, "card_id": card.id, "notes": "2pm slot" },
                { "day_number": 1, "title": "Roppongi walk" }
            ]
        }),
    ));
    let entries = seeded["entries"].as_array().unwrap();
    let e1_id = entries[0]["id"].as_str().unwrap().to_string();
    let e2_linked_id = entries[1]["id"].as_str().unwrap().to_string();
    let e3_id = entries[2]["id"].as_str().unwrap().to_string();
    let day1_all_day_id = entries[0]["sectionId"].as_str().unwrap().to_string();

    // 1. update_schedule_entry: partial updates preserve omitted fields & support clearing notes
    let updated_title_only = parse_tool_json(&call_tool(
        &server,
        2,
        "update_schedule_entry",
        json!({
            "entry_id": e1_id,
            "title": "Drop luggage at hotel"
        }),
    ));
    assert_eq!(updated_title_only["entry"]["title"], "Drop luggage at hotel");
    assert_eq!(updated_title_only["entry"]["notes"], "Leave bags");

    let cleared_notes = parse_tool_json(&call_tool(
        &server,
        3,
        "update_schedule_entry",
        json!({
            "entry_id": e1_id,
            "notes": null
        }),
    ));
    assert_eq!(cleared_notes["entry"]["title"], "Drop luggage at hotel");
    assert!(cleared_notes["entry"]["notes"].is_null());

    // Updating linked entry notes works, but setting title on a linked entry errors clearly
    let updated_linked = parse_tool_json(&call_tool(
        &server,
        4,
        "update_schedule_entry",
        json!({
            "entry_id": e2_linked_id,
            "notes": "3pm slot confirmed"
        }),
    ));
    assert_eq!(updated_linked["entry"]["title"], "TeamLab Borderless");
    assert_eq!(updated_linked["entry"]["notes"], "3pm slot confirmed");

    assert_tool_error(
        &call_tool(
            &server,
            5,
            "update_schedule_entry",
            json!({
                "entry_id": e2_linked_id,
                "title": "Override card title"
            }),
        ),
        "linked",
    );

    // 2. move_schedule_entry: reorder within same section by section_id + target_index
    let reordered = parse_tool_json(&call_tool(
        &server,
        6,
        "move_schedule_entry",
        json!({
            "entry_id": e3_id,
            "section_id": day1_all_day_id,
            "target_index": 0
        }),
    ));
    assert_eq!(reordered["entry"]["sortOrder"], 0);
    assert_eq!(reordered["sectionCreated"], false);

    // Move linked entry to Day 2 "Afternoon" (auto-creates Section!)
    let moved_semantic = parse_tool_json(&call_tool(
        &server,
        7,
        "move_schedule_entry",
        json!({
            "entry_id": e2_linked_id,
            "day_number": 2,
            "section_name": "Afternoon"
        }),
    ));
    assert_eq!(moved_semantic["entry"]["dayNumber"], 2);
    assert_eq!(moved_semantic["entry"]["sectionName"], "Afternoon");
    assert_eq!(moved_semantic["sectionCreated"], true);
    let afternoon_section_id = moved_semantic["entry"]["sectionId"]
        .as_str()
        .unwrap()
        .to_string();

    // Move standalone entry into Day 2 "afternoon" (case-insensitive match, target_index=0)
    let moved_case_insensitive = parse_tool_json(&call_tool(
        &server,
        8,
        "move_schedule_entry",
        json!({
            "entry_id": e3_id,
            "day_number": 2,
            "section_name": "afternoon",
            "target_index": 0
        }),
    ));
    assert_eq!(moved_case_insensitive["entry"]["sectionId"], afternoon_section_id);
    assert_eq!(moved_case_insensitive["entry"]["sortOrder"], 0);
    assert_eq!(moved_case_insensitive["sectionCreated"], false);

    // Cross-trip move must fail cleanly
    assert_tool_error(
        &call_tool(
            &server,
            9,
            "move_schedule_entry",
            json!({
                "entry_id": e2_linked_id,
                "section_id": other_trip_all_day
            }),
        ),
        "different Trip",
    );

    // 3. delete_schedule_entry: removes entry while preserving linked Card on Canvas
    let deleted = parse_tool_json(&call_tool(
        &server,
        10,
        "delete_schedule_entry",
        json!({ "entry_id": e2_linked_id }),
    ));
    assert_eq!(deleted["deletedEntryId"], e2_linked_id);

    let after_delete = parse_tool_json(&call_tool(
        &server,
        11,
        "get_trip",
        json!({ "trip_id": trip.id }),
    ));
    // Card must still exist on Canvas with empty scheduledDays
    let ungrouped = after_delete["canvas"]["ungroupedCards"].as_array().unwrap();
    assert_eq!(ungrouped.len(), 1);
    assert_eq!(ungrouped[0]["id"], card.id);
    assert_eq!(ungrouped[0]["scheduledDays"], json!([]));

    // Day 2 Afternoon now has only e3_id
    let d2_afternoon = &after_delete["schedule"]["days"][1]["sections"][1];
    assert_eq!(d2_afternoon["name"], "Afternoon");
    let d2_entries = d2_afternoon["entries"].as_array().unwrap();
    assert_eq!(d2_entries.len(), 1);
    assert_eq!(d2_entries[0]["id"], e3_id);

    assert_tool_error(
        &call_tool(
            &server,
            12,
            "delete_schedule_entry",
            json!({ "entry_id": "missing-entry-id" }),
        ),
        "not found",
    );
}

#[test]
fn section_and_day_management_tools_enforce_invariants_and_rescue_entries() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let trip = vault
        .create_trip(CreateTripInput {
            title: "Lisbon Escape".into(),
            start_date: Some("2026-06-10".into()),
            day_count: Some(3),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let days = vault.get_trip_schedule_days(&trip.id).unwrap();
    let day1_id = days[0].id.clone();
    let day2_id = days[1].id.clone();
    let day3_id = days[2].id.clone();
    let day1_all_day_id = days[0].sections[0].id.clone();

    let server = McpServer::new(vault);

    // 1. create_section by day_id and by trip_id + day_number
    let morning = parse_tool_json(&call_tool(
        &server,
        1,
        "create_section",
        json!({
            "day_id": day1_id,
            "name": "Morning"
        }),
    ));
    let morning_id = morning["section"]["id"].as_str().unwrap().to_string();
    assert_eq!(morning["section"]["name"], "Morning");
    assert_eq!(morning["section"]["dayNumber"], 1);
    assert_eq!(morning["section"]["isDefaultAllDay"], false);

    let dinner = parse_tool_json(&call_tool(
        &server,
        2,
        "create_section",
        json!({
            "trip_id": trip.id,
            "day_number": 1,
            "name": "Dinner"
        }),
    ));
    let dinner_id = dinner["section"]["id"].as_str().unwrap().to_string();
    assert_eq!(dinner["section"]["dayId"], day1_id);
    assert_eq!(dinner["section"]["dayNumber"], 1);

    // Duplicate case-insensitive section name rejected
    assert_tool_error(
        &call_tool(
            &server,
            3,
            "create_section",
            json!({
                "trip_id": trip.id,
                "day_number": 1,
                "name": "morning"
            }),
        ),
        "already exists",
    );

    // Add entries into All-Day and Morning so we can verify preservation and rescue
    parse_tool_json(&call_tool(
        &server,
        4,
        "add_schedule_entries",
        json!({
            "trip_id": trip.id,
            "entries": [
                { "section_id": day1_all_day_id, "title": "Metro pass" },
                { "section_id": morning_id, "title": "Tram 28" },
                { "section_id": morning_id, "title": "Pastel de nata" },
                { "day_number": 3, "title": "Sintra castle" }
            ]
        }),
    ));

    // 2. rename_section
    let renamed = parse_tool_json(&call_tool(
        &server,
        5,
        "rename_section",
        json!({
            "section_id": morning_id,
            "name": "Early Morning"
        }),
    ));
    assert_eq!(renamed["section"]["name"], "Early Morning");
    assert_eq!(renamed["section"]["entries"].as_array().unwrap().len(), 2);

    // Cannot rename All-Day or duplicate an existing section name
    assert_tool_error(
        &call_tool(
            &server,
            6,
            "rename_section",
            json!({ "section_id": day1_all_day_id, "name": "General" }),
        ),
        "All-Day",
    );
    assert_tool_error(
        &call_tool(
            &server,
            7,
            "rename_section",
            json!({ "section_id": morning_id, "name": "DINNER" }),
        ),
        "already exists",
    );

    // 3. reorder_sections: All-Day must remain first
    assert_tool_error(
        &call_tool(
            &server,
            8,
            "reorder_sections",
            json!({
                "day_id": day1_id,
                "section_ids": [dinner_id, day1_all_day_id, morning_id]
            }),
        ),
        "All-Day",
    );
    assert_tool_error(
        &call_tool(
            &server,
            9,
            "reorder_sections",
            json!({
                "day_id": day1_id,
                "section_ids": [day1_all_day_id, dinner_id]
            }),
        ),
        "every Section",
    );

    let reordered_sections = parse_tool_json(&call_tool(
        &server,
        10,
        "reorder_sections",
        json!({
            "trip_id": trip.id,
            "day_number": 1,
            "section_ids": [day1_all_day_id, dinner_id, morning_id]
        }),
    ));
    let sec_names: Vec<&str> = reordered_sections["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(sec_names, vec!["All-Day", "Dinner", "Early Morning"]);

    // 4. delete_section: protects All-Day and rescues deleted custom section's entries into All-Day
    assert_tool_error(
        &call_tool(
            &server,
            11,
            "delete_section",
            json!({ "section_id": day1_all_day_id }),
        ),
        "All-Day",
    );

    let deleted_sec = parse_tool_json(&call_tool(
        &server,
        12,
        "delete_section",
        json!({ "section_id": morning_id }),
    ));
    assert_eq!(deleted_sec["deletedSectionId"], morning_id);
    assert_eq!(deleted_sec["dayId"], day1_id);
    assert_eq!(deleted_sec["allDaySectionId"], day1_all_day_id);
    assert_eq!(deleted_sec["rescuedEntryCount"], 2);

    // 5. reorder_days: move Day 3 to Day 1, Day 1 to Day 2, Day 2 to Day 3
    assert_tool_error(
        &call_tool(
            &server,
            13,
            "reorder_days",
            json!({
                "trip_id": trip.id,
                "day_ids": [day3_id, day1_id]
            }),
        ),
        "every Day",
    );

    let reordered_days = parse_tool_json(&call_tool(
        &server,
        14,
        "reorder_days",
        json!({
            "trip_id": trip.id,
            "day_ids": [day3_id, day1_id, day2_id]
        }),
    ));
    let ordered = reordered_days["days"].as_array().unwrap();
    assert_eq!(ordered.len(), 3);
    assert_eq!(ordered[0]["dayId"], day3_id);
    assert_eq!(ordered[0]["dayNumber"], 1);
    assert_eq!(ordered[0]["date"], "2026-06-10");
    assert_eq!(ordered[1]["dayId"], day1_id);
    assert_eq!(ordered[1]["dayNumber"], 2);
    assert_eq!(ordered[1]["date"], "2026-06-11");
    assert_eq!(ordered[2]["dayId"], day2_id);
    assert_eq!(ordered[2]["dayNumber"], 3);
    assert_eq!(ordered[2]["date"], "2026-06-12");

    // Verify full state via get_trip: Day 1 now has Sintra castle, Day 2 All-Day has 3 entries in order
    let fetched = parse_tool_json(&call_tool(
        &server,
        15,
        "get_trip",
        json!({ "trip_id": trip.id }),
    ));
    let fetched_days = fetched["schedule"]["days"].as_array().unwrap();
    assert_eq!(
        fetched_days[0]["sections"][0]["entries"][0]["title"],
        "Sintra castle"
    );
    let rescued_titles: Vec<&str> = fetched_days[1]["sections"][0]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        rescued_titles,
        vec!["Metro pass", "Tram 28", "Pastel de nata"]
    );
}

#[test]
fn export_itinerary_html_writes_self_contained_html_to_disk_and_returns_metadata_only() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();

    let trip = vault
        .create_trip(CreateTripInput {
            title: "Kyoto & Nara 2026!".into(),
            start_date: Some("2026-11-10".into()),
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let scheduled_card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Kiyomizu-dera".into()),
            notes: Some("Go at sunrise".into()),
            source_url: Some("https://example.com/kiyomizu".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let _backup_card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Philosopher's Path Backup".into()),
            notes: Some("If weather is clear".into()),
            source_url: None,
            pos_x: 300.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let server = McpServer::new(vault);

    parse_tool_json(&call_tool(
        &server,
        1,
        "add_schedule_entries",
        json!({
            "trip_id": trip.id,
            "entries": [
                {
                    "day_number": 1,
                    "section_name": "Morning",
                    "card_id": scheduled_card.id,
                    "notes": "Take bus 206"
                },
                {
                    "day_number": 2,
                    "title": "Nara Deer Park"
                }
            ]
        }),
    ));

    // 1. Export without backup ideas to a nested explicit output_path (parent dir does not exist yet)
    let out_no_backup = tmp.path().join("exports/nested/kyoto-plan.html");
    let resp_no_backup = call_tool(
        &server,
        2,
        "export_itinerary_html",
        json!({
            "trip_id": trip.id,
            "output_path": out_no_backup.to_string_lossy()
        }),
    );
    let raw_text_no_backup = resp_no_backup["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(
        !raw_text_no_backup.contains("<!DOCTYPE html>"),
        "tool response must not dump raw HTML into context"
    );
    let meta_no_backup = parse_tool_json(&resp_no_backup);
    assert_eq!(meta_no_backup["path"], out_no_backup.to_string_lossy().as_ref());
    assert_eq!(meta_no_backup["tripId"], trip.id);
    assert_eq!(meta_no_backup["includeBackupIdeas"], false);

    let html_no_backup = std::fs::read_to_string(&out_no_backup).unwrap();
    assert_eq!(
        meta_no_backup["bytesWritten"].as_u64().unwrap() as usize,
        html_no_backup.len()
    );
    assert!(html_no_backup.contains("<!DOCTYPE html>"));
    assert!(html_no_backup.contains("Kyoto &amp; Nara 2026!"));
    assert!(html_no_backup.contains("Kiyomizu-dera"));
    assert!(html_no_backup.contains("Nara Deer Park"));
    assert!(!html_no_backup.contains("Philosopher&#39;s Path Backup"));

    // 2. Export WITH backup ideas
    let out_with_backup = tmp.path().join("exports/kyoto-with-backups.html");
    let meta_with_backup = parse_tool_json(&call_tool(
        &server,
        3,
        "export_itinerary_html",
        json!({
            "trip_id": trip.id,
            "output_path": out_with_backup.to_string_lossy(),
            "include_backup_ideas": true
        }),
    ));
    assert_eq!(meta_with_backup["includeBackupIdeas"], true);
    let html_with_backup = std::fs::read_to_string(&out_with_backup).unwrap();
    assert_eq!(
        meta_with_backup["bytesWritten"].as_u64().unwrap() as usize,
        html_with_backup.len()
    );
    assert!(html_with_backup.contains("Philosopher&#39;s Path Backup"));

    // 3. Validation errors: empty output_path, directory output_path, missing trip
    assert_tool_error(
        &call_tool(
            &server,
            4,
            "export_itinerary_html",
            json!({
                "trip_id": trip.id,
                "output_path": "   "
            }),
        ),
        "output_path",
    );
    assert_tool_error(
        &call_tool(
            &server,
            5,
            "export_itinerary_html",
            json!({
                "trip_id": trip.id,
                "output_path": tmp.path().to_string_lossy()
            }),
        ),
        "directory",
    );
    assert_tool_error(
        &call_tool(
            &server,
            6,
            "export_itinerary_html",
            json!({
                "trip_id": "missing-trip-id",
                "output_path": tmp.path().join("should-not-exist.html").to_string_lossy()
            }),
        ),
        "not found",
    );
    assert!(!tmp.path().join("should-not-exist.html").exists());
}

#[test]
fn spawned_binary_exposes_schedule_tools_and_exports_default_downloads_path_over_stdio() {
    let tmp = TempDir::new().unwrap();
    let vault_dir = tmp.path().join("TripVault");
    let fake_home = tmp.path().join("fake-home");
    std::fs::create_dir_all(&fake_home).unwrap();

    let bin = env!("CARGO_BIN_EXE_trip-planner-mcp");
    let mut child = Command::new(bin)
        .arg("--vault")
        .arg(&vault_dir)
        .env("HOME", &fake_home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("trip-planner-mcp binary should spawn");

    {
        let stdin = child.stdin.as_mut().unwrap();
        let requests = [
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2024-11-05" }
            }),
            json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized"
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/list"
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "create_trip",
                    "arguments": {
                        "title": "Amalfi Coast 2026!",
                        "start_date": "2026-07-04",
                        "day_count": 2
                    }
                }
            }),
        ];
        for req in requests {
            writeln!(stdin, "{}", serde_json::to_string(&req).unwrap()).unwrap();
        }
    }

    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "binary failed with stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(responses.len(), 3);

    let tools = responses[1]["result"]["tools"].as_array().unwrap();
    let tool_names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    for expected in [
        "add_schedule_entries",
        "update_schedule_entry",
        "move_schedule_entry",
        "delete_schedule_entry",
        "create_section",
        "rename_section",
        "reorder_sections",
        "delete_section",
        "reorder_days",
        "export_itinerary_html",
    ] {
        assert!(
            tool_names.contains(&expected),
            "tools/list missing expected schedule/itinerary tool {expected}: {tool_names:?}"
        );
    }
    assert!(!tool_names.contains(&"delete_trip"));

    let trip_id = parse_tool_json(&responses[2])["trip"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Second stdio session: add entries semantically & export using default ~/Downloads path
    let mut second = Command::new(bin)
        .arg("--vault")
        .arg(&vault_dir)
        .env("HOME", &fake_home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    {
        let stdin = second.stdin.as_mut().unwrap();
        let requests = [
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": "add_schedule_entries",
                    "arguments": {
                        "trip_id": trip_id,
                        "entries": [
                            { "day_number": 1, "section_name": "Morning", "title": "Positano ferry" },
                            { "day_number": 2, "title": "Ravello villas" }
                        ]
                    }
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "export_itinerary_html",
                    "arguments": {
                        "trip_id": trip_id
                    }
                }
            }),
        ];
        for req in requests {
            writeln!(stdin, "{}", serde_json::to_string(&req).unwrap()).unwrap();
        }
    }

    let second_out = second.wait_with_output().unwrap();
    assert!(
        second_out.status.success(),
        "second session failed: {}",
        String::from_utf8_lossy(&second_out.stderr)
    );
    let second_responses: Vec<Value> = String::from_utf8(second_out.stdout)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(second_responses.len(), 2);

    let batch = parse_tool_json(&second_responses[0]);
    assert_eq!(batch["entries"].as_array().unwrap().len(), 2);
    assert_eq!(batch["createdSections"].as_array().unwrap().len(), 1);

    let export = parse_tool_json(&second_responses[1]);
    let expected_default = fake_home
        .join("Downloads")
        .join("amalfi-coast-2026-itinerary.html");
    assert_eq!(
        export["path"].as_str().unwrap(),
        expected_default.to_string_lossy().as_ref()
    );
    assert!(expected_default.exists());
    let html = std::fs::read_to_string(&expected_default).unwrap();
    assert_eq!(export["bytesWritten"].as_u64().unwrap() as usize, html.len());
    assert!(html.contains("Positano ferry"));
    assert!(html.contains("Ravello villas"));
}
