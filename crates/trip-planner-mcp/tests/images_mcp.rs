use std::fs;
use std::io::Cursor;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::{ImageFormat, Rgb, RgbImage};
use serde_json::{json, Value};
use tempfile::TempDir;
use trip_planner_core::vault::{
    AttachImageBytesInput, CreateCardInput, CreateTripInput, VaultService,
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

fn list_trip_asset_files(vault_root: &std::path::Path, trip_id: &str) -> Vec<std::path::PathBuf> {
    let dir = vault_root.join("assets").join(trip_id);
    if !dir.exists() {
        return Vec::new();
    }
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    files
}

fn encode_test_image(format: ImageFormat, r: u8, g: u8, b: u8) -> Vec<u8> {
    let img = RgbImage::from_pixel(4, 3, Rgb([r, g, b]));
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, format)
        .expect("test image encoding must succeed");
    buf.into_inner()
}

#[test]
fn get_card_image_returns_base64_image_content_with_accurate_mime_and_errors_on_missing() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let vault = VaultService::open(vault_root.clone()).unwrap();

    let trip = vault
        .create_trip(CreateTripInput {
            title: "Kyoto Screenshots".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let png_bytes = encode_test_image(ImageFormat::Png, 20, 120, 220);
    let jpg_bytes = encode_test_image(ImageFormat::Jpeg, 220, 80, 40);
    let webp_bytes = encode_test_image(ImageFormat::WebP, 40, 190, 90);

    let png_card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("PNG Card".into()),
            notes: None,
            source_url: None,
            pos_x: 80.0,
            pos_y: 80.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let png_card = vault
        .attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: png_card.id.clone(),
            bytes: png_bytes.clone(),
            extension: "png".into(),
        })
        .unwrap();

    let jpg_card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("JPEG Card".into()),
            notes: None,
            source_url: None,
            pos_x: 360.0,
            pos_y: 80.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let jpg_card = vault
        .attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: jpg_card.id.clone(),
            bytes: jpg_bytes.clone(),
            extension: "jpg".into(),
        })
        .unwrap();

    let webp_card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("WebP Card".into()),
            notes: None,
            source_url: None,
            pos_x: 640.0,
            pos_y: 80.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();
    let webp_card = vault
        .attach_image_bytes_to_card(AttachImageBytesInput {
            card_id: webp_card.id.clone(),
            bytes: webp_bytes.clone(),
            extension: "webp".into(),
        })
        .unwrap();

    let empty_card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Text Only Card".into()),
            notes: Some("No image attached".into()),
            source_url: None,
            pos_x: 920.0,
            pos_y: 80.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let server = McpServer::new(vault);

    // 1. tools/list includes get_card_image
    let list_resp = send_stdio_messages(
        &server,
        &[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })],
    );
    let tools = list_resp[0]["result"]["tools"].as_array().unwrap();
    let tool_names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(tool_names.contains(&"get_card_image"));

    // 2. Round-trip PNG, JPEG, WebP as MCP ImageContent
    for (req_id, card_id, expected_mime, expected_bytes) in [
        (2, png_card.id.as_str(), "image/png", png_bytes.as_slice()),
        (3, jpg_card.id.as_str(), "image/jpeg", jpg_bytes.as_slice()),
        (4, webp_card.id.as_str(), "image/webp", webp_bytes.as_slice()),
    ] {
        let resp = call_tool(&server, req_id, "get_card_image", json!({ "card_id": card_id }));
        assert!(resp.get("error").is_none(), "unexpected JSON-RPC error: {resp}");
        assert_ne!(resp["result"].get("isError"), Some(&Value::Bool(true)), "unexpected tool error: {resp}");

        let content = resp["result"]["content"].as_array().unwrap();
        assert_eq!(content.len(), 1);
        assert_eq!(content[0]["type"], "image");
        assert_eq!(content[0]["mimeType"], expected_mime);
        let decoded = BASE64
            .decode(content[0]["data"].as_str().unwrap())
            .expect("ImageContent data must be valid base64");
        assert_eq!(decoded, expected_bytes);
    }

    // 3. Card without image returns clear tool error
    let no_img_err = assert_tool_error(&call_tool(
        &server,
        5,
        "get_card_image",
        json!({ "card_id": empty_card.id }),
    ));
    assert!(
        no_img_err.to_lowercase().contains("no image"),
        "expected clear no-image error, got: {no_img_err}"
    );

    // 4. Nonexistent Card returns clear tool error
    let missing_card_err = assert_tool_error(&call_tool(
        &server,
        6,
        "get_card_image",
        json!({ "card_id": "does-not-exist" }),
    ));
    assert!(
        missing_card_err.to_lowercase().contains("not found"),
        "expected not-found error, got: {missing_card_err}"
    );

    // 5. Missing asset file on disk returns clear tool error
    let rel_path = png_card.image_path.as_deref().unwrap();
    fs::remove_file(vault_root.join(rel_path)).unwrap();
    let missing_file_err = assert_tool_error(&call_tool(
        &server,
        7,
        "get_card_image",
        json!({ "card_id": png_card.id }),
    ));
    assert!(
        missing_file_err.to_lowercase().contains("not found")
            || missing_file_err.to_lowercase().contains("missing"),
        "expected clear missing-file error, got: {missing_file_err}"
    );
}

#[test]
fn attach_card_image_supports_local_files_image_fit_replacement_and_orphan_cleanup() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let vault = VaultService::open(vault_root.clone()).unwrap();

    let trip = vault
        .create_trip(CreateTripInput {
            title: "Local Media Trip".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Fushimi Inari".into()),
            notes: None,
            source_url: None,
            pos_x: 80.0,
            pos_y: 80.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let local_png = tmp.path().join("shrine.png");
    let png_bytes = encode_test_image(ImageFormat::Png, 230, 60, 40);
    fs::write(&local_png, &png_bytes).unwrap();

    let local_jpg = tmp.path().join("gates.jpg");
    let jpg_bytes = encode_test_image(ImageFormat::Jpeg, 40, 90, 210);
    fs::write(&local_jpg, &jpg_bytes).unwrap();

    let local_webp = tmp.path().join("path.webp");
    let webp_bytes = encode_test_image(ImageFormat::WebP, 50, 180, 90);
    fs::write(&local_webp, &webp_bytes).unwrap();

    let local_txt = tmp.path().join("notes.txt");
    fs::write(&local_txt, b"not an image").unwrap();

    let empty_png = tmp.path().join("empty.png");
    fs::write(&empty_png, b"").unwrap();

    let server = McpServer::new(vault);

    // 1. Verify attach_card_image is registered in tools/list
    let list_resp = send_stdio_messages(
        &server,
        &[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })],
    );
    let tools = list_resp[0]["result"]["tools"].as_array().unwrap();
    assert!(tools
        .iter()
        .any(|t| t["name"].as_str() == Some("attach_card_image")));

    // 2. Reject invalid source combinations and bad inputs before mutating Vault
    assert_tool_error(&call_tool(
        &server,
        2,
        "attach_card_image",
        json!({ "card_id": card.id }),
    ));
    assert_tool_error(&call_tool(
        &server,
        3,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_path": local_png.to_string_lossy(),
            "image_url": "http://127.0.0.1:9/img.png"
        }),
    ));
    assert_tool_error(&call_tool(
        &server,
        4,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_path": local_png.to_string_lossy(),
            "image_fit": "stretch"
        }),
    ));
    assert_tool_error(&call_tool(
        &server,
        5,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_path": tmp.path().join("missing.png").to_string_lossy()
        }),
    ));
    assert_tool_error(&call_tool(
        &server,
        6,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_path": local_txt.to_string_lossy()
        }),
    ));
    assert_tool_error(&call_tool(
        &server,
        7,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_path": empty_png.to_string_lossy()
        }),
    ));
    assert_tool_error(&call_tool(
        &server,
        8,
        "attach_card_image",
        json!({
            "card_id": "nonexistent-card",
            "image_path": local_png.to_string_lossy()
        }),
    ));
    assert!(list_trip_asset_files(&vault_root, &trip.id).is_empty());

    // 3. Attach local PNG with image_fit: "fit"
    let attached = parse_tool_json(&call_tool(
        &server,
        9,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_path": local_png.to_string_lossy(),
            "image_fit": "fit"
        }),
    ));
    assert_eq!(attached["card"]["hasImage"], true);
    assert_eq!(attached["card"]["imageFit"], "fit");
    let first_asset_path = std::path::PathBuf::from(attached["card"]["imagePath"].as_str().unwrap());
    assert!(first_asset_path.is_absolute());
    assert!(first_asset_path.exists());
    assert_eq!(list_trip_asset_files(&vault_root, &trip.id).len(), 1);

    // Round-trip via get_card_image
    let inspected_png = call_tool(&server, 10, "get_card_image", json!({ "card_id": card.id }));
    assert_eq!(inspected_png["result"]["content"][0]["type"], "image");
    assert_eq!(inspected_png["result"]["content"][0]["mimeType"], "image/png");
    let decoded_png = BASE64
        .decode(inspected_png["result"]["content"][0]["data"].as_str().unwrap())
        .unwrap();
    assert_eq!(decoded_png, png_bytes);

    // 4. Replace image with local JPEG omitting image_fit -> preserves "fit" and deletes old PNG
    let replaced = parse_tool_json(&call_tool(
        &server,
        11,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_path": local_jpg.to_string_lossy()
        }),
    ));
    assert_eq!(replaced["card"]["hasImage"], true);
    assert_eq!(replaced["card"]["imageFit"], "fit");
    let second_asset_path =
        std::path::PathBuf::from(replaced["card"]["imagePath"].as_str().unwrap());
    assert_ne!(second_asset_path, first_asset_path);
    assert!(second_asset_path.exists());
    assert!(
        !first_asset_path.exists(),
        "previous orphaned asset must be deleted post-commit"
    );
    assert_eq!(list_trip_asset_files(&vault_root, &trip.id).len(), 1);

    let inspected_jpg = call_tool(&server, 12, "get_card_image", json!({ "card_id": card.id }));
    assert_eq!(
        inspected_jpg["result"]["content"][0]["mimeType"],
        "image/jpeg"
    );
    let decoded_jpg = BASE64
        .decode(inspected_jpg["result"]["content"][0]["data"].as_str().unwrap())
        .unwrap();
    assert_eq!(decoded_jpg, jpg_bytes);

    // 5. Replace image with local WebP and explicit image_fit: "fill"
    let replaced_fill = parse_tool_json(&call_tool(
        &server,
        13,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_path": local_webp.to_string_lossy(),
            "image_fit": "fill"
        }),
    ));
    assert_eq!(replaced_fill["card"]["imageFit"], "fill");
    assert!(!second_asset_path.exists());
    assert_eq!(list_trip_asset_files(&vault_root, &trip.id).len(), 1);
}

mod http_fixture {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    pub struct TestImageServer {
        addr: SocketAddr,
        shutdown: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    pub struct FixtureImages {
        pub png: Vec<u8>,
        pub jpg: Vec<u8>,
        pub webp: Vec<u8>,
    }

    impl TestImageServer {
        pub fn start(images: FixtureImages) -> Self {
            let listener =
                TcpListener::bind("127.0.0.1:0").expect("bind local test HTTP server");
            listener
                .set_nonblocking(true)
                .expect("set nonblocking on test listener");
            let addr = listener.local_addr().unwrap();
            let shutdown = Arc::new(AtomicBool::new(false));
            let shutdown_flag = Arc::clone(&shutdown);
            let images = Arc::new(images);

            let handle = thread::spawn(move || {
                while !shutdown_flag.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let imgs = Arc::clone(&images);
                            thread::spawn(move || handle_connection(stream, &imgs));
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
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

        pub fn url(&self, path: &str) -> String {
            format!("http://{}{}", self.addr, path)
        }
    }

    impl Drop for TestImageServer {
        fn drop(&mut self) {
            self.shutdown.store(true, Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn write_response(
        stream: &mut TcpStream,
        status: &str,
        content_type: &str,
        extra_headers: &str,
        body: &[u8],
    ) {
        let header = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n{extra_headers}\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body);
        let _ = stream.flush();
    }

    fn handle_connection(mut stream: TcpStream, images: &FixtureImages) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut reader = BufReader::new(match stream.try_clone() {
            Ok(s) => s,
            Err(_) => return,
        });
        let mut request_line = String::new();
        if reader.read_line(&mut request_line).is_err() || request_line.is_empty() {
            return;
        }
        // Drain request headers
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) if line == "\r\n" || line == "\n" => break,
                Ok(_) => {}
            }
        }

        let target = request_line
            .split_whitespace()
            .nth(1)
            .unwrap_or("/");

        match target {
            "/valid.png" => write_response(&mut stream, "200 OK", "image/png", "", &images.png),
            "/valid.jpg" => write_response(&mut stream, "200 OK", "image/jpeg", "", &images.jpg),
            "/valid.webp" => write_response(&mut stream, "200 OK", "image/webp", "", &images.webp),
            "/photo?id=99" => write_response(
                &mut stream,
                "200 OK",
                "application/octet-stream",
                "",
                &images.webp,
            ),
            "/redirect-to-png" => write_response(
                &mut stream,
                "302 Found",
                "text/plain",
                "Location: /valid.png\r\n",
                b"Redirecting",
            ),
            "/redirect-to-login" => write_response(
                &mut stream,
                "302 Found",
                "text/plain",
                "Location: /login\r\n",
                b"Redirecting",
            ),
            "/redirect-to-file" => write_response(
                &mut stream,
                "302 Found",
                "text/plain",
                "Location: file:///etc/passwd\r\n",
                b"Redirecting",
            ),
            "/login" => write_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                "",
                b"<!doctype html><html><body><h1>Please log in</h1></body></html>",
            ),
            "/fake.png" => write_response(
                &mut stream,
                "200 OK",
                "image/png",
                "",
                b"<html><body>403 Forbidden</body></html>",
            ),
            "/corrupt-header.png" => write_response(
                &mut stream,
                "200 OK",
                "image/png",
                "",
                b"\x89PNG\r\n\x1a\nnot-a-real-png-body",
            ),
            "/not-found.png" => write_response(
                &mut stream,
                "404 Not Found",
                "text/html",
                "",
                b"<html><body>Not Found</body></html>",
            ),
            "/oversized-header.png" => {
                let claimed = 16 * 1024 * 1024_usize;
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {claimed}\r\nConnection: close\r\n\r\n"
                );
                if stream.write_all(header.as_bytes()).is_ok() {
                    let chunk = vec![0xAAu8; 64 * 1024];
                    for _ in 0..(claimed / chunk.len()) {
                        if stream.write_all(&chunk).is_err() {
                            break;
                        }
                    }
                }
            }
            "/oversized-stream.png" => {
                let header = "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
                if stream.write_all(header.as_bytes()).is_ok() {
                    let chunk = vec![0xBBu8; 64 * 1024];
                    let chunk_header = format!("{:x}\r\n", chunk.len());
                    for _ in 0..300 {
                        if stream.write_all(chunk_header.as_bytes()).is_err()
                            || stream.write_all(&chunk).is_err()
                            || stream.write_all(b"\r\n").is_err()
                        {
                            break;
                        }
                    }
                    let _ = stream.write_all(b"0\r\n\r\n");
                }
            }
            "/slow.png" => {
                thread::sleep(Duration::from_millis(1200));
                write_response(&mut stream, "200 OK", "image/png", "", &images.png);
            }
            _ => write_response(
                &mut stream,
                "404 Not Found",
                "text/plain",
                "",
                b"unknown route",
            ),
        }
    }
}

#[test]
fn attach_card_image_downloads_valid_remote_images_and_rejects_invalid_payloads_without_mutating_vault() {
    let png_bytes = encode_test_image(ImageFormat::Png, 12, 130, 200);
    let jpg_bytes = encode_test_image(ImageFormat::Jpeg, 210, 90, 30);
    let webp_bytes = encode_test_image(ImageFormat::WebP, 60, 175, 110);

    let http = http_fixture::TestImageServer::start(http_fixture::FixtureImages {
        png: png_bytes.clone(),
        jpg: jpg_bytes.clone(),
        webp: webp_bytes.clone(),
    });

    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let vault = VaultService::open(vault_root.clone()).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Remote Media Trip".into(),
            start_date: None,
            day_count: Some(2),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();
    let card = vault
        .create_card(CreateCardInput {
            trip_id: trip.id.clone(),
            title: Some("Kinkaku-ji".into()),
            notes: None,
            source_url: None,
            pos_x: 80.0,
            pos_y: 80.0,
            category_id: None,
            price_min_minor: None,
            price_max_minor: None,
            location: None,
        })
        .unwrap();

    let server = McpServer::with_remote_image_policy(
        vault,
        trip_planner_mcp::tools::images::RemoteImagePolicy::with_loopback_for_tests(),
    );
    for (req_id, bad_url) in [
        (1, "file:///etc/passwd"),
        (2, "ftp://127.0.0.1/photo.png"),
        (3, "data:image/png;base64,iVBORw0KGgo="),
        (4, "not-a-valid-url"),
    ] {
        let err = assert_tool_error(&call_tool(
            &server,
            req_id,
            "attach_card_image",
            json!({ "card_id": card.id, "image_url": bad_url }),
        ));
        assert!(
            err.to_lowercase().contains("http") || err.to_lowercase().contains("url"),
            "expected clear URL/scheme validation error for '{bad_url}', got: {err}"
        );
    }

    // 2. Reject HTML pages, login redirects, non-HTTP redirects, 404s, fake/corrupt headers, and oversized responses
    for (req_id, bad_route, expected_substr) in [
        (10, "/not-found.png", "404"),
        (11, "/fake.png", "valid image"),
        (12, "/redirect-to-login", "valid image"),
        (13, "/corrupt-header.png", "not a valid png"),
        (14, "/oversized-header.png", "maximum allowed size"),
        (15, "/oversized-stream.png", "maximum allowed size"),
        (16, "/redirect-to-file", "http:// or https://"),
    ] {
        let err = assert_tool_error(&call_tool(
            &server,
            req_id,
            "attach_card_image",
            json!({ "card_id": card.id, "image_url": http.url(bad_route) }),
        ));
        assert!(
            err.to_lowercase().contains(expected_substr),
            "expected error containing '{expected_substr}' for route {bad_route}, got: {err}"
        );
    }

    // Card and Vault assets directory must remain completely untouched after all failed downloads
    let untouched = server.vault().get_card(&card.id).unwrap();
    assert!(untouched.image_path.is_none());
    assert!(list_trip_asset_files(&vault_root, &trip.id).is_empty());

    // 3. Valid remote PNG, JPEG, WebP, extensionless URL, and redirect-to-PNG all succeed
    let png_res = parse_tool_json(&call_tool(
        &server,
        20,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_url": http.url("/valid.png"),
            "image_fit": "fit"
        }),
    ));
    assert_eq!(png_res["card"]["hasImage"], true);
    assert_eq!(png_res["card"]["imageFit"], "fit");
    let png_path = png_res["card"]["imagePath"].as_str().unwrap().to_string();
    assert!(png_path.ends_with(".png"), "expected .png asset path: {png_path}");

    let inspected_png = call_tool(&server, 21, "get_card_image", json!({ "card_id": card.id }));
    assert_eq!(inspected_png["result"]["content"][0]["mimeType"], "image/png");
    assert_eq!(
        BASE64
            .decode(inspected_png["result"]["content"][0]["data"].as_str().unwrap())
            .unwrap(),
        png_bytes
    );

    let jpg_res = parse_tool_json(&call_tool(
        &server,
        22,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_url": http.url("/valid.jpg")
        }),
    ));
    let jpg_path = jpg_res["card"]["imagePath"].as_str().unwrap().to_string();
    assert!(jpg_path.ends_with(".jpg"), "expected .jpg asset path: {jpg_path}");
    assert!(!std::path::Path::new(&png_path).exists());
    assert_eq!(list_trip_asset_files(&vault_root, &trip.id).len(), 1);

    let inspected_jpg = call_tool(&server, 23, "get_card_image", json!({ "card_id": card.id }));
    assert_eq!(inspected_jpg["result"]["content"][0]["mimeType"], "image/jpeg");
    assert_eq!(
        BASE64
            .decode(inspected_jpg["result"]["content"][0]["data"].as_str().unwrap())
            .unwrap(),
        jpg_bytes
    );

    // Extensionless URL serving real WebP bytes with generic Content-Type
    let webp_res = parse_tool_json(&call_tool(
        &server,
        24,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_url": http.url("/photo?id=99")
        }),
    ));
    let webp_path = webp_res["card"]["imagePath"].as_str().unwrap().to_string();
    assert!(webp_path.ends_with(".webp"), "expected .webp asset path: {webp_path}");
    assert!(!std::path::Path::new(&jpg_path).exists());
    assert_eq!(list_trip_asset_files(&vault_root, &trip.id).len(), 1);

    let inspected_webp = call_tool(&server, 25, "get_card_image", json!({ "card_id": card.id }));
    assert_eq!(inspected_webp["result"]["content"][0]["mimeType"], "image/webp");
    assert_eq!(
        BASE64
            .decode(inspected_webp["result"]["content"][0]["data"].as_str().unwrap())
            .unwrap(),
        webp_bytes
    );

    // 302 redirect to valid PNG succeeds
    let redir_res = parse_tool_json(&call_tool(
        &server,
        26,
        "attach_card_image",
        json!({
            "card_id": card.id,
            "image_url": http.url("/redirect-to-png")
        }),
    ));
    assert!(redir_res["card"]["imagePath"]
        .as_str()
        .unwrap()
        .ends_with(".png"));
    assert_eq!(list_trip_asset_files(&vault_root, &trip.id).len(), 1);

    // 4. Verify request timeout enforcement against stalled server
    let policy = trip_planner_mcp::tools::images::RemoteImagePolicy {
        timeout: std::time::Duration::from_millis(200),
        max_bytes: trip_planner_mcp::tools::images::MAX_REMOTE_IMAGE_BYTES,
        allow_loopback_for_tests: true,
    };
    let timeout_err = trip_planner_mcp::tools::images::fetch_remote_image_with_policy(
        &http.url("/slow.png"),
        &policy,
    )
    .expect_err("slow server must trigger request timeout");
    assert!(
        timeout_err.message().to_lowercase().contains("timeout")
            || timeout_err.message().to_lowercase().contains("timed out")
            || timeout_err.message().to_lowercase().contains("download"),
        "expected timeout error message, got: {}",
        timeout_err.message()
    );
}

#[test]
fn create_cards_and_create_group_support_local_and_remote_images_with_atomic_rollback() {
    let png_bytes = encode_test_image(ImageFormat::Png, 18, 110, 210);
    let jpg_bytes = encode_test_image(ImageFormat::Jpeg, 225, 70, 35);
    let webp_bytes = encode_test_image(ImageFormat::WebP, 45, 195, 105);

    let http = http_fixture::TestImageServer::start(http_fixture::FixtureImages {
        png: png_bytes.clone(),
        jpg: jpg_bytes.clone(),
        webp: webp_bytes.clone(),
    });

    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let vault = VaultService::open(vault_root.clone()).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Batch Images Trip".into(),
            start_date: None,
            day_count: Some(3),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let local_png = tmp.path().join("local_card.png");
    fs::write(&local_png, &png_bytes).unwrap();
    let local_jpg = tmp.path().join("nested_card.jpg");
    fs::write(&local_jpg, &jpg_bytes).unwrap();

    let server = McpServer::with_remote_image_policy(
        vault,
        trip_planner_mcp::tools::images::RemoteImagePolicy::with_loopback_for_tests(),
    );

    // 1. Atomic rollback tests for create_cards: ZERO cards and ZERO asset files persisted
    let rollback_cases = [
        (
            1,
            json!({
                "trip_id": trip.id,
                "cards": [
                    { "title": "Good Local", "image_path": local_png.to_string_lossy() },
                    { "title": "Good Remote", "image_url": http.url("/valid.jpg") },
                    { "title": "Bad HTML", "image_url": http.url("/fake.png") }
                ]
            }),
        ),
        (
            2,
            json!({
                "trip_id": trip.id,
                "cards": [
                    { "title": "Good Local", "image_path": local_png.to_string_lossy() },
                    {
                        "title": "Both Sources",
                        "image_path": local_png.to_string_lossy(),
                        "image_url": http.url("/valid.png")
                    }
                ]
            }),
        ),
        (
            3,
            json!({
                "trip_id": trip.id,
                "cards": [
                    { "title": "Good Local", "image_path": local_png.to_string_lossy() },
                    { "title": "Bad Fit", "image_url": http.url("/valid.webp"), "image_fit": "stretch" }
                ]
            }),
        ),
        (
            4,
            json!({
                "trip_id": trip.id,
                "group_id": "nonexistent-group",
                "cards": [
                    { "title": "Good Local", "image_path": local_png.to_string_lossy() }
                ]
            }),
        ),
    ];

    for (req_id, args) in rollback_cases {
        assert_tool_error(&call_tool(&server, req_id, "create_cards", args));
        assert!(
            server.vault().list_cards(&trip.id).unwrap().is_empty(),
            "failed create_cards (req {req_id}) must not leave partial Cards"
        );
        assert!(
            list_trip_asset_files(&vault_root, &trip.id).is_empty(),
            "failed create_cards (req {req_id}) must not leave orphaned asset files"
        );
    }

    // 2. Atomic rollback tests for create_group (including nested subgroups)
    let group_rollback_cases = [
        (
            10,
            json!({
                "trip_id": trip.id,
                "title": "Stays",
                "color": "mint",
                "cards": [
                    { "title": "Root Photo", "image_path": local_png.to_string_lossy() }
                ],
                "subgroups": [
                    {
                        "title": "Gion",
                        "color": "lavender",
                        "cards": [
                            { "title": "Sub Photo", "image_url": http.url("/valid.webp") }
                        ]
                    },
                    {
                        "title": "Broken Color Sub",
                        "color": "neon"
                    }
                ]
            }),
        ),
        (
            11,
            json!({
                "trip_id": trip.id,
                "title": "Food",
                "color": "peach",
                "cards": [
                    { "title": "Ramen", "image_path": local_png.to_string_lossy() }
                ],
                "subgroups": [
                    {
                        "title": "Cafes",
                        "cards": [
                            { "title": "Login Page", "image_url": http.url("/redirect-to-login") }
                        ]
                    }
                ]
            }),
        ),
        (
            12,
            json!({
                "trip_id": trip.id,
                "title": "Sights",
                "cards": [
                    { "title": "Valid", "image_url": http.url("/valid.png") },
                    { "title": "Missing File", "image_path": tmp.path().join("nope.png").to_string_lossy() }
                ]
            }),
        ),
    ];

    for (req_id, args) in group_rollback_cases {
        assert_tool_error(&call_tool(&server, req_id, "create_group", args));
        assert!(
            server.vault().list_groups(&trip.id).unwrap().is_empty(),
            "failed create_group (req {req_id}) must not leave partial Groups"
        );
        assert!(
            server.vault().list_cards(&trip.id).unwrap().is_empty(),
            "failed create_group (req {req_id}) must not leave partial Cards"
        );
        assert!(
            list_trip_asset_files(&vault_root, &trip.id).is_empty(),
            "failed create_group (req {req_id}) must not leave orphaned asset files"
        );
    }

    // 3. Valid create_group with local & remote images in both top-level cards and nested subgroups
    let created_group = parse_tool_json(&call_tool(
        &server,
        20,
        "create_group",
        json!({
            "trip_id": trip.id,
            "title": "Kyoto Highlights",
            "color": "mint",
            "cards": [
                {
                    "title": "Local Shrine",
                    "image_path": local_png.to_string_lossy(),
                    "image_fit": "fit"
                },
                {
                    "title": "Remote Garden",
                    "image_url": http.url("/valid.webp")
                }
            ],
            "subgroups": [
                {
                    "title": "Gion Evening",
                    "color": "lavender",
                    "cards": [
                        {
                            "title": "Nested Local Alley",
                            "image_path": local_jpg.to_string_lossy()
                        },
                        {
                            "title": "Nested Remote Lanterns",
                            "image_url": http.url("/redirect-to-png"),
                            "image_fit": "fit"
                        }
                    ]
                }
            ]
        }),
    ));
    let group_id = created_group["group"]["id"].as_str().unwrap().to_string();
    let c1_id = created_group["group"]["cards"][0]["id"].as_str().unwrap();
    let c2_id = created_group["group"]["cards"][1]["id"].as_str().unwrap();
    let c3_id = created_group["group"]["subgroups"][0]["cards"][0]["id"]
        .as_str()
        .unwrap();
    let c4_id = created_group["group"]["subgroups"][0]["cards"][1]["id"]
        .as_str()
        .unwrap();

    assert_eq!(created_group["group"]["cards"][0]["hasImage"], true);
    assert_eq!(created_group["group"]["cards"][0]["imageFit"], "fit");
    assert_eq!(created_group["group"]["cards"][1]["hasImage"], true);
    assert_eq!(created_group["group"]["subgroups"][0]["cards"][0]["hasImage"], true);
    assert_eq!(created_group["group"]["subgroups"][0]["cards"][1]["hasImage"], true);
    assert_eq!(created_group["group"]["subgroups"][0]["cards"][1]["imageFit"], "fit");
    assert_eq!(list_trip_asset_files(&vault_root, &trip.id).len(), 4);

    // Inspect all 4 created cards via get_card_image
    for (req_id, card_id, expected_mime, expected_bytes) in [
        (21, c1_id, "image/png", png_bytes.as_slice()),
        (22, c2_id, "image/webp", webp_bytes.as_slice()),
        (23, c3_id, "image/jpeg", jpg_bytes.as_slice()),
        (24, c4_id, "image/png", png_bytes.as_slice()),
    ] {
        let resp = call_tool(&server, req_id, "get_card_image", json!({ "card_id": card_id }));
        assert_eq!(resp["result"]["content"][0]["type"], "image");
        assert_eq!(resp["result"]["content"][0]["mimeType"], expected_mime);
        let decoded = BASE64
            .decode(resp["result"]["content"][0]["data"].as_str().unwrap())
            .unwrap();
        assert_eq!(decoded, expected_bytes);
    }

    // 4. Valid create_cards into existing Group AND at Canvas root with mixed images + no overlap
    let group_batch = parse_tool_json(&call_tool(
        &server,
        30,
        "create_cards",
        json!({
            "trip_id": trip.id,
            "group_id": group_id,
            "cards": [
                { "title": "Added Local", "image_path": local_png.to_string_lossy() },
                { "title": "Added Remote", "image_url": http.url("/valid.jpg"), "image_fit": "fit" },
                { "title": "Added Text Only", "notes": "No photo" }
            ]
        }),
    ));
    assert_eq!(group_batch["cards"].as_array().unwrap().len(), 3);
    assert_eq!(group_batch["cards"][0]["hasImage"], true);
    assert_eq!(group_batch["cards"][1]["hasImage"], true);
    assert_eq!(group_batch["cards"][1]["imageFit"], "fit");
    assert_eq!(group_batch["cards"][2]["hasImage"], false);
    assert_eq!(list_trip_asset_files(&vault_root, &trip.id).len(), 6);

    let root_batch = parse_tool_json(&call_tool(
        &server,
        31,
        "create_cards",
        json!({
            "trip_id": trip.id,
            "cards": [
                { "title": "Root Remote", "image_url": http.url("/photo?id=99") },
                { "title": "Root Local", "image_path": local_jpg.to_string_lossy() }
            ]
        }),
    ));
    assert_eq!(root_batch["cards"].as_array().unwrap().len(), 2);
    assert_eq!(list_trip_asset_files(&vault_root, &trip.id).len(), 8);

    // Verify zero pairwise overlap across all root Canvas items (including image-bearing cards)
    let all_cards = server.vault().list_cards(&trip.id).unwrap();
    let all_groups = server.vault().list_groups(&trip.id).unwrap();
    let footprints = trip_planner_core::vault::layout::estimate_root_footprints(&all_cards, &all_groups);
    for i in 0..footprints.len() {
        for j in (i + 1)..footprints.len() {
            assert!(
                !footprints[i].rect.intersects(&footprints[j].rect),
                "root item {} ({:?}) overlaps root item {} ({:?})",
                footprints[i].id,
                footprints[i].rect,
                footprints[j].id,
                footprints[j].rect
            );
        }
    }
}

#[test]
fn ssrf_guard_blocks_private_loopback_link_local_cgnat_mapped_ipv6_and_private_redirects() {
    let tmp = TempDir::new().unwrap();
    let vault_root = tmp.path().join("TripVault");
    let vault = VaultService::open(vault_root).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "SSRF Test".into(),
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
            title: Some("Target Card".into()),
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

    // Default McpServer::new MUST reject all loopback/private/link-local/CGNAT/mapped-IPv6 targets
    let server = McpServer::new(vault);
    for (req_id, url) in [
        (1, "http://127.0.0.1:9/secret.png"),
        (2, "http://localhost:9/secret.png"),
        (3, "http://[::1]:9/secret.png"),
        (4, "http://169.254.169.254/latest/meta-data/"),
        (5, "http://10.0.0.1/internal.png"),
        (6, "http://172.16.0.1/internal.png"),
        (7, "http://192.168.1.1/router.png"),
        (8, "http://100.64.0.1/cgnat.png"),
        (9, "http://[::ffff:127.0.0.1]:9/mapped.png"),
        (10, "http://[::ffff:169.254.169.254]/mapped-meta.png"),
        (11, "http://[fc00::1]/ula.png"),
        (12, "http://[fe80::1]/link-local.png"),
    ] {
        let err = assert_tool_error(&call_tool(
            &server,
            req_id,
            "attach_card_image",
            json!({ "card_id": card.id, "image_url": url }),
        ));
        assert!(
            err.to_lowercase().contains("private")
                || err.to_lowercase().contains("loopback")
                || err.to_lowercase().contains("non-public"),
            "expected SSRF block error for {url}, got: {err}"
        );
    }

    // Even when allow_loopback_for_tests is true, redirecting from loopback to cloud metadata or RFC1918 MUST be blocked!
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        use std::io::{Read, Write};
        for _ in 0..2 {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let req = String::from_utf8_lossy(&buf);
                let target = if req.contains("/to-metadata") {
                    "http://169.254.169.254/latest/meta-data/"
                } else {
                    "http://10.0.0.5/internal.png"
                };
                let resp = format!(
                    "HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        }
    });

    let loopback_policy = trip_planner_mcp::tools::images::RemoteImagePolicy::with_loopback_for_tests();
    for route in ["/to-metadata", "/to-rfc1918"] {
        let err = trip_planner_mcp::tools::images::fetch_remote_image_with_policy(
            &format!("http://127.0.0.1:{port}{route}"),
            &loopback_policy,
        )
        .expect_err("redirect to private/metadata IP must be blocked");
        assert!(
            err.message().to_lowercase().contains("private")
                || err.message().to_lowercase().contains("non-public"),
            "expected private IP redirect error for {route}, got: {}",
            err.message()
        );
    }
    let _ = handle.join();
}

#[test]
fn create_cards_and_create_group_validate_scalars_ids_and_batch_caps_before_image_downloads() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let hits = Arc::new(AtomicUsize::new(0));
    let hits_clone = Arc::clone(&hits);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        while !stop_clone.load(Ordering::Relaxed) {
            if let Ok((_stream, _)) = listener.accept() {
                hits_clone.fetch_add(1, Ordering::SeqCst);
            } else {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    });

    let tmp = TempDir::new().unwrap();
    let vault = VaultService::open(tmp.path().join("TripVault")).unwrap();
    let trip = vault
        .create_trip(CreateTripInput {
            title: "Prevalidate".into(),
            start_date: None,
            day_count: Some(1),
            currency: None,
            budget_minor: None,
            default_travel_mode: None,
            distance_unit: None,
        })
        .unwrap();

    let server = McpServer::with_remote_image_policy(
        vault,
        trip_planner_mcp::tools::images::RemoteImagePolicy::with_loopback_for_tests(),
    );
    let probe_url = format!("http://127.0.0.1:{port}/should-not-be-fetched.png");

    // 1. Missing trip_id in create_cards -> must fail BEFORE any HTTP fetch
    let _ = assert_tool_error(&call_tool(
        &server,
        1,
        "create_cards",
        json!({
            "trip_id": "non-existent-trip",
            "cards": [{ "title": "A", "image_url": probe_url }]
        }),
    ));
    // 2. Missing group_id in create_cards -> must fail BEFORE any HTTP fetch
    let _ = assert_tool_error(&call_tool(
        &server,
        2,
        "create_cards",
        json!({
            "trip_id": trip.id,
            "group_id": "non-existent-group",
            "cards": [{ "title": "A", "image_url": probe_url }]
        }),
    ));
    // 3. Invalid color in create_group -> must fail BEFORE any HTTP fetch
    let _ = assert_tool_error(&call_tool(
        &server,
        3,
        "create_group",
        json!({
            "trip_id": trip.id,
            "title": "Bad Color",
            "color": "neon-magenta",
            "cards": [{ "title": "A", "image_url": probe_url }]
        }),
    ));
    // 4. Exceeding MAX_BATCH_CARDS -> must fail BEFORE any HTTP fetch
    let too_many: Vec<Value> = (0..51)
        .map(|i| json!({ "title": format!("C{i}"), "image_url": probe_url }))
        .collect();
    let cap_err = assert_tool_error(&call_tool(
        &server,
        4,
        "create_cards",
        json!({
            "trip_id": trip.id,
            "cards": too_many
        }),
    ));
    assert!(cap_err.to_lowercase().contains("maximum"));

    stop.store(true, Ordering::Relaxed);
    let _ = handle.join();
    assert_eq!(
        hits.load(Ordering::SeqCst),
        0,
        "No remote HTTP requests should execute before scalar/entity/batch validation passes"
    );
}
