use std::io::Cursor;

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
fn tools_list_and_server_instructions_advertise_category_tools() {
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
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1.0" }
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/list"
            }),
        ],
    );

    let instructions = responses[0]["result"]["instructions"].as_str().unwrap();
    assert!(
        instructions.contains("Categor"),
        "SERVER_INSTRUCTIONS should mention Categories: {instructions}"
    );

    let tools = responses[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 29);
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    for expected in [
        "list_categories",
        "create_category",
        "update_category",
        "delete_category",
    ] {
        assert!(
            names.contains(&expected),
            "tools/list missing expected tool '{expected}'"
        );
    }
}

#[test]
fn category_crud_tools_list_create_update_delete_and_validate() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Lisbon Spring".into(),
            start_date: None,
            day_count: Some(3),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let server = McpServer::new(vault);

    // 1. list_categories returns the 3 seeded defaults in order
    let listed = parse_tool_json(&call_tool(
        &server,
        1,
        "list_categories",
        json!({ "trip_id": trip.id }),
    ));
    let categories = listed["categories"].as_array().unwrap();
    assert_eq!(categories.len(), 3);
    assert_eq!(categories[0]["name"], "Places to Go");
    assert_eq!(categories[0]["color"], "sky");
    assert_eq!(categories[0]["sortOrder"], 0);
    assert_eq!(categories[1]["name"], "Places to Eat");
    assert_eq!(categories[1]["color"], "peach");
    assert_eq!(categories[1]["sortOrder"], 1);
    assert_eq!(categories[2]["name"], "Places to Stay");
    assert_eq!(categories[2]["color"], "lavender");
    assert_eq!(categories[2]["sortOrder"], 2);

    // Unknown trip fails cleanly
    let unknown_trip_err = assert_tool_error(&call_tool(
        &server,
        2,
        "list_categories",
        json!({ "trip_id": "missing-trip" }),
    ));
    assert!(unknown_trip_err.to_lowercase().contains("not found"));

    // 2. create_category adds a custom Category (and defaults color to 'sky' when omitted)
    let created = parse_tool_json(&call_tool(
        &server,
        3,
        "create_category",
        json!({
            "trip_id": trip.id,
            "name": "Viewpoints",
            "color": "mint"
        }),
    ));
    let viewpoints_id = created["category"]["id"].as_str().unwrap().to_string();
    assert_eq!(created["category"]["name"], "Viewpoints");
    assert_eq!(created["category"]["color"], "mint");
    assert_eq!(created["category"]["sortOrder"], 3);

    let created_default_color = parse_tool_json(&call_tool(
        &server,
        4,
        "create_category",
        json!({
            "trip_id": trip.id,
            "name": "Transit"
        }),
    ));
    assert_eq!(created_default_color["category"]["color"], "sky");

    // Validation errors on create_category: empty name, case-insensitive duplicate, invalid color
    let empty_err = assert_tool_error(&call_tool(
        &server,
        5,
        "create_category",
        json!({ "trip_id": trip.id, "name": "   " }),
    ));
    assert!(empty_err.to_lowercase().contains("empty"));

    let dup_err = assert_tool_error(&call_tool(
        &server,
        6,
        "create_category",
        json!({ "trip_id": trip.id, "name": "  viewpoints  ", "color": "rose" }),
    ));
    assert!(dup_err.to_lowercase().contains("already exists"));

    let color_err = assert_tool_error(&call_tool(
        &server,
        7,
        "create_category",
        json!({ "trip_id": trip.id, "name": "Gear", "color": "neon-green" }),
    ));
    assert!(color_err.to_lowercase().contains("invalid"));

    // 3. update_category supports partial updates (name only, color only, or both)
    let renamed = parse_tool_json(&call_tool(
        &server,
        8,
        "update_category",
        json!({
            "category_id": viewpoints_id,
            "name": "Miradouros"
        }),
    ));
    assert_eq!(renamed["category"]["name"], "Miradouros");
    assert_eq!(renamed["category"]["color"], "mint");

    let recolored = parse_tool_json(&call_tool(
        &server,
        9,
        "update_category",
        json!({
            "category_id": viewpoints_id,
            "color": "lemon"
        }),
    ));
    assert_eq!(recolored["category"]["name"], "Miradouros");
    assert_eq!(recolored["category"]["color"], "lemon");

    // Validation errors on update_category: duplicate name, invalid color, unknown ID
    let update_dup = assert_tool_error(&call_tool(
        &server,
        10,
        "update_category",
        json!({ "category_id": viewpoints_id, "name": "places to eat" }),
    ));
    assert!(update_dup.to_lowercase().contains("already exists"));

    let update_bad_color = assert_tool_error(&call_tool(
        &server,
        11,
        "update_category",
        json!({ "category_id": viewpoints_id, "color": "chartreuse" }),
    ));
    assert!(update_bad_color.to_lowercase().contains("invalid"));

    let update_missing = assert_tool_error(&call_tool(
        &server,
        12,
        "update_category",
        json!({ "category_id": "no-such-cat", "name": "Valid" }),
    ));
    assert!(update_missing.to_lowercase().contains("not found"));

    // 4. delete_category is non-destructive: resets assigned Cards to uncategorized without deleting them
    let card = server
        .vault()
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Miradouro da Senhora do Monte".into()),
            notes: None,
            source_url: None,
            category_id: Some(viewpoints_id.clone()),
            pos_x: 0.0,
            pos_y: 0.0,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    assert_eq!(card.category_id.as_deref(), Some(viewpoints_id.as_str()));

    let deleted = parse_tool_json(&call_tool(
        &server,
        13,
        "delete_category",
        json!({ "category_id": viewpoints_id }),
    ));
    assert_eq!(deleted["deletedCategoryId"], viewpoints_id);
    assert_eq!(deleted["clearedCardCount"], 1);

    let snapshot = server.vault().get_trip_snapshot(&trip.id).unwrap();
    assert_eq!(snapshot.cards.len(), 1);
    assert_eq!(snapshot.cards[0].id, card.id);
    assert_eq!(snapshot.cards[0].category_id, None);
    assert!(!snapshot.categories.iter().any(|c| c.id == viewpoints_id));

    // Deleting an unknown category returns clean error
    let delete_missing = assert_tool_error(&call_tool(
        &server,
        14,
        "delete_category",
        json!({ "category_id": viewpoints_id }),
    ));
    assert!(delete_missing.to_lowercase().contains("not found"));
}

#[test]
fn get_trip_and_card_tools_handle_categories_atomically_and_distinguish_omitted_vs_null() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip_a = vault
        .create_trip(CreateTripInput {
            title: "Kyoto".into(),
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
            title: "Osaka".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let server = McpServer::new(vault);

    // Fetch seeded Categories for Trip A and Trip B
    let cats_a = parse_tool_json(&call_tool(
        &server,
        1,
        "list_categories",
        json!({ "trip_id": trip_a.id }),
    ));
    let go_id = cats_a["categories"][0]["id"].as_str().unwrap().to_string();
    let eat_id = cats_a["categories"][1]["id"].as_str().unwrap().to_string();
    let stay_id = cats_a["categories"][2]["id"].as_str().unwrap().to_string();

    let cats_b = parse_tool_json(&call_tool(
        &server,
        2,
        "list_categories",
        json!({ "trip_id": trip_b.id }),
    ));
    let other_trip_cat_id = cats_b["categories"][0]["id"].as_str().unwrap().to_string();

    // 1. create_cards accepts optional category_id (some categorized, some uncategorized)
    let created_cards = parse_tool_json(&call_tool(
        &server,
        3,
        "create_cards",
        json!({
            "trip_id": trip_a.id,
            "cards": [
                { "title": "Fushimi Inari", "category_id": go_id },
                { "title": "Mystery Spot" }
            ]
        }),
    ));
    let cards_arr = created_cards["cards"].as_array().unwrap();
    assert_eq!(cards_arr.len(), 2);
    assert_eq!(cards_arr[0]["categoryId"], go_id);
    assert_eq!(cards_arr[1]["categoryId"], Value::Null);
    let inari_card_id = cards_arr[0]["id"].as_str().unwrap().to_string();
    let mystery_card_id = cards_arr[1]["id"].as_str().unwrap().to_string();

    // create_cards atomically rejects unknown or cross-trip category_id (no partial cards created)
    let bad_cat_cards = assert_tool_error(&call_tool(
        &server,
        4,
        "create_cards",
        json!({
            "trip_id": trip_a.id,
            "cards": [
                { "title": "Valid Card", "category_id": eat_id },
                { "title": "Cross-Trip Card", "category_id": other_trip_cat_id }
            ]
        }),
    ));
    assert!(
        bad_cat_cards.to_lowercase().contains("different trip")
            || bad_cat_cards.to_lowercase().contains("category")
    );
    assert_eq!(server.vault().get_trip_snapshot(&trip_a.id).unwrap().cards.len(), 2);

    let unknown_cat_cards = assert_tool_error(&call_tool(
        &server,
        5,
        "create_cards",
        json!({
            "trip_id": trip_a.id,
            "cards": [
                { "title": "Unknown Cat Card", "category_id": "cat-does-not-exist" }
            ]
        }),
    ));
    assert!(unknown_cat_cards.to_lowercase().contains("not found"));
    assert_eq!(server.vault().get_trip_snapshot(&trip_a.id).unwrap().cards.len(), 2);

    // 2. create_group accepts category_id on direct cards and nested subgroup cards
    let created_group = parse_tool_json(&call_tool(
        &server,
        6,
        "create_group",
        json!({
            "trip_id": trip_a.id,
            "title": "Gion Evening",
            "color": "peach",
            "cards": [
                { "title": "Nishiki Ramen", "category_id": eat_id }
            ],
            "subgroups": [
                {
                    "title": "Ryokans",
                    "color": "lavender",
                    "cards": [
                        { "title": "Hoshinoya Kyoto", "category_id": stay_id },
                        { "title": "Backup Note" }
                    ]
                }
            ]
        }),
    ));
    assert_eq!(created_group["group"]["cards"][0]["categoryId"], eat_id);
    assert_eq!(
        created_group["group"]["subgroups"][0]["cards"][0]["categoryId"],
        stay_id
    );
    assert_eq!(
        created_group["group"]["subgroups"][0]["cards"][1]["categoryId"],
        Value::Null
    );

    // create_group atomically rejects cross-trip category_id inside a nested subgroup
    let bad_group_err = assert_tool_error(&call_tool(
        &server,
        7,
        "create_group",
        json!({
            "trip_id": trip_a.id,
            "title": "Should Roll Back",
            "subgroups": [
                {
                    "title": "Nested Bad",
                    "cards": [
                        { "title": "Bad", "category_id": other_trip_cat_id }
                    ]
                }
            ]
        }),
    ));
    assert!(bad_group_err.to_lowercase().contains("different trip"));
    assert_eq!(
        server
            .vault()
            .get_trip_snapshot(&trip_a.id)
            .unwrap()
            .groups
            .len(),
        2
    );

    // 3. get_trip returns top-level categories AND categoryId + resolved categoryName on every SemanticCard
    let trip_view = parse_tool_json(&call_tool(
        &server,
        8,
        "get_trip",
        json!({ "trip_id": trip_a.id }),
    ));
    let top_categories = trip_view["categories"].as_array().unwrap();
    assert_eq!(top_categories.len(), 3);
    assert_eq!(top_categories[0]["id"], go_id);
    assert_eq!(top_categories[0]["name"], "Places to Go");
    assert_eq!(top_categories[0]["color"], "sky");
    assert_eq!(top_categories[0]["sortOrder"], 0);

    // Check ungrouped cards
    let ungrouped = trip_view["canvas"]["ungroupedCards"].as_array().unwrap();
    let inari_view = ungrouped.iter().find(|c| c["id"] == inari_card_id).unwrap();
    assert_eq!(inari_view["categoryId"], go_id);
    assert_eq!(inari_view["categoryName"], "Places to Go");
    let mystery_view = ungrouped.iter().find(|c| c["id"] == mystery_card_id).unwrap();
    assert_eq!(mystery_view["categoryId"], Value::Null);
    assert_eq!(mystery_view["categoryName"], Value::Null);

    // Check grouped + nested subgroup cards
    let gion_group = &trip_view["canvas"]["groups"][0];
    assert_eq!(gion_group["cards"][0]["categoryId"], eat_id);
    assert_eq!(gion_group["cards"][0]["categoryName"], "Places to Eat");
    let ryokan_sub = &gion_group["subgroups"][0];
    assert_eq!(ryokan_sub["cards"][0]["categoryId"], stay_id);
    assert_eq!(ryokan_sub["cards"][0]["categoryName"], "Places to Stay");
    assert_eq!(ryokan_sub["cards"][1]["categoryId"], Value::Null);
    assert_eq!(ryokan_sub["cards"][1]["categoryName"], Value::Null);

    // 4. update_card: omitted category_id preserves existing, valid ID changes it, explicit null clears it
    let kept_category = parse_tool_json(&call_tool(
        &server,
        9,
        "update_card",
        json!({
            "card_id": inari_card_id,
            "notes": "Go at sunrise"
        }),
    ));
    assert_eq!(kept_category["card"]["notes"], "Go at sunrise");
    assert_eq!(kept_category["card"]["categoryId"], go_id);

    let changed_category = parse_tool_json(&call_tool(
        &server,
        10,
        "update_card",
        json!({
            "card_id": inari_card_id,
            "category_id": eat_id
        }),
    ));
    assert_eq!(changed_category["card"]["categoryId"], eat_id);

    // Cross-trip category rejected on update_card without mutating card
    let bad_update = assert_tool_error(&call_tool(
        &server,
        11,
        "update_card",
        json!({
            "card_id": inari_card_id,
            "category_id": other_trip_cat_id
        }),
    ));
    assert!(bad_update.to_lowercase().contains("different trip"));

    let cleared_category = parse_tool_json(&call_tool(
        &server,
        12,
        "update_card",
        json!({
            "card_id": inari_card_id,
            "category_id": null
        }),
    ));
    assert_eq!(cleared_category["card"]["categoryId"], Value::Null);

    // Confirm get_trip reflects cleared category as null
    let after_clear = parse_tool_json(&call_tool(
        &server,
        13,
        "get_trip",
        json!({ "trip_id": trip_a.id }),
    ));
    let inari_after = after_clear["canvas"]["ungroupedCards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == inari_card_id)
        .unwrap();
    assert_eq!(inari_after["categoryId"], Value::Null);
    assert_eq!(inari_after["categoryName"], Value::Null);
}

#[test]
fn export_itinerary_html_via_mcp_includes_category_pills_for_categorized_cards() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);

    let created_trip = parse_tool_json(&call_tool(
        &server,
        1,
        "create_trip",
        json!({ "title": "Oaxaca", "day_count": 1 }),
    ));
    let trip_id = created_trip["trip"]["id"].as_str().unwrap().to_string();

    let created_cat = parse_tool_json(&call_tool(
        &server,
        2,
        "create_category",
        json!({ "trip_id": trip_id, "name": "Mezcalerias", "color": "rose" }),
    ));
    let cat_id = created_cat["category"]["id"].as_str().unwrap().to_string();

    let created_cards = parse_tool_json(&call_tool(
        &server,
        3,
        "create_cards",
        json!({
            "trip_id": trip_id,
            "cards": [
                { "title": "In Situ", "category_id": cat_id },
                { "title": "Backup Mezcaleria", "category_id": cat_id }
            ]
        }),
    ));
    let scheduled_card_id = created_cards["cards"][0]["id"].as_str().unwrap().to_string();

    parse_tool_json(&call_tool(
        &server,
        4,
        "add_schedule_entries",
        json!({
            "trip_id": trip_id,
            "entries": [
                { "day_number": 1, "card_id": scheduled_card_id }
            ]
        }),
    ));

    let out_path = tmp.path().join("oaxaca-itinerary.html");
    parse_tool_json(&call_tool(
        &server,
        5,
        "export_itinerary_html",
        json!({
            "trip_id": trip_id,
            "output_path": out_path.to_str().unwrap(),
            "include_backup_ideas": true
        }),
    ));

    let html = std::fs::read_to_string(&out_path).unwrap();
    assert!(html.contains("In Situ"));
    assert!(html.contains("Backup Mezcaleria"));
    assert_eq!(html.matches("category-pill cat-rose").count(), 2);
    assert_eq!(html.matches("Mezcalerias").count(), 2);
}
