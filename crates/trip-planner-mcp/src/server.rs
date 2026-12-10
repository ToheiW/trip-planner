use std::io::{BufRead, Write};

use serde::Deserialize;
use serde_json::{json, Value};
use trip_planner_core::vault::VaultService;

use crate::protocol::{
    JsonRpcRequest, JsonRpcResponse, ToolCallResult, INVALID_PARAMS, INVALID_REQUEST,
    JSONRPC_VERSION, METHOD_NOT_FOUND, PARSE_ERROR,
};
use crate::tools::ToolRegistry;

pub const SERVER_NAME: &str = "trip-planner-mcp";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18"];

pub const SERVER_INSTRUCTIONS: &str = "\
Trip Planner manages local-first Trips stored in a single Vault. Each Trip owns a free-form Canvas \
(color-coded Groups containing Cards and nested sub-Groups, plus ungrouped Cards) and a chronological \
day-by-day Schedule (1-based days, Sections starting with All-Day, and Schedule Entries linked to Cards \
or standalone). Prefer organizing Cards inside pastel Groups, leave Canvas coordinates and pixel sizes \
to the server (root items are auto-placed without overlapping or moving existing user items), inspect \
pasted screenshots on demand with get_card_image when a Card has hasImage=true, link winning Cards into \
the Schedule, and export shareable Itinerary HTML files to disk. delete_trip is intentionally omitted \
for safety.";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InitializeParams {
    protocol_version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CallToolParams {
    name: String,
    #[serde(default)]
    arguments: Value,
}

pub struct McpServer {
    vault: VaultService,
    registry: ToolRegistry,
}

impl McpServer {
    pub fn new(vault: VaultService) -> Self {
        Self {
            vault,
            registry: ToolRegistry::with_default_tools(),
        }
    }

    pub fn vault(&self) -> &VaultService {
        &self.vault
    }

    pub fn run_stdio<R: BufRead, W: Write>(
        &self,
        mut reader: R,
        mut writer: W,
    ) -> std::io::Result<()> {
        let mut line = String::new();
        loop {
            line.clear();
            let bytes_read = reader.read_line(&mut line)?;
            if bytes_read == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(response) = self.handle_request_line(trimmed) {
                writer.write_all(response.as_bytes())?;
                writer.write_all(b"\n")?;
                writer.flush()?;
            }
        }
        Ok(())
    }

    pub fn handle_request_line(&self, line: &str) -> Option<String> {
        let response = match serde_json::from_str::<JsonRpcRequest>(line) {
            Ok(req) => self.handle_request(req)?,
            Err(err) => JsonRpcResponse::error(
                Value::Null,
                PARSE_ERROR,
                format!("Failed to parse JSON-RPC message: {err}"),
            ),
        };
        Some(serde_json::to_string(&response).expect("JsonRpcResponse serialization cannot fail"))
    }

    fn handle_request(&self, req: JsonRpcRequest) -> Option<JsonRpcResponse> {
        if let Some(version) = req.jsonrpc.as_deref() {
            if version != JSONRPC_VERSION {
                return req.id.map(|id| {
                    JsonRpcResponse::error(
                        id,
                        INVALID_REQUEST,
                        format!("Unsupported jsonrpc version: {version}"),
                    )
                });
            }
        }

        // JSON-RPC notifications have no id and MUST NOT produce a response.
        let Some(id) = req.id else {
            return None;
        };

        let response = match req.method.as_str() {
            "initialize" => self.handle_initialize(id, req.params),
            "ping" => JsonRpcResponse::success(id, json!({})),
            "tools/list" => {
                let tools = self.registry.definitions();
                JsonRpcResponse::success(id, json!({ "tools": tools }))
            }
            "tools/call" => self.handle_tools_call(id, req.params),
            other => {
                JsonRpcResponse::error(id, METHOD_NOT_FOUND, format!("Method not found: {other}"))
            }
        };
        Some(response)
    }

    fn handle_initialize(&self, id: Value, params: Option<Value>) -> JsonRpcResponse {
        let requested = params
            .and_then(|value| serde_json::from_value::<InitializeParams>(value).ok())
            .and_then(|parsed| parsed.protocol_version);

        let negotiated_version = requested
            .as_deref()
            .filter(|version| SUPPORTED_PROTOCOL_VERSIONS.contains(version))
            .unwrap_or(DEFAULT_PROTOCOL_VERSION);

        JsonRpcResponse::success(
            id,
            json!({
                "protocolVersion": negotiated_version,
                "capabilities": {
                    "tools": {}
                },
                "serverInfo": {
                    "name": SERVER_NAME,
                    "version": SERVER_VERSION
                },
                "instructions": SERVER_INSTRUCTIONS
            }),
        )
    }

    fn handle_tools_call(&self, id: Value, params: Option<Value>) -> JsonRpcResponse {
        let Some(raw_params) = params else {
            return JsonRpcResponse::error(id, INVALID_PARAMS, "Missing params for tools/call");
        };

        let call_params: CallToolParams = match serde_json::from_value(raw_params) {
            Ok(parsed) => parsed,
            Err(err) => {
                return JsonRpcResponse::error(
                    id,
                    INVALID_PARAMS,
                    format!("Invalid tools/call params: {err}"),
                );
            }
        };

        let Some(result) = self
            .registry
            .call(&self.vault, &call_params.name, call_params.arguments)
        else {
            return JsonRpcResponse::error(
                id,
                INVALID_PARAMS,
                format!("Unknown tool: {}", call_params.name),
            );
        };

        let tool_result = match result {
            Ok(res) => res,
            Err(err) => ToolCallResult::error(err.message()),
        };

        let serialized = serde_json::to_value(tool_result)
            .expect("ToolCallResult serialization cannot fail");
        JsonRpcResponse::success(id, serialized)
    }
}
