use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::{ImageFormat, Rgb, RgbImage};
use serde_json::{json, Value};
use tempfile::TempDir;
use trip_planner_core::vault::layout::{estimate_root_footprints, RootFootprint};
use trip_planner_core::vault::{
    AttachImageBytesInput, CreateCardInput, CreateGroupInput, CreateTripInput, MoveCardInput,
    UpdateTripCameraInput, VaultService,
};

struct StdioMcpClient {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    next_id: i64,
}

impl StdioMcpClient {
    fn spawn(args: &[&str], envs: &[(&str, &str)]) -> Self {
        let bin = env!("CARGO_BIN_EXE_trip-planner-mcp");
        let mut cmd = Command::new(bin);
        cmd.args(args)
            .env_remove("TRIP_PLANNER_VAULT_ROOT")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in envs {
            cmd.env(k, v);
        }

        let mut child = cmd
            .spawn()
            .expect("compiled trip-planner-mcp binary should spawn");
        let stdin = child.stdin.take().expect("child stdin should be piped");
        let stdout = child.stdout.take().expect("child stdout should be piped");

        Self {
            child,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
            next_id: 1,
        }
    }

    fn send_request(&mut self, method: &str, params: Option<Value>) -> Value {
        let id = self.next_id;
        self.next_id += 1;

        let mut payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
        });
        if let Some(params) = params {
            payload["params"] = params;
        }

        let stdin = self.stdin.as_mut().expect("stdin still open");
        writeln!(
            stdin,
            "{}",
            serde_json::to_string(&payload).expect("request must serialize")
        )
        .expect("writing request line to child stdin should succeed");
        stdin.flush().expect("flushing child stdin should succeed");

        let mut line = String::new();
        let bytes = self
            .stdout
            .read_line(&mut line)
            .expect("reading response line from child stdout should succeed");
        assert!(
            bytes > 0,
            "trip-planner-mcp closed stdout unexpectedly before responding to {method} (id={id})"
        );

        let response: Value =
            serde_json::from_str(line.trim()).expect("each MCP stdout line must be valid JSON");
        assert_eq!(
            response["id"], id,
            "response id mismatch for {method}: {response}"
        );
        response
    }

    fn send_notification(&mut self, method: &str, params: Option<Value>) {
        let mut payload = json!({
            "jsonrpc": "2.0",
            "method": method,
        });
        if let Some(params) = params {
            payload["params"] = params;
        }

        let stdin = self.stdin.as_mut().expect("stdin still open");
        writeln!(
            stdin,
            "{}",
            serde_json::to_string(&payload).expect("notification must serialize")
        )
        .expect("writing notification line to child stdin should succeed");
        stdin.flush().expect("flushing child stdin should succeed");
    }

    fn call_tool(&mut self, name: &str, arguments: Value) -> Value {
        self.send_request(
            "tools/call",
            Some(json!({
                "name": name,
                "arguments": arguments
            })),
        )
    }

    fn call_tool_json(&mut self, name: &str, arguments: Value) -> Value {
        let response = self.call_tool(name, arguments);
        assert!(
            response.get("error").is_none(),
            "expected tool '{name}' success, got JSON-RPC error: {response}"
        );
        let result = &response["result"];
        assert_ne!(
            result.get("isError"),
            Some(&Value::Bool(true)),
            "expected tool '{name}' success, got tool error: {result}"
        );
        let text = result["content"][0]["text"]
            .as_str()
            .expect("JSON tool result must contain text content");
        serde_json::from_str(text).expect("tool text content must be valid JSON")
    }

    fn finish(mut self) -> Output {
        drop(self.stdin.take());
        // Drain any remaining stdout bytes so wait_with_output sees clean EOF.
        let mut trailing = String::new();
        let _ = self.stdout.read_line(&mut trailing);
        assert!(
            trailing.trim().is_empty(),
            "unexpected trailing stdout line before shutdown: {trailing}"
        );
        drop(self.stdout);
        self.child
            .wait_with_output()
            .expect("trip-planner-mcp should exit cleanly")
    }
}

struct LocalImageHttpServer {
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl LocalImageHttpServer {
    fn start(routes: Vec<(String, String, Vec<u8>)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback listener should bind");
        listener
            .set_nonblocking(true)
            .expect("listener nonblocking should succeed");
        let addr = listener.local_addr().expect("local addr should resolve");
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_flag = Arc::clone(&shutdown);

        let handle = thread::spawn(move || {
            while !shutdown_flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        serve_one_http_request(&mut stream, &routes);
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        Self {
            addr,
            shutdown,
            handle: Some(handle),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }
}

impl Drop for LocalImageHttpServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve_one_http_request(stream: &mut TcpStream, routes: &[(String, String, Vec<u8>)]) {
    let Ok(cloned) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(cloned);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.is_empty() {
        return;
    }

    let mut header_line = String::new();
    loop {
        header_line.clear();
        match reader.read_line(&mut header_line) {
            Ok(0) | Err(_) => break,
            Ok(_) if header_line == "\r\n" || header_line == "\n" => break,
            Ok(_) => {}
        }
    }

    let path = request_line.split_whitespace().nth(1).unwrap_or("/");
    if let Some((_, content_type, body)) = routes.iter().find(|(route, _, _)| route == path) {
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body);
    } else {
        let body = b"Not Found";
        let header = format!(
            "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

fn encode_test_image(format: ImageFormat, width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    let img = RgbImage::from_pixel(width, height, Rgb(rgb));
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, format)
        .expect("test image encoding should succeed");
    buf.into_inner()
}

fn assert_no_forbidden_geometry_or_camera_keys(value: &Value, context: &str) {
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
        "camera_x",
        "camera_y",
        "camera_zoom",
        "camera_initialized",
        "cameraX",
        "cameraY",
        "cameraZoom",
        "cameraInitialized",
    ];

    match value {
        Value::Object(map) => {
            for (k, v) in map {
                assert!(
                    !FORBIDDEN.contains(&k.as_str()),
                    "{context}: forbidden coordinate/dimension/camera key '{k}' found in {value}"
                );
                assert_no_forbidden_geometry_or_camera_keys(v, context);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_no_forbidden_geometry_or_camera_keys(item, context);
            }
        }
        _ => {}
    }
}

fn assert_zero_pairwise_overlaps(footprints: &[RootFootprint]) {
    for i in 0..footprints.len() {
        for j in (i + 1)..footprints.len() {
            assert!(
                !footprints[i].rect.intersects(&footprints[j].rect),
                "Canvas root item {:?} ({:?}) overlaps root item {:?} ({:?})",
                footprints[i].id,
                footprints[i].rect,
                footprints[j].id,
                footprints[j].rect
            );
        }
    }
}

#[test]
fn full_trip_lifecycle_over_real_stdio_preserves_layout_advances_data_version_and_exports_html() {
    let tmp = TempDir::new().expect("temp dir should be created");
    let vault_root = tmp.path().join("TripVault");

    // Open a concurrent VaultService simulating the running Trip Planner desktop app.
    let desktop_vault =
        VaultService::open(vault_root.clone()).expect("desktop VaultService should open");

    // Pre-seed user-arranged Trip, custom camera, root Groups, ungrouped Card, and pasted screenshot Card.
    let trip = desktop_vault
        .create_trip(CreateTripInput {
            title: "Kyoto Autumn".into(),
            start_date: Some("2026-11-10".into()),
            day_count: Some(4),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect("pre-seeded trip should be created");

    let expected_camera = (-180.5_f64, 92.25_f64, 1.15_f64);
    desktop_vault
        .update_trip_camera(UpdateTripCameraInput {
            trip_id: trip.id.clone(),
            camera_x: expected_camera.0,
            camera_y: expected_camera.1,
            camera_zoom: expected_camera.2,
        })
        .expect("camera update should persist");

    let user_group_a = desktop_vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Saved Neighborhoods".into(),
            color: Some("peach".into()),
            pos_x: 110.0,
            pos_y: 85.0,
            wrap_width: None,
        })
        .expect("user root Group A should be created");

    let user_grouped_card = desktop_vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Higashiyama Evening Walk".into()),
            notes: Some("Start near Yasaka Pagoda around sunset".into()),
            source_url: Some("https://example.com/higashiyama".into()),
            pos_x: 0.0,
            pos_y: 0.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .expect("user grouped Card should be created");
    desktop_vault
        .move_card(MoveCardInput {
            card_id: user_grouped_card.id.clone(),
            target_group_id: Some(user_group_a.id.clone()),
            target_index: Some(0),
            pos_x: None,
            pos_y: None,
        })
        .expect("user Card should move into user Group A");

    let user_group_b = desktop_vault
        .create_group(CreateGroupInput {
            trip_id: trip.id.clone(),
            parent_group_id: None,
            title: "Transport Notes".into(),
            color: Some("sand".into()),
            pos_x: 110.0,
            pos_y: 520.0,
            wrap_width: None,
        })
        .expect("user root Group B should be created");

    let user_flight_card = desktop_vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Flight JL005".into()),
            notes: Some("Lands KIX 15:10 — take Haruka Express".into()),
            source_url: None,
            pos_x: 840.0,
            pos_y: 120.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .expect("user root flight Card should be created");

    let pasted_png_bytes = encode_test_image(ImageFormat::Png, 24, 16, [24, 118, 210]);
    let pasted_screenshot_card = desktop_vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: None,
            notes: None,
            source_url: None,
            pos_x: 1160.0,
            pos_y: 120.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .expect("pasted screenshot Card should be created");
    desktop_vault
        .attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: pasted_screenshot_card.id.clone(),
            bytes: pasted_png_bytes.clone(),
            extension: "png".into(),
        })
        .expect("pasted screenshot PNG should attach");

    // Prepare local image file + local loopback HTTP server for mock remote images.
    let local_jpg_path = tmp.path().join("local_matcha.jpg");
    fs::write(
        &local_jpg_path,
        encode_test_image(ImageFormat::Jpeg, 20, 14, [72, 160, 72]),
    )
    .expect("local fixture JPEG should write");

    let remote_webp_bytes = encode_test_image(ImageFormat::WebP, 20, 14, [215, 96, 52]);
    let remote_png_bytes = encode_test_image(ImageFormat::Png, 16, 16, [130, 70, 195]);
    let http_server = LocalImageHttpServer::start(vec![
        (
            "/remote-ryokan.webp".into(),
            "image/webp".into(),
            remote_webp_bytes,
        ),
        (
            "/remote-temple.png".into(),
            "image/png".into(),
            remote_png_bytes,
        ),
    ]);

    // Record baseline SQLite PRAGMA data_version on the desktop connection before MCP writes.
    let v0 = desktop_vault
        .data_version()
        .expect("initial data_version should query");

    // Spawn the real compiled trip-planner-mcp binary over stdio targeting the temporary Vault.
    let vault_arg = vault_root.to_string_lossy().into_owned();
    let mut client = StdioMcpClient::spawn(
        &["--vault", &vault_arg],
        &[("TRIP_PLANNER_TEST_ALLOW_LOOPBACK", "1")],
    );

    // 1. Handshake: initialize, notifications/initialized, ping, and full tools/list schema audit.
    let init = client.send_request(
        "initialize",
        Some(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "e2e-lifecycle-test", "version": "0.1.0" }
        })),
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "trip-planner-mcp");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    let instructions = init["result"]["instructions"]
        .as_str()
        .expect("initialize must include server instructions");
    assert!(instructions.contains("Group"));
    assert!(instructions.contains("get_card_image"));
    assert!(instructions.contains("Schedule"));

    client.send_notification("notifications/initialized", None);
    let ping = client.send_request("ping", None);
    assert_eq!(ping["result"], json!({}));

    let tools_resp = client.send_request("tools/list", None);
    let tools = tools_resp["result"]["tools"]
        .as_array()
        .expect("tools/list must return an array");
    let advertised_names: HashSet<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().expect("tool must have name"))
        .collect();

    let expected_tools: HashSet<&str> = [
        "list_trips",
        "get_trip",
        "create_trip",
        "update_trip",
        "list_categories",
        "create_category",
        "update_category",
        "delete_category",
        "create_group",
        "update_group",
        "move_group",
        "delete_group",
        "create_cards",
        "update_card",
        "move_card",
        "delete_card",
        "get_card_image",
        "attach_card_image",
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
        "search_locations",
    ]
    .into_iter()
    .collect();
    assert_eq!(
        advertised_names, expected_tools,
        "advertised MCP tool inventory must match implemented tools exactly"
    );
    assert!(
        !advertised_names.contains("delete_trip"),
        "delete_trip must never be advertised via MCP"
    );
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        assert_no_forbidden_geometry_or_camera_keys(&tool["inputSchema"], name);
    }

    // 2. list_trips & get_trip
    let listed = client.call_tool_json("list_trips", json!({}));
    assert_no_forbidden_geometry_or_camera_keys(&listed, "list_trips");
    let listed_trips = listed["trips"].as_array().unwrap();
    assert_eq!(listed_trips.len(), 1);
    assert_eq!(listed_trips[0]["id"], trip.id);
    assert_eq!(listed_trips[0]["title"], "Kyoto Autumn");
    assert_eq!(listed_trips[0]["startDate"], "2026-11-10");
    assert_eq!(listed_trips[0]["dayCount"], 4);

    let initial_trip = client.call_tool_json("get_trip", json!({ "trip_id": trip.id }));
    assert_no_forbidden_geometry_or_camera_keys(&initial_trip, "get_trip");
    assert_eq!(initial_trip["canvas"]["groups"].as_array().unwrap().len(), 2);
    let ungrouped = initial_trip["canvas"]["ungroupedCards"].as_array().unwrap();
    assert_eq!(ungrouped.len(), 2);
    let screenshot_view = ungrouped
        .iter()
        .find(|c| c["id"] == pasted_screenshot_card.id)
        .expect("pasted screenshot card must appear in ungroupedCards");
    assert_eq!(screenshot_view["hasImage"], true);
    assert!(screenshot_view["imagePath"]
        .as_str()
        .is_some_and(|p| Path::new(p).exists()));
    assert_eq!(
        initial_trip["schedule"]["days"].as_array().unwrap().len(),
        4
    );
    assert_eq!(initial_trip["schedule"]["days"][0]["dayNumber"], 1);
    assert_eq!(initial_trip["schedule"]["days"][0]["date"], "2026-11-10");
    assert_eq!(initial_trip["schedule"]["days"][3]["dayNumber"], 4);
    assert_eq!(initial_trip["schedule"]["days"][3]["date"], "2026-11-13");

    // 3. get_card_image inspection of the user-pasted screenshot Card + update_card metadata enrichment
    let img_resp = client.call_tool(
        "get_card_image",
        json!({ "card_id": pasted_screenshot_card.id }),
    );
    assert!(img_resp.get("error").is_none());
    assert_ne!(img_resp["result"].get("isError"), Some(&Value::Bool(true)));
    let img_item = &img_resp["result"]["content"][0];
    assert_eq!(img_item["type"], "image");
    assert_eq!(img_item["mimeType"], "image/png");
    let decoded = BASE64
        .decode(img_item["data"].as_str().expect("image base64 data"))
        .expect("image content must be valid base64");
    assert_eq!(
        decoded, pasted_png_bytes,
        "get_card_image must return the exact persisted PNG bytes"
    );

    let enriched = client.call_tool_json(
        "update_card",
        json!({
            "card_id": pasted_screenshot_card.id,
            "title": "Hoshinoya Kyoto Screenshot",
            "notes": "Riverside boat check-in from Togetsukyo Bridge"
        }),
    );
    assert_eq!(enriched["card"]["title"], "Hoshinoya Kyoto Screenshot");

    // 4. Batch create_group with nested sub-Group and Cards (local image + mock remote image)
    let created_tree = client.call_tool_json(
        "create_group",
        json!({
            "trip_id": trip.id,
            "title": "Stays & Dining",
            "color": "mint",
            "cards": [
                {
                    "title": "Uji Matcha Parlor",
                    "notes": "Stone-ground ceremonial matcha flights",
                    "source_url": "https://example.com/matcha",
                    "image_path": local_jpg_path.to_string_lossy()
                },
                {
                    "title": "Nishiki Market Stalls",
                    "notes": "Tamagoyaki, yuba skewers, pickled vegetables"
                }
            ],
            "subgroups": [
                {
                    "title": "Arashiyama Ryokans",
                    "color": "lavender",
                    "cards": [
                        {
                            "title": "Arashiyama Kaiseki Ryokan",
                            "notes": "Private cedar onsen overlooking Katsura River",
                            "source_url": "https://example.com/ryokan",
                            "image_fit": "fit",
                            "image_url": http_server.url("/remote-ryokan.webp")
                        }
                    ]
                }
            ]
        }),
    );
    assert_no_forbidden_geometry_or_camera_keys(&created_tree, "create_group");
    assert_eq!(created_tree["createdGroupIds"].as_array().unwrap().len(), 2);
    assert_eq!(created_tree["createdCardIds"].as_array().unwrap().len(), 3);

    let matcha_card_id = created_tree["group"]["cards"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let ryokan_card_id = created_tree["group"]["subgroups"][0]["cards"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(created_tree["group"]["cards"][0]["hasImage"], true);
    assert!(Path::new(
        created_tree["group"]["cards"][0]["imagePath"]
            .as_str()
            .unwrap()
    )
    .exists());
    assert_eq!(
        created_tree["group"]["subgroups"][0]["cards"][0]["hasImage"],
        true
    );
    assert_eq!(
        created_tree["group"]["subgroups"][0]["cards"][0]["imageFit"],
        "fit"
    );
    assert!(Path::new(
        created_tree["group"]["subgroups"][0]["cards"][0]["imagePath"]
            .as_str()
            .unwrap()
    )
    .exists());

    // Verify concurrent desktop connection sees PRAGMA data_version advance after MCP commit.
    let v1 = desktop_vault
        .data_version()
        .expect("data_version after create_group should query");
    assert!(
        v1 > v0,
        "PRAGMA data_version on second VaultService connection must advance after external MCP commit (v0={v0}, v1={v1})"
    );

    // 5. create_cards: populate an initially empty Group + create an ungrouped root Card cluster
    let empty_temples_group = client.call_tool_json(
        "create_group",
        json!({
            "trip_id": trip.id,
            "title": "Temples & Gardens",
            "color": "sky"
        }),
    );
    let temples_group_id = empty_temples_group["group"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let grouped_cards = client.call_tool_json(
        "create_cards",
        json!({
            "trip_id": trip.id,
            "group_id": temples_group_id,
            "cards": [
                {
                    "title": "Saiho-ji Moss Temple",
                    "notes": "Requires advance reservation\nIncludes sutra copying before garden walk",
                    "source_url": "https://example.com/saihoji",
                    "image_url": http_server.url("/remote-temple.png")
                },
                {
                    "title": "Tenryu-ji Garden",
                    "notes": "Enter via North Gate straight into the bamboo grove"
                },
                {
                    "title": "Philosopher's Path",
                    "notes": "Ginkaku-ji south toward Nanzen-ji canal walk"
                }
            ]
        }),
    );
    assert_no_forbidden_geometry_or_camera_keys(&grouped_cards, "create_cards (grouped)");
    assert_eq!(grouped_cards["cards"].as_array().unwrap().len(), 3);
    assert_eq!(grouped_cards["cards"][0]["hasImage"], true);
    let moss_temple_card_id = grouped_cards["cards"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let root_cards = client.call_tool_json(
        "create_cards",
        json!({
            "trip_id": trip.id,
            "cards": [
                {
                    "title": "ICOCA Transit Card Backup",
                    "notes": "Add to Apple Wallet before landing at KIX"
                },
                {
                    "title": "Rainy Day Backup: Kyoto Railway Museum",
                    "notes": "Keep unscheduled in case Day 3 rains"
                }
            ]
        }),
    );
    assert_no_forbidden_geometry_or_camera_keys(&root_cards, "create_cards (root)");
    assert_eq!(root_cards["cards"].as_array().unwrap().len(), 2);

    let v2 = desktop_vault
        .data_version()
        .expect("data_version after create_cards should query");
    assert!(
        v2 > v1,
        "PRAGMA data_version must advance again after create_cards commits (v1={v1}, v2={v2})"
    );

    // 6. add_schedule_entries across auto-created Sections (with case-insensitive reuse + standalone + linked)
    let scheduled = client.call_tool_json(
        "add_schedule_entries",
        json!({
            "trip_id": trip.id,
            "entries": [
                {
                    "day_number": 1,
                    "section_name": "Morning",
                    "card_id": pasted_screenshot_card.id,
                    "notes": "Drop bags before boat boarding"
                },
                {
                    "day_number": 1,
                    "section_name": "morning",
                    "card_id": matcha_card_id
                },
                {
                    "day_number": 1,
                    "section_name": "Dinner",
                    "card_id": ryokan_card_id,
                    "notes": "Kaiseki seating at 18:30"
                },
                {
                    "day_number": 2,
                    "title": "Shinkansen to Kanazawa Day Trip",
                    "notes": "Reserve oversized luggage seats"
                },
                {
                    "day_number": 3,
                    "section_name": "Afternoon",
                    "card_id": moss_temple_card_id
                }
            ]
        }),
    );
    assert_eq!(scheduled["entries"].as_array().unwrap().len(), 5);
    let created_sections = scheduled["createdSections"].as_array().unwrap();
    assert_eq!(
        created_sections.len(),
        3,
        "should auto-create Morning (Day 1), Dinner (Day 1), Afternoon (Day 3) without duplicating 'morning'"
    );
    let created_section_names: Vec<&str> = created_sections
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(created_section_names, vec!["Morning", "Dinner", "Afternoon"]);

    let v3 = desktop_vault
        .data_version()
        .expect("data_version after add_schedule_entries should query");
    assert!(
        v3 > v2,
        "PRAGMA data_version must advance after schedule commit (v2={v2}, v3={v3})"
    );

    // Verify semantic get_trip reflects scheduledDays and auto-created Sections accurately.
    let updated_trip = client.call_tool_json("get_trip", json!({ "trip_id": trip.id }));
    assert_no_forbidden_geometry_or_camera_keys(&updated_trip, "get_trip (after lifecycle)");
    let day1_sections = updated_trip["schedule"]["days"][0]["sections"]
        .as_array()
        .unwrap();
    let day1_section_names: Vec<&str> = day1_sections
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(day1_section_names, vec!["All-Day", "Morning", "Dinner"]);
    assert_eq!(
        day1_sections[1]["entries"].as_array().unwrap().len(),
        2,
        "Morning section should contain both case-insensitively targeted entries"
    );
    let refreshed_screenshot = updated_trip["canvas"]["ungroupedCards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == pasted_screenshot_card.id)
        .unwrap();
    assert_eq!(refreshed_screenshot["scheduledDays"], json!([1]));

    // 7. export_itinerary_html to disk
    let export_path = tmp.path().join("exports").join("kyoto-autumn.html");
    let exported = client.call_tool_json(
        "export_itinerary_html",
        json!({
            "trip_id": trip.id,
            "output_path": export_path.to_string_lossy(),
            "include_backup_ideas": true
        }),
    );
    let exported_str = serde_json::to_string(&exported).unwrap();
    assert!(
        !exported_str.contains("<!DOCTYPE") && !exported_str.contains("<html"),
        "export_itinerary_html must return file metadata only, never raw HTML"
    );
    assert_eq!(exported["tripId"], trip.id);
    assert_eq!(exported["includeBackupIdeas"], true);
    let reported_path = Path::new(exported["path"].as_str().unwrap());
    assert_eq!(reported_path, export_path);
    let bytes_written = exported["bytesWritten"].as_u64().unwrap() as usize;
    assert!(bytes_written > 0);

    let html = fs::read_to_string(&export_path).expect("exported HTML file must exist on disk");
    assert_eq!(html.len(), bytes_written);
    assert!(
        html.trim_start().to_ascii_lowercase().starts_with("<!doctype html>"),
        "exported file must start with <!DOCTYPE html>"
    );
    assert!(html.contains("<html"));
    assert!(html.contains("<style>"));
    assert!(html.contains("</html>"));
    assert!(html.contains("Kyoto Autumn"));
    assert!(html.contains("Morning"));
    assert!(html.contains("Dinner"));
    assert!(html.contains("Afternoon"));
    assert!(html.contains("Hoshinoya Kyoto Screenshot"));
    assert!(html.contains("Uji Matcha Parlor"));
    assert!(html.contains("Arashiyama Kaiseki Ryokan"));
    assert!(html.contains("Shinkansen to Kanazawa Day Trip"));
    assert!(html.contains("Saiho-ji Moss Temple"));
    assert!(html.contains("Rainy Day Backup: Kyoto Railway Museum"));
    assert!(
        html.contains("data:image/jpeg;base64,"),
        "self-contained HTML should embed Card photos as inline base64 data URIs"
    );
    assert!(
        !html.contains("http://127.0.0.1"),
        "self-contained HTML must not depend on external mock server URLs"
    );

    // 8. Clean shutdown of real trip-planner-mcp binary
    let output = client.finish();
    assert!(
        output.status.success(),
        "trip-planner-mcp exited with non-zero status ({:?}), stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "expected empty stderr on normal stdio session, got: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // 9. Final verification through the concurrent desktop VaultService connection
    let v_after = desktop_vault
        .data_version()
        .expect("final data_version should query");
    assert_eq!(
        v_after, v3,
        "PRAGMA data_version should remain stable when no further external commits occurred"
    );

    let snapshot = desktop_vault
        .load_full_trip_snapshot(&trip.id)
        .expect("desktop VaultService should load full Trip snapshot");

    // Exact immutability of camera state
    assert_eq!(snapshot.trip.camera_x, expected_camera.0);
    assert_eq!(snapshot.trip.camera_y, expected_camera.1);
    assert_eq!(snapshot.trip.camera_zoom, expected_camera.2);
    assert!(snapshot.trip.camera_initialized);

    // Exact immutability of all pre-existing user-placed root coordinates
    let find_group = |id: &str| snapshot.groups.iter().find(|g| g.id == id).unwrap();
    let find_card = |id: &str| snapshot.cards.iter().find(|c| c.id == id).unwrap();

    assert_eq!(find_group(&user_group_a.id).pos_x, 110.0);
    assert_eq!(find_group(&user_group_a.id).pos_y, 85.0);
    assert_eq!(find_group(&user_group_b.id).pos_x, 110.0);
    assert_eq!(find_group(&user_group_b.id).pos_y, 520.0);
    assert_eq!(find_card(&user_flight_card.id).pos_x, 840.0);
    assert_eq!(find_card(&user_flight_card.id).pos_y, 120.0);
    assert_eq!(find_card(&pasted_screenshot_card.id).pos_x, 1160.0);
    assert_eq!(find_card(&pasted_screenshot_card.id).pos_y, 120.0);

    // Zero pairwise bounding-box overlaps across the entire Canvas (user + AI root items)
    let footprints = estimate_root_footprints(&snapshot.cards, &snapshot.groups);
    assert_eq!(
        footprints.len(),
        8,
        "expected 4 top-level Groups (2 user + 2 AI) and 4 ungrouped root Cards (2 user + 2 AI)"
    );
    assert_zero_pairwise_overlaps(&footprints);
}

#[test]
fn compiled_binary_supports_cli_flags_and_env_vault_precedence() {
    let bin = env!("CARGO_BIN_EXE_trip-planner-mcp");

    let help = Command::new(bin)
        .arg("--help")
        .output()
        .expect("--help should run");
    assert!(help.status.success());
    let help_text = String::from_utf8_lossy(&help.stderr);
    assert!(help_text.contains("--vault"));
    assert!(help_text.contains("TRIP_PLANNER_VAULT_ROOT"));

    let version = Command::new(bin)
        .arg("--version")
        .output()
        .expect("--version should run");
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stderr).contains("trip-planner-mcp"));

    // Confirm --vault takes precedence over TRIP_PLANNER_VAULT_ROOT in the real binary.
    let tmp = TempDir::new().expect("temp dir should be created");
    let env_vault = tmp.path().join("EnvVault");
    let cli_vault = tmp.path().join("CliVault");

    VaultService::open(env_vault.clone())
        .unwrap()
        .create_trip(CreateTripInput {
            title: "From Env Vault".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    VaultService::open(cli_vault.clone())
        .unwrap()
        .create_trip(CreateTripInput {
            title: "From CLI Vault".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let env_str = env_vault.to_string_lossy().into_owned();
    let cli_str = cli_vault.to_string_lossy().into_owned();

    let mut cli_wins_client = StdioMcpClient::spawn(
        &["--vault", &cli_str],
        &[("TRIP_PLANNER_VAULT_ROOT", &env_str)],
    );
    let cli_trips = cli_wins_client.call_tool_json("list_trips", json!({}));
    assert_eq!(cli_trips["trips"][0]["title"], "From CLI Vault");
    assert!(cli_wins_client.finish().status.success());

    let mut env_only_client = StdioMcpClient::spawn(&[], &[("TRIP_PLANNER_VAULT_ROOT", &env_str)]);
    let env_trips = env_only_client.call_tool_json("list_trips", json!({}));
    assert_eq!(env_trips["trips"][0]["title"], "From Env Vault");
    assert!(env_only_client.finish().status.success());
}

#[test]
fn mcp_categories_live_sync_and_itinerary_pills_end_to_end() {
    let tmp = TempDir::new().expect("temp dir should be created");
    let vault_root = tmp.path().join("Vault");
    let export_dir = tmp.path().join("exports");
    fs::create_dir_all(&export_dir).unwrap();

    let desktop_vault = VaultService::open(vault_root.clone()).expect("desktop vault should open");
    let trip = desktop_vault
        .create_trip(CreateTripInput {
            title: "Osaka Food & Rail".into(),
            start_date: Some("2026-10-05".into()),
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .expect("trip should be created");

    let initial_snapshot = desktop_vault.load_full_trip_snapshot(&trip.id).unwrap();
    assert_eq!(initial_snapshot.categories.len(), 3);
    let eat_cat_id = initial_snapshot
        .categories
        .iter()
        .find(|c| c.name == "Places to Eat")
        .expect("default Places to Eat category should be seeded")
        .id
        .clone();

    let v0 = desktop_vault.data_version().unwrap();
    let vault_str = vault_root.to_string_lossy().into_owned();
    let mut client = StdioMcpClient::spawn(&["--vault", &vault_str], &[]);

    // 1. Create custom Category "Transit" (mint) over stdio MCP
    let created_cat = client.call_tool_json(
        "create_category",
        json!({ "trip_id": trip.id, "name": "Transit", "color": "mint" }),
    );
    let transit_cat_id = created_cat["category"]["id"].as_str().unwrap().to_string();

    // 2. Create categorized scheduled Card, categorized backup Card, and uncategorized backup Card
    let created_cards = client.call_tool_json(
        "create_cards",
        json!({
            "trip_id": trip.id,
            "cards": [
                { "title": "Haruka Airport Express", "category_id": transit_cat_id },
                { "title": "Dotonbori Takoyaki", "category_id": eat_cat_id },
                { "title": "Umbrella Reminder" }
            ]
        }),
    );
    let express_id = created_cards["cards"][0]["id"].as_str().unwrap().to_string();

    // 3. Schedule Haruka Airport Express onto Day 1 and export HTML Itinerary with backup ideas
    client.call_tool_json(
        "add_schedule_entries",
        json!({
            "trip_id": trip.id,
            "entries": [{ "day_number": 1, "card_id": express_id }]
        }),
    );

    let v1 = desktop_vault.data_version().unwrap();
    assert_ne!(
        v1, v0,
        "external MCP category & schedule writes must advance PRAGMA data_version for desktop live refresh"
    );

    let export_path = export_dir.join("osaka-categories.html");
    client.call_tool_json(
        "export_itinerary_html",
        json!({
            "trip_id": trip.id,
            "output_path": export_path.to_string_lossy(),
            "include_backup_ideas": true
        }),
    );

    let html = fs::read_to_string(&export_path).expect("exported HTML file should exist");
    assert!(html.contains("Haruka Airport Express"));
    assert!(html.contains("category-pill cat-mint"));
    assert!(html.contains(">Transit<"));
    assert!(html.contains("Dotonbori Takoyaki"));
    assert!(html.contains("category-pill cat-peach"));
    assert!(html.contains(">Places to Eat<"));
    assert!(html.contains("Umbrella Reminder"));

    // 4. Delete custom Category non-destructively -> desktop sees data_version advance and cleared category_id
    client.call_tool_json("delete_category", json!({ "category_id": transit_cat_id }));

    let v2 = desktop_vault.data_version().unwrap();
    assert_ne!(
        v2, v1,
        "external MCP category deletion must advance PRAGMA data_version"
    );

    let final_snapshot = desktop_vault.load_full_trip_snapshot(&trip.id).unwrap();
    assert!(
        !final_snapshot.categories.iter().any(|c| c.id == transit_cat_id),
        "deleted category should be removed from snapshot"
    );
    let express_card = final_snapshot
        .cards
        .iter()
        .find(|c| c.id == express_id)
        .expect("deleting category must keep card intact");
    assert_eq!(express_card.category_id, None);
    assert_eq!(
        final_snapshot.schedule_days[0].sections[0].entries.len(),
        1,
        "deleting category must keep linked schedule entry intact"
    );

    let output = client.finish();
    assert!(output.status.success());
}


#[test]
fn mcp_locations_travel_legs_detach_and_itinerary_export_end_to_end() {
    use std::io::Cursor;
    use std::sync::{Arc, Mutex};
    use trip_planner_core::vault::{
        LocationSearchRegion, LocationSearchResult, MapError, MapProvider, MapRouteResult,
        RoutePairQuery, TravelMode,
    };
    use trip_planner_mcp::server::McpServer;

    struct E2eStubMapProvider {
        seen_regions: Mutex<Vec<Option<LocationSearchRegion>>>,
    }

    impl MapProvider for E2eStubMapProvider {
        fn search_locations(
            &self,
            query: &str,
            region: Option<&LocationSearchRegion>,
        ) -> Result<Vec<LocationSearchResult>, MapError> {
            self.seen_regions.lock().unwrap().push(region.cloned());
            Ok(vec![LocationSearchResult {
                name: format!("{query} Station"),
                address: Some("Kyoto, Japan".into()),
                latitude: 34.985849,
                longitude: 135.758767,
            }])
        }

        fn calculate_route(
            &self,
            origin_lat: f64,
            _origin_lng: f64,
            dest_lat: f64,
            _dest_lng: f64,
            travel_mode: TravelMode,
            _include_polyline: bool,
        ) -> Result<MapRouteResult, MapError> {
            // Succeed for Station -> Fushimi Inari (Transit), fail for others to exercise fallback
            if travel_mode == TravelMode::Transit
                && (origin_lat - 34.985849).abs() < 1e-4
                && (dest_lat - 34.967140).abs() < 1e-4
            {
                Ok(MapRouteResult {
                    distance_meters: 3_100,
                    duration_seconds: 600,
                    polyline: None,
                })
            } else {
                Err(MapError::Unavailable("route unavailable in stub".into()))
            }
        }
    }

    fn call_in_proc(server: &McpServer, id: i64, name: &str, arguments: Value) -> Value {
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        });
        let mut input = serde_json::to_string(&req).unwrap();
        input.push('\n');
        let mut output = Vec::new();
        server
            .run_stdio(Cursor::new(input.into_bytes()), &mut output)
            .expect("in-proc stdio call should succeed");
        let resp: Value = serde_json::from_slice(&output).unwrap();
        assert!(resp.get("error").is_none(), "unexpected RPC error: {resp}");
        assert_ne!(
            resp["result"].get("isError"),
            Some(&Value::Bool(true)),
            "unexpected tool error: {resp}"
        );
        serde_json::from_str(resp["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let export_dir = tmp.path().join("exports");
    fs::create_dir_all(&export_dir).unwrap();

    let provider = Arc::new(E2eStubMapProvider {
        seen_regions: Mutex::new(Vec::new()),
    });
    let vault = VaultService::open_with_map_provider(vault_root, provider.clone()).unwrap();
    let server = McpServer::new(vault);

    // 1. Create Trip with explicit default_travel_mode and distance_unit
    let created = call_in_proc(
        &server,
        1,
        "create_trip",
        json!({
            "title": "Kyoto Rail & Walk",
            "start_date": "2026-04-10",
            "day_count": 2,
            "default_travel_mode": "driving",
            "distance_unit": "km"
        }),
    );
    let trip_id = created["trip"]["id"].as_str().unwrap().to_string();
    assert_eq!(created["trip"]["defaultTravelMode"], "driving");
    assert_eq!(created["trip"]["distanceUnit"], "km");

    // 2. search_locations with explicit region bias
    let search_explicit = call_in_proc(
        &server,
        2,
        "search_locations",
        json!({
            "query": "Kyoto",
            "region": {
                "center_lat": 34.99,
                "center_lng": 135.76,
                "span_lat_delta": 0.3,
                "span_lng_delta": 0.3
            }
        }),
    );
    assert_eq!(search_explicit["results"][0]["name"], "Kyoto Station");
    assert!(search_explicit["regionBias"].is_object());

    // 3. Create located Cards (one scheduled + later detached, one scheduled, one backup)
    let cards = call_in_proc(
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
                },
                {
                    "title": "Kiyomizu-dera",
                    "location": {
                        "name": "Kiyomizu-dera Temple",
                        "address": "1-294 Kiyomizu, Kyoto",
                        "latitude": 34.994856,
                        "longitude": 135.785046
                    }
                },
                {
                    "title": "Nishiki Backup",
                    "location": {
                        "name": "Nishiki Market",
                        "address": "Nakagyo Ward, Kyoto",
                        "latitude": 35.005011,
                        "longitude": 135.764928
                    }
                }
            ]
        }),
    );
    let inari_card_id = cards["cards"][0]["id"].as_str().unwrap().to_string();
    let kiyomizu_card_id = cards["cards"][1]["id"].as_str().unwrap().to_string();

    // 4. search_locations with trip_id auto-biases toward the Trip's Card locations
    let search_trip = call_in_proc(
        &server,
        4,
        "search_locations",
        json!({
            "query": "Gion",
            "trip_id": trip_id
        }),
    );
    assert!(search_trip["regionBias"].is_object());
    assert_eq!(provider.seen_regions.lock().unwrap().len(), 2);

    // 5. Add standalone located entry + two linked Card entries across All-Day and Morning
    let added = call_in_proc(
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
                        "address": "Shimogyo Ward, Kyoto",
                        "latitude": 34.985849,
                        "longitude": 135.758767
                    }
                },
                {
                    "day_number": 1,
                    "section_name": "Morning",
                    "card_id": inari_card_id
                },
                {
                    "day_number": 1,
                    "section_name": "Morning",
                    "card_id": kiyomizu_card_id
                }
            ]
        }),
    );
    let inari_entry_id = added["entries"][1]["id"].as_str().unwrap().to_string();

    // 6. Override incoming travel mode on Fushimi Inari entry to transit & resolve/cache route
    let patched = call_in_proc(
        &server,
        6,
        "update_schedule_entry",
        json!({
            "entry_id": inari_entry_id,
            "travel_mode_override": "transit"
        }),
    );
    assert_eq!(patched["entry"]["travelModeOverride"], "transit");

    let resolved = server
        .vault()
        .resolve_route(&RoutePairQuery {
            origin_lat: 34.985849,
            origin_lng: 135.758767,
            dest_lat: 34.967140,
            dest_lng: 135.772672,
            travel_mode: TravelMode::Transit,
            include_polyline: false,
        })
        .unwrap();
    assert_eq!(resolved.distance_meters, 3_100);
    assert_eq!(resolved.duration_seconds, Some(600));

    // 7. Inspect get_trip: Day 1 has 1 cached transit leg + 1 straight-line driving leg
    let trip_view = call_in_proc(&server, 7, "get_trip", json!({ "trip_id": trip_id }));
    let day1 = &trip_view["schedule"]["days"][0];
    assert_eq!(day1["travelSummary"]["legCount"], 2);
    assert_eq!(day1["travelSummary"]["routedLegCount"], 1);
    assert_eq!(day1["travelSummary"]["estimatedLegCount"], 1);
    assert_eq!(day1["travelSummary"]["hasEstimates"], true);
    assert_eq!(day1["travelLegs"][0]["travelMode"], "transit");
    assert_eq!(day1["travelLegs"][0]["isModeOverride"], true);
    assert_eq!(day1["travelLegs"][0]["distanceFormatted"], "3.1 km");
    assert_eq!(day1["travelLegs"][0]["durationFormatted"], "10 min");
    assert_eq!(day1["travelLegs"][1]["travelMode"], "driving");
    assert_eq!(day1["travelLegs"][1]["isEstimate"], true);

    // 8. Detach the Fushimi Inari Card -> detached standalone entry preserves Location and Travel Legs
    call_in_proc(
        &server,
        8,
        "delete_card",
        json!({
            "card_id": inari_card_id,
            "mode": "detach_entries"
        }),
    );

    let after_detach = call_in_proc(&server, 9, "get_trip", json!({ "trip_id": trip_id }));
    let detached_entry = &after_detach["schedule"]["days"][0]["sections"][1]["entries"][0];
    assert!(detached_entry["cardId"].is_null());
    assert_eq!(detached_entry["location"]["name"], "Fushimi Inari Taisha");
    assert_eq!(
        after_detach["schedule"]["days"][0]["travelSummary"]["legCount"],
        2
    );

    // 9. Export HTML Itinerary and verify Apple Maps links, Travel Legs, and daily travel summary
    let export_path = export_dir.join("kyoto-rail-walk.html");
    call_in_proc(
        &server,
        10,
        "export_itinerary_html",
        json!({
            "trip_id": trip_id,
            "output_path": export_path.to_string_lossy(),
            "include_backup_ideas": true
        }),
    );
    let html = fs::read_to_string(&export_path).expect("exported HTML file should exist");
    assert!(html.contains("https://maps.apple.com/?ll=34.985849,135.758767&amp;q=Kyoto%20Station"));
    assert!(html.contains("https://maps.apple.com/?ll=34.967140,135.772672&amp;q=Fushimi%20Inari%20Taisha"));
    assert!(html.contains("https://maps.apple.com/?ll=35.005011,135.764928&amp;q=Nishiki%20Market"));
    assert!(html.contains("10 min · 3.1 km"));
    assert!(html.contains("class=\"day-travel-pill\""));
    assert!(html.contains("(+1 est.)"));
}
