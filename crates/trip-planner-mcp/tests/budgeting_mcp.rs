use std::fs;
use std::io::Cursor;

use serde_json::{json, Value};
use tempfile::TempDir;
use trip_planner_core::vault::VaultService;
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
fn trip_tools_support_currency_budget_clear_and_validation() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);

    // Default currency (CNY) and no budget
    let default_created = parse_tool_json(&call_tool(
        &server,
        1,
        "create_trip",
        json!({ "title": "Default Trip" }),
    ));
    assert_eq!(default_created["trip"]["currency"], "CNY");
    assert!(default_created["trip"]["budget"].is_null());
    assert!(default_created["trip"]["budgetFormatted"].is_null());

    // Custom currency and decimal budget
    let created = parse_tool_json(&call_tool(
        &server,
        2,
        "create_trip",
        json!({
            "title": "Tokyo Ramen Run",
            "day_count": 2,
            "currency": "jpy",
            "budget": 125000.5
        }),
    ));
    let trip_id = created["trip"]["id"].as_str().unwrap().to_string();
    assert_eq!(created["trip"]["currency"], "JPY");
    assert_eq!(created["trip"]["budget"], json!(125000.5));
    assert_eq!(created["trip"]["budgetFormatted"], "JP¥125,000.50");

    // list_trips includes currency & budget
    let listed = parse_tool_json(&call_tool(&server, 3, "list_trips", json!({})));
    let tokyo = listed["trips"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == trip_id)
        .unwrap();
    assert_eq!(tokyo["currency"], "JPY");
    assert_eq!(tokyo["budget"], json!(125000.5));
    assert_eq!(tokyo["budgetFormatted"], "JP¥125,000.50");

    // update_trip: relabel currency without converting budget
    let relabeled = parse_tool_json(&call_tool(
        &server,
        4,
        "update_trip",
        json!({
            "trip_id": trip_id,
            "currency": "USD"
        }),
    ));
    assert_eq!(relabeled["trip"]["currency"], "USD");
    assert_eq!(relabeled["trip"]["budget"], json!(125000.5));
    assert_eq!(relabeled["trip"]["budgetFormatted"], "$125,000.50");

    // update_trip: clear budget with explicit null
    let cleared = parse_tool_json(&call_tool(
        &server,
        5,
        "update_trip",
        json!({
            "trip_id": trip_id,
            "budget": null
        }),
    ));
    assert_eq!(cleared["trip"]["currency"], "USD");
    assert!(cleared["trip"]["budget"].is_null());
    assert!(cleared["trip"]["budgetFormatted"].is_null());

    // Validation errors: negative budget, >2 decimal places, invalid currency
    let neg_err = assert_tool_error(&call_tool(
        &server,
        6,
        "update_trip",
        json!({ "trip_id": trip_id, "budget": -10 }),
    ));
    assert!(neg_err.to_lowercase().contains("negative"));

    let precision_err = assert_tool_error(&call_tool(
        &server,
        7,
        "update_trip",
        json!({ "trip_id": trip_id, "budget": 12.345 }),
    ));
    assert!(precision_err.contains("2 decimal"));

    let currency_err = assert_tool_error(&call_tool(
        &server,
        8,
        "update_trip",
        json!({ "trip_id": trip_id, "currency": "US" }),
    ));
    assert!(currency_err.to_lowercase().contains("currency"));
}

#[test]
fn canvas_and_schedule_tools_support_prices_overrides_standalone_categories_and_validation() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);

    let created = parse_tool_json(&call_tool(
        &server,
        1,
        "create_trip",
        json!({
            "title": "Lisbon Weekend",
            "day_count": 2,
            "currency": "EUR",
            "budget": 500
        }),
    ));
    let trip_id = created["trip"]["id"].as_str().unwrap().to_string();

    let cats = parse_tool_json(&call_tool(
        &server,
        2,
        "list_categories",
        json!({ "trip_id": trip_id }),
    ));
    let stay_cat_id = cats["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Places to Stay")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let eat_cat_id = cats["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Places to Eat")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // create_group with card specs using price_min/price_max and camelCase aliases
    let group_res = parse_tool_json(&call_tool(
        &server,
        3,
        "create_group",
        json!({
            "trip_id": trip_id,
            "title": "Hotels",
            "color": "lavender",
            "cards": [
                {
                    "title": "Alfama Boutique",
                    "category_id": stay_cat_id,
                    "price_min": 140,
                    "price_max": 180
                },
                {
                    "title": "Free Miradouro",
                    "priceMin": 0
                }
            ]
        }),
    ));
    let group_cards = group_res["group"]["cards"].as_array().unwrap();
    let hotel_card_id = group_cards[0]["id"].as_str().unwrap().to_string();
    assert_eq!(group_cards[0]["price"]["min"], json!(140));
    assert_eq!(group_cards[0]["price"]["max"], json!(180));
    assert_eq!(group_cards[0]["price"]["formatted"], "€140–€180");
    assert_eq!(group_cards[1]["price"]["min"], json!(0));
    assert_eq!(group_cards[1]["price"]["max"], json!(0));
    assert_eq!(group_cards[1]["price"]["formatted"], "Free");

    // create_cards with exact price (price_min alone)
    let cards_res = parse_tool_json(&call_tool(
        &server,
        4,
        "create_cards",
        json!({
            "trip_id": trip_id,
            "cards": [
                {
                    "title": "Time Out Market",
                    "category_id": eat_cat_id,
                    "price_min": 25.5
                }
            ]
        }),
    ));
    let market_card_id = cards_res["cards"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(cards_res["cards"][0]["price"]["min"], json!(25.5));
    assert_eq!(cards_res["cards"][0]["price"]["max"], json!(25.5));
    assert_eq!(cards_res["cards"][0]["price"]["formatted"], "€25.50");

    // update_card: clear price with explicit null, then set back
    let cleared_card = parse_tool_json(&call_tool(
        &server,
        5,
        "update_card",
        json!({
            "card_id": market_card_id,
            "price_min": null
        }),
    ));
    assert!(cleared_card["card"]["price"].is_null());

    let repriced_card = parse_tool_json(&call_tool(
        &server,
        6,
        "update_card",
        json!({
            "card_id": market_card_id,
            "priceMin": 20,
            "priceMax": 35
        }),
    ));
    assert_eq!(repriced_card["card"]["price"]["formatted"], "€20–€35");

    // Validation errors on card pricing
    assert_tool_error(&call_tool(
        &server,
        7,
        "create_cards",
        json!({
            "trip_id": trip_id,
            "cards": [{ "title": "Bad Max Only", "price_max": 50 }]
        }),
    ));
    assert_tool_error(&call_tool(
        &server,
        8,
        "create_cards",
        json!({
            "trip_id": trip_id,
            "cards": [{ "title": "Inverted", "price_min": 50, "price_max": 20 }]
        }),
    ));
    assert_tool_error(&call_tool(
        &server,
        9,
        "update_card",
        json!({ "card_id": market_card_id, "price_min": 10.123 }),
    ));

    // add_schedule_entries: linked inherit, linked override, standalone with price + categoryId
    let sched_res = parse_tool_json(&call_tool(
        &server,
        10,
        "add_schedule_entries",
        json!({
            "trip_id": trip_id,
            "entries": [
                {
                    "day_number": 1,
                    "card_id": hotel_card_id
                },
                {
                    "day_number": 2,
                    "card_id": hotel_card_id,
                    "price_min": 220
                },
                {
                    "day_number": 1,
                    "section_name": "Dinner",
                    "title": "Pastel de Nata & Wine",
                    "price_min": 15.5,
                    "price_max": 22,
                    "categoryId": eat_cat_id
                }
            ]
        }),
    ));
    let entries = sched_res["entries"].as_array().unwrap();
    let day1_hotel_entry_id = entries[0]["id"].as_str().unwrap().to_string();
    let day2_hotel_entry_id = entries[1]["id"].as_str().unwrap().to_string();
    let standalone_entry_id = entries[2]["id"].as_str().unwrap().to_string();

    assert_eq!(entries[0]["price"]["formatted"], "€140–€180");
    assert_eq!(entries[0]["isPriceOverride"], false);
    assert_eq!(entries[0]["categoryId"], stay_cat_id);

    assert_eq!(entries[1]["price"]["formatted"], "€220");
    assert_eq!(entries[1]["isPriceOverride"], true);

    assert_eq!(entries[2]["price"]["formatted"], "€15.50–€22");
    assert_eq!(entries[2]["isPriceOverride"], false);
    assert_eq!(entries[2]["categoryId"], eat_cat_id);

    // Reject category_id on linked entry (add and update)
    let linked_cat_err = assert_tool_error(&call_tool(
        &server,
        11,
        "add_schedule_entries",
        json!({
            "trip_id": trip_id,
            "entries": [{ "day_number": 1, "card_id": market_card_id, "category_id": eat_cat_id }]
        }),
    ));
    assert!(linked_cat_err.to_lowercase().contains("standalone") || linked_cat_err.to_lowercase().contains("linked"));

    let linked_update_cat_err = assert_tool_error(&call_tool(
        &server,
        12,
        "update_schedule_entry",
        json!({
            "entry_id": day1_hotel_entry_id,
            "category_id": eat_cat_id
        }),
    ));
    assert!(
        linked_update_cat_err.to_lowercase().contains("standalone")
            || linked_update_cat_err.to_lowercase().contains("linked")
    );

    // Reset linked entry override back to inherit via price_min: null
    let reset_entry = parse_tool_json(&call_tool(
        &server,
        13,
        "update_schedule_entry",
        json!({
            "entry_id": day2_hotel_entry_id,
            "price_min": null
        }),
    ));
    assert_eq!(reset_entry["entry"]["isPriceOverride"], false);
    assert_eq!(reset_entry["entry"]["price"]["formatted"], "€140–€180");

    // Delete category clears both cards and standalone entries
    let del_cat = parse_tool_json(&call_tool(
        &server,
        14,
        "delete_category",
        json!({ "category_id": eat_cat_id }),
    ));
    assert_eq!(del_cat["clearedCardCount"], 1);
    assert_eq!(del_cat["clearedEntryCount"], 1);

    // Standalone entry still exists with its price, now uncategorized
    let updated_standalone = parse_tool_json(&call_tool(
        &server,
        15,
        "update_schedule_entry",
        json!({
            "entry_id": standalone_entry_id,
            "notes": "Cash only"
        }),
    ));
    assert!(updated_standalone["entry"]["categoryId"].is_null());
    assert_eq!(updated_standalone["entry"]["price"]["formatted"], "€15.50–€22");
}

#[test]
fn get_trip_returns_full_budget_rollups_and_export_itinerary_honors_include_budget() {
    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let server = McpServer::new(vault);

    let created = parse_tool_json(&call_tool(
        &server,
        1,
        "create_trip",
        json!({
            "title": "Shanghai Weekend",
            "start_date": "2026-11-06",
            "day_count": 2,
            "currency": "CNY",
            "budget": 1000
        }),
    ));
    let trip_id = created["trip"]["id"].as_str().unwrap().to_string();

    let cats = parse_tool_json(&call_tool(
        &server,
        2,
        "list_categories",
        json!({ "trip_id": trip_id }),
    ));
    let go_cat = cats["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Places to Go")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let stay_cat = cats["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Places to Stay")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let cards_res = parse_tool_json(&call_tool(
        &server,
        3,
        "create_cards",
        json!({
            "trip_id": trip_id,
            "cards": [
                { "title": "Bund Hotel", "category_id": stay_cat, "price_min": 450, "price_max": 600 },
                { "title": "Bund Walk", "category_id": go_cat, "price_min": 0 },
                { "title": "Backup Jazz Club", "category_id": go_cat, "price_min": 200 }
            ]
        }),
    ));
    let hotel_id = cards_res["cards"][0]["id"].as_str().unwrap().to_string();
    let walk_id = cards_res["cards"][1]["id"].as_str().unwrap().to_string();

    parse_tool_json(&call_tool(
        &server,
        4,
        "add_schedule_entries",
        json!({
            "trip_id": trip_id,
            "entries": [
                { "day_number": 1, "card_id": hotel_id },
                { "day_number": 1, "section_name": "Evening", "card_id": walk_id },
                { "day_number": 1, "section_name": "Evening", "title": "DiDi Ride" },
                { "day_number": 2, "card_id": hotel_id, "price_min": 500 }
            ]
        }),
    ));

    // Overall total: ¥450–¥600 + ¥0 + unpriced + ¥500 = ¥950–¥1,100 (3 priced, 1 unpriced)
    // Budget = ¥1,000 => straddling (remainingMax: 50, overageMax: 100)
    let trip_view = parse_tool_json(&call_tool(
        &server,
        5,
        "get_trip",
        json!({ "trip_id": trip_id }),
    ));

    let summary = &trip_view["budgetSummary"];
    assert_eq!(summary["currency"], "CNY");
    assert_eq!(summary["budget"], json!(1000));
    assert_eq!(summary["budgetFormatted"], "¥1,000");
    assert_eq!(summary["total"]["min"], json!(950));
    assert_eq!(summary["total"]["max"], json!(1100));
    assert_eq!(summary["total"]["formatted"], "¥950–¥1,100");
    assert_eq!(summary["total"]["pricedCount"], 3);
    assert_eq!(summary["total"]["unpricedCount"], 1);
    assert_eq!(summary["status"]["kind"], "straddling");
    assert_eq!(summary["status"]["remainingMax"], json!(50));
    assert_eq!(summary["status"]["overageMax"], json!(100));

    let cat_rows = summary["categories"].as_array().unwrap();
    let stay_row = cat_rows
        .iter()
        .find(|r| r["categoryName"] == "Places to Stay")
        .unwrap();
    assert_eq!(stay_row["subtotal"]["formatted"], "¥950–¥1,100");
    let go_row = cat_rows
        .iter()
        .find(|r| r["categoryName"] == "Places to Go")
        .unwrap();
    assert_eq!(go_row["subtotal"]["formatted"], "Free");
    let uncat_row = cat_rows
        .iter()
        .find(|r| r["categoryName"] == "Uncategorized")
        .unwrap();
    assert!(uncat_row["subtotal"]["formatted"].is_null());
    assert_eq!(uncat_row["subtotal"]["unpricedCount"], 1);

    // Day & Section rollups
    let day1 = &trip_view["schedule"]["days"][0];
    assert_eq!(day1["total"]["formatted"], "¥450–¥600");
    assert_eq!(day1["total"]["unpricedCount"], 1);
    assert_eq!(day1["sections"][0]["subtotal"]["formatted"], "¥450–¥600");
    assert_eq!(day1["sections"][1]["subtotal"]["formatted"], "Free");
    assert_eq!(day1["sections"][1]["subtotal"]["unpricedCount"], 1);

    let day2 = &trip_view["schedule"]["days"][1];
    assert_eq!(day2["total"]["formatted"], "¥500");
    let day2_entry = &day2["sections"][0]["entries"][0];
    assert_eq!(day2_entry["price"]["formatted"], "¥500");
    assert_eq!(day2_entry["isPriceOverride"], true);
    assert_eq!(day2_entry["categoryName"], "Places to Stay");

    // Export without include_budget (default false) -> no budget markup
    let out_no_budget = tmp.path().join("shanghai-no-budget.html");
    let exp_no_budget = parse_tool_json(&call_tool(
        &server,
        6,
        "export_itinerary_html",
        json!({
            "trip_id": trip_id,
            "output_path": out_no_budget.to_string_lossy(),
            "include_backup_ideas": true
        }),
    ));
    assert_eq!(exp_no_budget["includeBudget"], false);
    let html_no_budget = fs::read_to_string(&out_no_budget).unwrap();
    assert!(!html_no_budget.contains("budget-summary"));
    assert!(!html_no_budget.contains("price-pill"));

    // Export with includeBudget: true (camelCase alias) -> includes budget summary, rollups, and backup price
    let out_with_budget = tmp.path().join("shanghai-with-budget.html");
    let exp_with_budget = parse_tool_json(&call_tool(
        &server,
        7,
        "export_itinerary_html",
        json!({
            "trip_id": trip_id,
            "output_path": out_with_budget.to_string_lossy(),
            "include_backup_ideas": true,
            "includeBudget": true
        }),
    ));
    assert_eq!(exp_with_budget["includeBudget"], true);
    let html_with_budget = fs::read_to_string(&out_with_budget).unwrap();
    assert!(html_with_budget.contains("budget-summary"));
    assert!(html_with_budget.contains("¥950–¥1,100"));
    assert!(html_with_budget.contains("Straddling budget · up to ¥100 over"));
    assert!(html_with_budget.contains("Backup Jazz Club"));
    assert!(html_with_budget.contains("¥200"));
}
