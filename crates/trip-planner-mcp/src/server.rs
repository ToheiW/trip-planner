use std::io::{BufRead, Write};

use serde::Deserialize;
use serde_json::{json, Value};
use trip_planner_core::vault::VaultService;

use crate::protocol::{
    JsonRpcResponse, ToolCallResult, INVALID_PARAMS, INVALID_REQUEST, JSONRPC_VERSION,
    METHOD_NOT_FOUND, PARSE_ERROR,
};
use crate::tools::images::RemoteImagePolicy;
use crate::tools::{ToolContext, ToolRegistry};

pub const SERVER_NAME: &str = "trip-planner-mcp";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_PROTOCOL_VERSION: &str = "2025-06-18";
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18"];

pub const SERVER_INSTRUCTIONS: &str = "\
Trip Planner manages local-first Trips stored in a single Vault. Each Trip owns a currency (3-letter \
ISO code defaulting to CNY; changing currency relabels display without converting amounts), an optional \
Budget spending cap, default_travel_mode (driving, transit, or walking; defaults to driving) and \
distance_unit (km or mi; defaults to km), Trip-scoped Categories (pre-seeded with Places to Go, Places to Eat, and Places to \
Stay; customizable with list_categories, create_category, update_category, and non-destructive \
delete_category which resets affected Cards and standalone Schedule Entries to uncategorized), a \
free-form Canvas (color-coded Groups containing Cards and nested sub-Groups, plus ungrouped Cards, each \
optionally assigned at most one Category via category_id independent of Groups, an optional min-max \
Price, and an optional mappable Location with name, optional address, and WGS-84 latitude/longitude), \
and a chronological day-by-day Schedule (1-based days, Sections starting with All-Day, and \
Schedule Entries linked to Cards or standalone). Use search_locations (backed by native macOS MapKit) \
to find verified coordinates before attaching a Location to a Card or standalone Schedule Entry; linked \
Schedule Entries automatically inherit their Card's Location (no per-entry Location override) and support \
optional travel_mode_override for the incoming Travel Leg. All monetary inputs (budget, price_min, price_max) use \
major-unit decimal numbers with up to 2 decimal places (never pre-multiplied by 100); providing \
price_min alone sets an exact Price (min == max), 0 sets Free, and explicit null clears. Linked \
Schedule Entries inherit their Card's Category and Price unless overridden per entry (pass \
price_min=null to reset to inherit); standalone Schedule Entries support optional category_id, Location, and \
Price. get_trip returns computed Section subtotals, day totals, overall Schedule total (with unpriced \
counts), Budget status (within/straddling/over), per-Category breakdown in budgetSummary, and per-day \
travelLegs and travelSummary (using cached SQLite routes with straight-line fallback). Prefer \
organizing Cards inside pastel Groups and classifying them with Trip Categories, leave Canvas \
coordinates and pixel sizes to the server (root items are auto-placed without overlapping or moving \
existing user items), inspect pasted screenshots on demand with get_card_image when a Card has \
hasImage=true, link winning Cards into the Schedule, and export shareable Itinerary HTML files to disk \
(pass include_budget=true to include prices and budget rollups). Act directly without asking for \
confirmation when reading or editing an existing Trip (creating, updating, or moving Cards, Groups, \
Categories, images, Schedule Entries, Sections, or exporting HTML); only ask for user confirmation \
before creating a new Trip (create_trip), deleting items (delete_card, delete_group, delete_category, \
delete_schedule_entry, delete_section), or shortening a Trip with trim_mode=delete_entries. delete_trip \
is intentionally omitted for safety.";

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
    remote_image_policy: RemoteImagePolicy,
}

impl McpServer {
    pub fn new(vault: VaultService) -> Self {
        Self {
            vault,
            registry: ToolRegistry::with_default_tools(),
            remote_image_policy: RemoteImagePolicy::default(),
        }
    }

    #[cfg(any(test, debug_assertions))]
    pub fn with_remote_image_policy(vault: VaultService, policy: RemoteImagePolicy) -> Self {
        Self {
            vault,
            registry: ToolRegistry::with_default_tools(),
            remote_image_policy: policy,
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
        let raw_value: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(err) => {
                let response = JsonRpcResponse::error(
                    Value::Null,
                    PARSE_ERROR,
                    format!("Failed to parse JSON-RPC message: {err}"),
                );
                return Some(
                    serde_json::to_string(&response)
                        .expect("JsonRpcResponse serialization cannot fail"),
                );
            }
        };

        let response = self.handle_raw_value(raw_value)?;
        Some(serde_json::to_string(&response).expect("JsonRpcResponse serialization cannot fail"))
    }

    fn handle_raw_value(&self, raw: Value) -> Option<JsonRpcResponse> {
        let Value::Object(mut obj) = raw else {
            return Some(JsonRpcResponse::error(
                Value::Null,
                INVALID_REQUEST,
                "JSON-RPC message must be a JSON object",
            ));
        };

        let has_id = obj.contains_key("id");
        let raw_id = obj.remove("id");

        let valid_id = match raw_id {
            None => None,
            Some(Value::String(s)) => Some(Value::String(s)),
            Some(Value::Number(n)) => Some(Value::Number(n)),
            Some(_) => {
                return Some(JsonRpcResponse::error(
                    Value::Null,
                    INVALID_REQUEST,
                    "JSON-RPC id must be a string or number (not null)",
                ));
            }
        };

        let error_id = valid_id.clone().unwrap_or(Value::Null);

        match obj.get("jsonrpc").and_then(Value::as_str) {
            Some(JSONRPC_VERSION) => {}
            Some(other) => {
                return Some(JsonRpcResponse::error(
                    error_id,
                    INVALID_REQUEST,
                    format!("Unsupported jsonrpc version: {other}"),
                ));
            }
            None => {
                return Some(JsonRpcResponse::error(
                    error_id,
                    INVALID_REQUEST,
                    "Missing or non-string \"jsonrpc\" field (must be \"2.0\")",
                ));
            }
        }

        let method = match obj.get("method").and_then(Value::as_str) {
            Some(m) if !m.is_empty() => m.to_string(),
            _ => {
                return Some(JsonRpcResponse::error(
                    error_id,
                    INVALID_REQUEST,
                    "Missing or invalid \"method\" field",
                ));
            }
        };

        let params = obj.remove("params");

        // JSON-RPC notifications omit "id" entirely and MUST NOT produce a response.
        if !has_id {
            return None;
        }
        let id = valid_id.expect("has_id implies valid_id is Some");

        let response = match method.as_str() {
            "initialize" => self.handle_initialize(id, params),
            "ping" => JsonRpcResponse::success(id, json!({})),
            "tools/list" => {
                let tools = self.registry.definitions();
                JsonRpcResponse::success(id, json!({ "tools": tools }))
            }
            "tools/call" => self.handle_tools_call(id, params),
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

        let ctx = ToolContext {
            vault: &self.vault,
            remote_image_policy: self.remote_image_policy,
        };
        let Some(result) = self
            .registry
            .call(&ctx, &call_params.name, call_params.arguments)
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
