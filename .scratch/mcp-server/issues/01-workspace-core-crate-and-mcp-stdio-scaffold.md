# 01: Extract core Vault crate and build stdio MCP scaffold with Trip tools

**What to build:** Reorganize the Rust backend into a clean 3-crate Cargo workspace (`trip-planner-core`, the existing Tauri desktop crate, and the new standalone `trip-planner-mcp` binary) so all **Vault** and **Itinerary** logic is shared with zero Tauri/WebKit dependency in the MCP binary, and deliver a working `trip-planner-mcp` `stdio` server supporting `--vault` / `TRIP_PLANNER_VAULT_ROOT` (defaulting to `~/TripVault`), `server_instructions`, `list_trips`, coordinate-free semantic `get_trip`, `create_trip`, and `update_trip` (omitting `delete_trip`).

**Blocked by:** None (can start immediately)

Status: resolved

- [x] A 3-crate Cargo workspace separates shared **Vault** and **Itinerary** logic into `trip-planner-core`, with the existing Tauri desktop app crate and a new standalone `trip-planner-mcp` binary crate both depending on it; `trip-planner-mcp` compiles and tests without pulling in Tauri or WebKit.
- [x] All existing desktop Rust **Vault**, **Itinerary**, and Tauri command contracts remain 100% backwards-compatible and existing Rust and frontend test suites pass untouched.
- [x] `trip-planner-mcp` starts cleanly over `stdio`, resolves the **Vault** directory from `--vault <path>`, `TRIP_PLANNER_VAULT_ROOT`, or default `~/TripVault`, and returns concise domain-aware `server_instructions` during MCP initialization.
- [x] `list_trips` returns all **Trips** in the **Vault** (ID, title, start date, day count, timestamps) without camera geometry fields.
- [x] `get_trip` returns a coordinate-free semantic hierarchy: **Trip** metadata, nested **Groups** with ordered child **Cards** and sub-**Groups**, separate `ungroupedCards`, and ordered **Schedule** days (1-based `dayNumber`, computed calendar date when `startDate` is set, `dayId`, **Sections**, and **Schedule Entries** with resolved titles); each **Card** omits raw coordinates/dimensions and includes `hasImage`, absolute asset path when present, `imageFit`, and 1-based `scheduledDays`.
- [x] `create_trip` and `update_trip` (including safe `trim_mode` validation when shortening days with **Schedule Entries**) work end-to-end over MCP `stdio`, while `delete_trip` is intentionally not exposed as an MCP tool.
- [x] Automated end-to-end MCP `stdio` tests verify initialization, tool discovery, `list_trips`, `get_trip`, `create_trip`, `update_trip`, and absence of `delete_trip` against temporary SQLite **Vaults**.

## Answer

Extracted the shared `VaultService` and `itinerary` logic into `crates/trip-planner-core`, preserved all existing Tauri desktop contracts in `src-tauri`, and scaffolded the standalone zero-Tauri `crates/trip-planner-mcp` `stdio` server with `--vault` / `TRIP_PLANNER_VAULT_ROOT` / `~/TripVault` resolution, domain `server_instructions`, modular tool registry, and `list_trips`, `get_trip`, `create_trip`, and `update_trip` tools (intentionally omitting `delete_trip`). Hardened with `IMMEDIATE` SQLite transactions, atomic `VaultService::patch_trip`, tilde/relative Vault path absolutization, and strict JSON-RPC 2.0 + MCP protocol version negotiation fallback.

## Comments

Implemented and merged into `feat/mcp-server` at `c5ce281`; review hardening merged at `4341eeb`.
