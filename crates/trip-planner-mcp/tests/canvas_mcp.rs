use std::io::Cursor;

use serde_json::{json, Value};
use tempfile::TempDir;
use trip_planner_core::vault::layout::{estimate_root_footprints, Rect};
use trip_planner_core::vault::{
    CreateCardInput, CreateGroupInput, CreateLinkedEntryInput, CreateTripInput,
    UpdateTripCameraInput, VaultService,
};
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

fn assert_no_geometry_keys_recursively(value: &Value, context: &str) {
    const FORBIDDEN: &[&str] = &[
        "pos_x",
        "pos_y",
        "posX",
        "posY",
        "width",
        "image_height",
        "imageHeight",
        "wrap_width",
        "wrapWidth",
    ];
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                assert!(
                    !FORBIDDEN.contains(&k.as_str()),
                    "{context}: forbidden geometry key '{k}' found in {value}"
                );
                assert_no_geometry_keys_recursively(v, context);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_no_geometry_keys_recursively(item, context);
            }
        }
        _ => {}
    }
}

fn assert_no_pairwise_overlap(rects: &[Rect]) {
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            assert!(
                !rects[i].intersects(&rects[j]),
                "root item {i} ({:?}) overlaps root item {j} ({:?})",
                rects[i],
                rects[j]
            );
        }
    }
}

#[test]
fn create_group_and_create_cards_support_atomic_batches_pastel_colors_and_reject_geometry() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Kyoto".into(),
            start_date: Some("2026-10-01".into()),
            day_count: Some(4),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let server = McpServer::new(vault);

    // 1. Tool schemas omit all raw geometry fields recursively
    let list_resp = send_stdio_messages(
        &server,
        &[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })],
    );
    let tools = list_resp[0]["result"]["tools"].as_array().unwrap();
    let tool_names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(tool_names.contains(&"create_group"));
    assert!(tool_names.contains(&"create_cards"));
    for tool in tools {
        assert_no_geometry_keys_recursively(&tool["inputSchema"], tool["name"].as_str().unwrap());
    }

    // 2. Reject invalid pastel color and raw geometry fields
    let bad_color = call_tool(
        &server,
        2,
        "create_group",
        json!({ "trip_id": trip.id, "title": "Bad", "color": "neon-green" }),
    );
    assert_tool_error(&bad_color);

    let with_coords = call_tool(
        &server,
        3,
        "create_group",
        json!({ "trip_id": trip.id, "title": "Bad", "pos_x": 100.0, "pos_y": 100.0 }),
    );
    assert_tool_error(&with_coords);

    // 3. Atomic rollback on nested subgroup validation error
    let bad_tree = call_tool(
        &server,
        4,
        "create_group",
        json!({
            "trip_id": trip.id,
            "title": "Stays",
            "color": "mint",
            "cards": [{ "title": "Hotel One" }],
            "subgroups": [{ "title": "Sub", "color": "invalid-color" }]
        }),
    );
    assert_tool_error(&bad_tree);
    assert!(server.vault().list_groups(&trip.id).unwrap().is_empty());
    assert!(server.vault().list_cards(&trip.id).unwrap().is_empty());

    // 4. Valid atomic create_group with nested subgroup + initial cards returns all IDs & no geometry
    let created = parse_tool_json(&call_tool(
        &server,
        5,
        "create_group",
        json!({
            "trip_id": trip.id,
            "title": "Stays",
            "color": "mint",
            "cards": [
                {
                    "title": "Hotel Kanra",
                    "notes": "Spacious rooms near Gojo",
                    "source_url": "https://example.com/kanra",
                    "image_fit": "fit"
                }
            ],
            "subgroups": [
                {
                    "title": "Gion Ryokans",
                    "color": "lavender",
                    "cards": [
                        { "title": "Hoshinoya", "notes": "Riverside" }
                    ]
                }
            ]
        }),
    ));
    assert_no_geometry_keys_recursively(&created, "create_group response");
    assert_eq!(created["createdGroupIds"].as_array().unwrap().len(), 2);
    assert_eq!(created["createdCardIds"].as_array().unwrap().len(), 2);
    let stays_id = created["group"]["id"].as_str().unwrap().to_string();
    assert_eq!(created["group"]["color"], "mint");
    assert_eq!(created["group"]["subgroups"][0]["color"], "lavender");
    assert_eq!(created["group"]["cards"][0]["imageFit"], "fit");

    // 5. create_cards into existing group_id
    let added = parse_tool_json(&call_tool(
        &server,
        6,
        "create_cards",
        json!({
            "trip_id": trip.id,
            "group_id": stays_id,
            "cards": [
                { "title": "Ace Hotel Kyoto", "notes": "Kengo Kuma redesign" },
                { "title": "Thousand Kyoto", "source_url": "https://example.com/thousand" }
            ]
        }),
    ));
    assert_no_geometry_keys_recursively(&added, "create_cards in group response");
    assert_eq!(added["createdCardIds"].as_array().unwrap().len(), 2);
    assert_eq!(added["cards"][0]["groupId"], stays_id);

    // 6. create_cards rollback on invalid image_fit
    let bad_cards = call_tool(
        &server,
        7,
        "create_cards",
        json!({
            "trip_id": trip.id,
            "cards": [
                { "title": "Good Card" },
                { "title": "Bad Card", "image_fit": "stretch" }
            ]
        }),
    );
    assert_tool_error(&bad_cards);
    assert_eq!(server.vault().list_cards(&trip.id).unwrap().len(), 4);

    // 7. create_cards at Canvas root forms a non-overlapping cluster
    let root_batch = parse_tool_json(&call_tool(
        &server,
        8,
        "create_cards",
        json!({
            "trip_id": trip.id,
            "cards": [
                { "title": "JR Pass Notes", "notes": "Compare regional pass" },
                { "title": "ICOCA Card", "notes": "Add to Apple Wallet" },
                { "title": "Pocket WiFi", "notes": "Pick up at KIX" },
                { "title": "Luggage Forwarding", "notes": "Yamato Takkyubin" },
                { "title": "Sim Card Backup", "notes": "eSIM option" }
            ]
        }),
    ));
    assert_no_geometry_keys_recursively(&root_batch, "create_cards root response");
    assert_eq!(root_batch["createdCardIds"].as_array().unwrap().len(), 5);

    let all_cards = server.vault().list_cards(&trip.id).unwrap();
    let all_groups = server.vault().list_groups(&trip.id).unwrap();
    let rects: Vec<Rect> = estimate_root_footprints(&all_cards, &all_groups)
        .into_iter()
        .map(|f| f.rect)
        .collect();
    assert_no_pairwise_overlap(&rects);
}

#[test]
fn update_move_and_delete_group_and_card_tools_enforce_validation_cycles_and_safe_modes() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip_a = vault
        .create_trip(CreateTripInput {
            title: "Trip A".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let trip_b = vault
        .create_trip(CreateTripInput {
            title: "Trip B".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    // User-placed root Card and Group to verify exact coordinate immutability
    let pinned_group = vault
        .create_group(CreateGroupInput {
            trip_id: trip_a.id.clone(),
            parent_group_id: None,
            title: "Pinned".into(),
            color: Some("sand".into()),
            pos_x: 123.5,
            pos_y: 87.25,
            wrap_width: Some(460.0),
        })
        .unwrap();
    let pinned_card = vault
        .create_card(CreateCardInput {
            trip_id: trip_a.id.clone(),
            title: Some("Pinned Card".into()),
            notes: Some("Keep exact coordinates".into()),
            source_url: None,
            pos_x: 680.0,
            pos_y: 110.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let other_trip_group = vault
        .create_group(CreateGroupInput {
            trip_id: trip_b.id.clone(),
            parent_group_id: None,
            title: "Other Trip Group".into(),
            color: Some("sky".into()),
            pos_x: 80.0,
            pos_y: 80.0,
            wrap_width: None,
        })
        .unwrap();

    let server = McpServer::new(vault);

    // 1. Verify all 8 Canvas tools appear in tools/list without geometry fields
    let list_resp = send_stdio_messages(
        &server,
        &[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })],
    );
    let tools = list_resp[0]["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    for expected in [
        "create_group",
        "update_group",
        "move_group",
        "delete_group",
        "create_cards",
        "update_card",
        "move_card",
        "delete_card",
    ] {
        assert!(names.contains(&expected), "missing canvas tool: {expected}");
    }
    for tool in tools {
        assert_no_geometry_keys_recursively(&tool["inputSchema"], tool["name"].as_str().unwrap());
    }

    // 2. update_group partial updates + validation + geometry immutability
    let updated_g = parse_tool_json(&call_tool(
        &server,
        2,
        "update_group",
        json!({ "group_id": pinned_group.id, "color": "rose" }),
    ));
    assert_no_geometry_keys_recursively(&updated_g, "update_group response");
    assert_eq!(updated_g["group"]["title"], "Pinned");
    assert_eq!(updated_g["group"]["color"], "rose");

    let updated_g2 = parse_tool_json(&call_tool(
        &server,
        3,
        "update_group",
        json!({ "group_id": pinned_group.id, "title": "Pinned Renamed" }),
    ));
    assert_eq!(updated_g2["group"]["title"], "Pinned Renamed");
    assert_eq!(updated_g2["group"]["color"], "rose");

    assert_tool_error(&call_tool(
        &server,
        4,
        "update_group",
        json!({ "group_id": pinned_group.id, "color": "chartreuse" }),
    ));
    assert_tool_error(&call_tool(
        &server,
        5,
        "update_group",
        json!({ "group_id": pinned_group.id, "title": "   " }),
    ));

    // 3. update_card partial updates + null clearing + image_fit validation
    let updated_c = parse_tool_json(&call_tool(
        &server,
        6,
        "update_card",
        json!({
            "card_id": pinned_card.id,
            "source_url": "https://example.com/pinned",
            "image_fit": "fit"
        }),
    ));
    assert_no_geometry_keys_recursively(&updated_c, "update_card response");
    assert_eq!(updated_c["card"]["title"], "Pinned Card");
    assert_eq!(updated_c["card"]["notes"], "Keep exact coordinates");
    assert_eq!(updated_c["card"]["sourceUrl"], "https://example.com/pinned");
    assert_eq!(updated_c["card"]["imageFit"], "fit");

    let cleared_notes = parse_tool_json(&call_tool(
        &server,
        7,
        "update_card",
        json!({ "card_id": pinned_card.id, "notes": null }),
    ));
    assert!(cleared_notes["card"]["notes"].is_null());
    assert_eq!(cleared_notes["card"]["title"], "Pinned Card");

    assert_tool_error(&call_tool(
        &server,
        8,
        "update_card",
        json!({ "card_id": pinned_card.id, "image_fit": "contain" }),
    ));

    // 4. Create hierarchy for move_group / move_card tests
    let food = parse_tool_json(&call_tool(
        &server,
        9,
        "create_group",
        json!({
            "trip_id": trip_a.id,
            "title": "Food",
            "color": "peach",
            "cards": [
                { "title": "Ramen" },
                { "title": "Tempura" }
            ],
            "subgroups": [
                {
                    "title": "Coffee",
                    "color": "lemon",
                    "cards": [{ "title": "Weekenders" }]
                }
            ]
        }),
    ));
    let food_id = food["group"]["id"].as_str().unwrap().to_string();
    let ramen_id = food["group"]["cards"][0]["id"].as_str().unwrap().to_string();
    let tempura_id = food["group"]["cards"][1]["id"].as_str().unwrap().to_string();
    let coffee_id = food["group"]["subgroups"][0]["id"].as_str().unwrap().to_string();

    // Reorder Tempura before Ramen inside Food
    let moved_tempura = parse_tool_json(&call_tool(
        &server,
        10,
        "move_card",
        json!({
            "card_id": tempura_id,
            "target_group_id": food_id,
            "target_index": 0
        }),
    ));
    assert_no_geometry_keys_recursively(&moved_tempura, "move_card response");
    assert_eq!(moved_tempura["card"]["sortOrder"], 0);

    // Cycle prevention: moving Food into its child Coffee must fail
    assert_tool_error(&call_tool(
        &server,
        11,
        "move_group",
        json!({
            "group_id": food_id,
            "target_parent_group_id": coffee_id
        }),
    ));
    // Self-move cycle prevention
    assert_tool_error(&call_tool(
        &server,
        12,
        "move_group",
        json!({
            "group_id": food_id,
            "target_parent_group_id": food_id
        }),
    ));
    // Cross-trip prevention
    assert_tool_error(&call_tool(
        &server,
        13,
        "move_card",
        json!({
            "card_id": ramen_id,
            "target_group_id": other_trip_group.id
        }),
    ));
    assert_tool_error(&call_tool(
        &server,
        14,
        "move_group",
        json!({
            "group_id": coffee_id,
            "target_parent_group_id": other_trip_group.id
        }),
    ));

    // Root no-op move on already-root pinned items must NOT change their coordinates
    parse_tool_json(&call_tool(
        &server,
        15,
        "move_group",
        json!({ "group_id": pinned_group.id, "target_parent_group_id": null }),
    ));
    parse_tool_json(&call_tool(
        &server,
        16,
        "move_card",
        json!({ "card_id": pinned_card.id, "target_group_id": null }),
    ));

    // Extract nested Coffee subgroup and Ramen card to root Canvas
    let extracted_coffee = parse_tool_json(&call_tool(
        &server,
        17,
        "move_group",
        json!({ "group_id": coffee_id, "target_parent_group_id": null }),
    ));
    assert!(extracted_coffee["group"]["parentGroupId"].is_null());

    let extracted_ramen = parse_tool_json(&call_tool(
        &server,
        18,
        "move_card",
        json!({ "card_id": ramen_id, "target_group_id": null }),
    ));
    assert!(extracted_ramen["card"]["groupId"].is_null());

    // 5. delete_card safe schedule modes
    let days = server.vault().get_trip_schedule_days(&trip_a.id).unwrap();
    let day1_all_day_id = days[0].sections[0].id.clone();
    server
        .vault()
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_all_day_id.clone(),
            card_id: ramen_id.clone(),
            notes: Some("Lunch spot".into()),
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();
    server
        .vault()
        .create_linked_entry(CreateLinkedEntryInput {
            section_id: day1_all_day_id.clone(),
            card_id: tempura_id.clone(),
            notes: None,
            price_min_minor: None,
            price_max_minor: None,
            travel_mode_override: None,
        })
        .unwrap();

    // Deleting linked card without mode fails safely
    assert_tool_error(&call_tool(
        &server,
        19,
        "delete_card",
        json!({ "card_id": ramen_id }),
    ));
    assert!(server
        .vault()
        .list_cards(&trip_a.id)
        .unwrap()
        .iter()
        .any(|c| c.id == ramen_id));

    // detach_entries converts linked entry to standalone and deletes the card
    let detached = parse_tool_json(&call_tool(
        &server,
        20,
        "delete_card",
        json!({ "card_id": ramen_id, "mode": "detach_entries" }),
    ));
    assert_eq!(detached["deletedCardId"], ramen_id);
    let days_after_detach = server.vault().get_trip_schedule_days(&trip_a.id).unwrap();
    let detached_entry = days_after_detach[0].sections[0]
        .entries
        .iter()
        .find(|e| e.title.as_deref() == Some("Ramen"))
        .expect("detached entry should preserve card title as standalone");
    assert!(detached_entry.card_id.is_none());

    // delete_entries deletes linked entry and the card
    parse_tool_json(&call_tool(
        &server,
        21,
        "delete_card",
        json!({ "card_id": tempura_id, "mode": "delete_entries" }),
    ));
    let days_after_del = server.vault().get_trip_schedule_days(&trip_a.id).unwrap();
    assert_eq!(days_after_del[0].sections[0].entries.len(), 1);

    // 6. delete_group promotes children non-destructively (top-level group with card)
    let del_coffee = parse_tool_json(&call_tool(
        &server,
        22,
        "delete_group",
        json!({ "group_id": coffee_id }),
    ));
    assert_eq!(del_coffee["deletedGroupId"], coffee_id);
    assert!(del_coffee["promotedToParentGroupId"].is_null());
    assert_eq!(del_coffee["promotedCardIds"].as_array().unwrap().len(), 1);

    // Verify zero pairwise overlap and exact immutability of pinned items
    let final_cards = server.vault().list_cards(&trip_a.id).unwrap();
    let final_groups = server.vault().list_groups(&trip_a.id).unwrap();
    let rects: Vec<Rect> = estimate_root_footprints(&final_cards, &final_groups)
        .into_iter()
        .map(|f| f.rect)
        .collect();
    assert_no_pairwise_overlap(&rects);

    let pg = final_groups.iter().find(|g| g.id == pinned_group.id).unwrap();
    assert_eq!((pg.pos_x, pg.pos_y, pg.wrap_width), (123.5, 87.25, Some(460.0)));
    let pc = final_cards.iter().find(|c| c.id == pinned_card.id).unwrap();
    assert_eq!((pc.pos_x, pc.pos_y), (680.0, 110.0));
}

#[test]
fn sequential_empty_groups_heavy_population_extraction_and_deletion_preserve_zero_overlap_and_camera() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Japan 2 Weeks".into(),
            start_date: Some("2026-11-01".into()),
            day_count: Some(7),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    // Set a specific user camera and pre-existing user-placed root items
    vault
        .update_trip_camera(UpdateTripCameraInput {
            trip_id: trip.id.clone(),
            camera_x: -345.5,
            camera_y: 210.25,
            camera_zoom: 1.35,
        })
        .unwrap();
    let user_g = vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "User Manual Group".into(),
            color: Some("sand".into()),
            pos_x: 150.0,
            pos_y: 90.0,
            wrap_width: Some(500.0),
        })
        .unwrap();
    let user_c = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("User Manual Card".into()),
            notes: Some("Placed manually by traveler".into()),
            source_url: None,
            pos_x: 90.0,
            pos_y: 520.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let server = McpServer::new(vault);
    let mut req_id = 100;

    // 1. Create 3 empty top-level Groups sequentially (before adding any Cards to them!)
    let mut group_ids = Vec::new();
    for (title, color) in [
        ("Kyoto Stays", "mint"),
        ("Kyoto Food", "peach"),
        ("Day Trips", "sky"),
    ] {
        req_id += 1;
        let created = parse_tool_json(&call_tool(
            &server,
            req_id,
            "create_group",
            json!({
                "trip_id": trip.id,
                "title": title,
                "color": color
            }),
        ));
        group_ids.push(created["group"]["id"].as_str().unwrap().to_string());
    }

    // 2. Heavily populate ALL 3 originally-empty Groups with rich multi-line Cards + a nested subgroup
    for (g_idx, gid) in group_ids.iter().enumerate() {
        let cards_payload: Vec<Value> = (0..6)
            .map(|c_idx| {
                json!({
                    "title": format!("Option {g_idx}-{c_idx}: Long Descriptive Venue Name Near Station"),
                    "notes": format!("Line 1 note for {g_idx}-{c_idx}\nLine 2 with extra details about opening hours and booking.\nLine 3 cost estimate."),
                    "source_url": format!("https://example.com/{g_idx}/{c_idx}")
                })
            })
            .collect();
        req_id += 1;
        parse_tool_json(&call_tool(
            &server,
            req_id,
            "create_cards",
            json!({
                "trip_id": trip.id,
                "group_id": gid,
                "cards": cards_payload
            }),
        ));
    }

    // Also add a nested subgroup inside Group 1
    req_id += 1;
    let nested_sub = parse_tool_json(&call_tool(
        &server,
        req_id,
        "create_group",
        json!({
            "trip_id": trip.id,
            "parent_group_id": group_ids[1],
            "title": "Late Night Izakayas",
            "color": "rose",
            "cards": [
                { "title": "Pontocho Alley", "notes": "Walk along the canal" },
                { "title": "Omoide Yokocho", "notes": "Yakitori counters" }
            ]
        }),
    ));
    let nested_sub_id = nested_sub["group"]["id"].as_str().unwrap().to_string();

    // Check zero overlap right after heavy population of originally empty groups!
    {
        let cards = server.vault().list_cards(&trip.id).unwrap();
        let groups = server.vault().list_groups(&trip.id).unwrap();
        let rects: Vec<Rect> = estimate_root_footprints(&cards, &groups)
            .into_iter()
            .map(|f| f.rect)
            .collect();
        assert_no_pairwise_overlap(&rects);
    }

    // 3. Add a 4th and 5th top-level Group (forcing a row wrap cleanly below the heavily populated row)
    for (title, color) in [("Osaka", "lavender"), ("Tokyo", "lemon")] {
        req_id += 1;
        parse_tool_json(&call_tool(
            &server,
            req_id,
            "create_group",
            json!({
                "trip_id": trip.id,
                "title": title,
                "color": color,
                "cards": [
                    { "title": format!("{title} Highlight 1") },
                    { "title": format!("{title} Highlight 2") }
                ]
            }),
        ));
    }

    // 4. Create an ungrouped root Card batch
    req_id += 1;
    parse_tool_json(&call_tool(
        &server,
        req_id,
        "create_cards",
        json!({
            "trip_id": trip.id,
            "cards": [
                { "title": "Packing List", "notes": "Adapter\nRain jacket\nWalking shoes" },
                { "title": "Transit Notes", "notes": "Suica on iPhone" },
                { "title": "Emergency Info", "source_url": "https://example.com/help" }
            ]
        }),
    ));

    // 5. Extract nested subgroup to root, and delete top-level Group 0 (promoting its 6 cards to root)
    req_id += 1;
    parse_tool_json(&call_tool(
        &server,
        req_id,
        "move_group",
        json!({ "group_id": nested_sub_id, "target_parent_group_id": null }),
    ));

    req_id += 1;
    let deleted_g0 = parse_tool_json(&call_tool(
        &server,
        req_id,
        "delete_group",
        json!({ "group_id": group_ids[0] }),
    ));
    assert_eq!(deleted_g0["promotedCardIds"].as_array().unwrap().len(), 6);

    // 6. Final strict invariant checks:
    //    (a) ZERO pairwise bounding-box intersections among all root items
    let snapshot = server.vault().load_full_trip_snapshot(&trip.id).unwrap();
    let final_rects: Vec<Rect> = estimate_root_footprints(&snapshot.cards, &snapshot.groups)
        .into_iter()
        .map(|f| f.rect)
        .collect();
    assert!(final_rects.len() >= 15, "expected many root items on canvas");
    assert_no_pairwise_overlap(&final_rects);

    //    (b) Pre-existing user-placed root Group and Card are at their EXACT original coordinates
    let ug = snapshot
        .groups
        .iter()
        .find(|g| g.id == user_g.id)
        .expect("user group must still exist");
    assert_eq!((ug.pos_x, ug.pos_y, ug.wrap_width), (150.0, 90.0, Some(500.0)));
    let uc = snapshot
        .cards
        .iter()
        .find(|c| c.id == user_c.id)
        .expect("user card must still exist");
    assert_eq!((uc.pos_x, uc.pos_y), (90.0, 520.0));

    //    (c) Trip camera is 100% untouched
    assert_eq!(snapshot.trip.camera_x, -345.5);
    assert_eq!(snapshot.trip.camera_y, 210.25);
    assert_eq!(snapshot.trip.camera_zoom, 1.35);
    assert!(snapshot.trip.camera_initialized);
}

#[test]
fn delete_group_handles_nested_promotion_and_surrounded_top_level_mixed_children_without_overlap() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Surrounded Canvas".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    // Surround a target top-level Group on left, right, and directly below with user-placed Groups
    let left_user = vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Left Neighbor".into(),
            color: Some("sky".into()),
            pos_x: 80.0,
            pos_y: 80.0,
            wrap_width: Some(400.0),
        })
        .unwrap();
    let target_group = vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "To Ungroup".into(),
            color: Some("mint".into()),
            pos_x: 540.0,
            pos_y: 80.0,
            wrap_width: Some(600.0),
        })
        .unwrap();
    let right_user = vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Right Neighbor".into(),
            color: Some("peach".into()),
            pos_x: 1200.0,
            pos_y: 80.0,
            wrap_width: Some(400.0),
        })
        .unwrap();
    let below_user = vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Below Neighbor".into(),
            color: Some("sand".into()),
            pos_x: 540.0,
            pos_y: 420.0,
            wrap_width: Some(600.0),
        })
        .unwrap();

    let server = McpServer::new(vault);

    // Populate target_group with 3 cards + 2 nested subgroups (one with a grandchild subgroup)
    let sub1 = parse_tool_json(&call_tool(
        &server,
        1,
        "create_group",
        json!({
            "trip_id": trip.id,
            "parent_group_id": target_group.id,
            "title": "Sub 1",
            "color": "lavender",
            "cards": [
                { "title": "Sub1 Card A" },
                { "title": "Sub1 Card B" }
            ],
            "subgroups": [
                {
                    "title": "Grandchild",
                    "color": "rose",
                    "cards": [{ "title": "Deep Card" }]
                }
            ]
        }),
    ));
    let sub1_id = sub1["group"]["id"].as_str().unwrap().to_string();
    let grandchild_id = sub1["group"]["subgroups"][0]["id"].as_str().unwrap().to_string();

    let sub2 = parse_tool_json(&call_tool(
        &server,
        2,
        "create_group",
        json!({
            "trip_id": trip.id,
            "parent_group_id": target_group.id,
            "title": "Sub 2",
            "color": "lemon",
            "cards": [{ "title": "Sub2 Card" }]
        }),
    ));
    let _sub2_id = sub2["group"]["id"].as_str().unwrap().to_string();

    parse_tool_json(&call_tool(
        &server,
        3,
        "create_cards",
        json!({
            "trip_id": trip.id,
            "group_id": target_group.id,
            "cards": [
                { "title": "Direct Card 1", "notes": "Note 1" },
                { "title": "Direct Card 2", "notes": "Note 2" },
                { "title": "Direct Card 3", "notes": "Note 3" }
            ]
        }),
    ));

    // First delete nested Sub 1 -> its cards & Grandchild promote into target_group
    let del_nested = parse_tool_json(&call_tool(
        &server,
        4,
        "delete_group",
        json!({ "group_id": sub1_id }),
    ));
    assert_eq!(del_nested["promotedToParentGroupId"], target_group.id);
    assert_eq!(del_nested["promotedCardIds"].as_array().unwrap().len(), 2);
    assert_eq!(
        del_nested["promotedGroupIds"],
        json!([grandchild_id])
    );

    // Now delete top-level target_group -> promotes 5 Cards + 2 sub-Groups (Grandchild, Sub 2)
    // onto a tightly surrounded Canvas without overlapping any neighbor or each other!
    let del_top = parse_tool_json(&call_tool(
        &server,
        5,
        "delete_group",
        json!({ "group_id": target_group.id }),
    ));
    assert!(del_top["promotedToParentGroupId"].is_null());
    assert_eq!(del_top["promotedCardIds"].as_array().unwrap().len(), 5);
    assert_eq!(del_top["promotedGroupIds"].as_array().unwrap().len(), 2);

    let cards = server.vault().list_cards(&trip.id).unwrap();
    let groups = server.vault().list_groups(&trip.id).unwrap();
    let footprints = estimate_root_footprints(&cards, &groups);
    assert_no_pairwise_overlap(&footprints.iter().map(|f| f.rect).collect::<Vec<_>>());

    // All 3 surrounding user-placed Groups MUST stay at their exact original coordinates
    let find_pos = |id: &str| {
        let g = groups.iter().find(|g| g.id == id).unwrap();
        (g.pos_x, g.pos_y)
    };
    assert_eq!(find_pos(&left_user.id), (80.0, 80.0));
    assert_eq!(find_pos(&right_user.id), (1200.0, 80.0));
    assert_eq!(find_pos(&below_user.id), (540.0, 420.0));
}
