# 04: MCP server budgeting parity and Itinerary HTML/PDF budget export

**What to build:** Extend HTML/PDF **Itinerary** export to render **Prices**, **Section** subtotals, day totals, overall **Schedule** total, **Budget** summary, and per-**Category** breakdown when `include_budget` is enabled, and bring `trip-planner-mcp` to full budgeting read/write/rollup parity.

**Blocked by:** 01: Trip budgeting core schema, rollups, Tauri IPC, and VaultState foundation

**Status:** resolved

- [x] HTML/PDF **Itinerary** export (`itinerary.rs`) leaves exported HTML completely free of budget/price markup when `include_budget` is `false`, and when `include_budget` is `true` renders a print-safe top **Budget Summary** (overall **Schedule** total, unpriced count if partial, **Budget** cap comparison status when set, and compact per-**Category** breakdown), day totals in day headers, right-aligned **Section** subtotals in **Section** headers, and compact **Price** pills on priced **Schedule Entries** (and on unscheduled backup **Cards** when `include_backup_ideas` is also `true`).
- [x] `trip-planner-mcp` accepts and returns `currency` and optional `budget` (major-unit decimal numbers converted cleanly to integer minor units) on Trip tools (`list_trips`, `get_trip`, `create_trip`, `update_trip`).
- [x] `trip-planner-mcp` accepts optional `priceMin` / `priceMax` (major-unit decimals; single `priceMin` sets exact `min == max`, explicit `null` clears) on `create_cards`, `create_group` card specs, `update_card`, `add_schedule_entries`, and `update_schedule_entry`, plus optional `categoryId` on standalone **Schedule Entries** (rejected on linked entries).
- [x] `get_trip` in `trip-planner-mcp` returns formatted and numeric **Prices** on **Cards** and **Schedule Entries** (with `isPriceOverride` and resolved `categoryId`/`categoryName`), per-**Section** `subtotal`, per-day `total`, and top-level `budgetSummary` (overall total, priced/unpriced counts, **Budget** status & deltas, and per-**Category** breakdown).
- [x] `export_itinerary` in `trip-planner-mcp` accepts optional `includeBudget` (default `false`), and `SERVER_INSTRUCTIONS` plus `docs/mcp.md` document the budgeting fields and rollup semantics.
- [x] Rust integration tests cover `itinerary.rs` (`include_budget` on/off, `Free` vs unpriced, backup card prices, category breakdown) and `trip-planner-mcp` end-to-end budgeting tool calls and error validation.

## Verification

- Implemented and reviewed; verified under full workspace checks (`cargo check --workspace --all-targets`, `cargo test --workspace` — 120 Rust tests passed, `npm test` — 122 frontend tests passed, `npm run check` — 0 errors/0 warnings, `npm run build` — clean).
