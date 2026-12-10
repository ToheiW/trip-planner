# 06: MCP client setup documentation and end-to-end lifecycle verification

**What to build:** Add clear user-facing documentation for building, configuring, and using `trip-planner-mcp` across MCP clients (Claude Desktop, Claude Code, Cursor, Antigravity), and add a comprehensive end-to-end integration test suite that drives the full **Trip** lifecycle through the real `trip-planner-mcp` binary against a temporary **Vault** alongside a second **Vault** connection simulating the open desktop app.

**Blocked by:** 02: Coordinate-free Canvas auto-placement and Group/Card MCP tools, 03: Schedule semantic targeting, batch entries, and file-based Itinerary export, 04: Card image inspection and local/remote image attachment via MCP, 05: Automatic desktop live refresh on external Vault commits

Status: resolved

- [x] User-facing MCP documentation covers building `trip-planner-mcp`, configuring the **Vault** path (`--vault` and `TRIP_PLANNER_VAULT_ROOT`, defaulting to `~/TripVault`), ready-to-paste JSON config snippets for Claude Desktop, Claude Code, Cursor, and Antigravity, and a concise overview of available tools and anti-overlap behavior.
- [x] An end-to-end integration test drives the compiled `trip-planner-mcp` server over real `stdio` through a complete scenario: pre-seeded user-arranged root **Groups**/**Cards** and pasted screenshot **Card** → `list_trips` & `get_trip` → `get_card_image` inspection → batch `create_group` with nested sub-**Groups** and **Cards** (local + mock remote image) → `create_cards` → `add_schedule_entries` across auto-created **Sections** → `export_itinerary_html` to disk.
- [x] The end-to-end test asserts zero pairwise bounding-box overlaps across the entire **Canvas**, exact immutability of pre-existing user-placed root coordinates and camera state, `PRAGMA data_version` advancement on a concurrent second `VaultService` connection, valid self-contained HTML on disk, and absence of `delete_trip` or raw coordinate/dimension parameters across all advertised MCP tool schemas.
- [x] Full workspace Rust test suite (`cargo test --workspace`) and full frontend Vitest suite (`npm test`) pass cleanly.

## Answer

Published `docs/mcp.md` with build instructions, Vault resolution precedence, ready-to-paste client configs (Claude Desktop, Claude Code, Cursor, Antigravity), full 24-tool reference, remote image constraints, and coordinate-free anti-overlap behavior, and added `crates/trip-planner-mcp/tests/e2e_lifecycle.rs` verifying the full compiled-binary `stdio` lifecycle alongside a concurrent `VaultService` desktop connection. Verified full workspace Rust suite (90 tests), release build of `trip-planner-mcp`, Vitest (7 files, 71 tests), and `svelte-check` (0 errors/warnings) all green.

## Comments

Implemented and merged into `feat/mcp-server` at `01ddd80`; review hardening merged at `4341eeb`.
