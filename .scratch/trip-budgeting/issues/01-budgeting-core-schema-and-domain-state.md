# 01: Trip budgeting core schema, rollups, Tauri IPC, and VaultState foundation

**What to build:** Add the complete persistence, validation, rollup calculation, Tauri command, and frontend state foundation for **Trip** currency & **Budget**, min–max **Prices** on **Cards** and **Schedule Entries** (with linked inheritance and per-entry overrides), optional **Categories** on standalone **Schedule Entries**, and `includeBudget` plumbing for **Itinerary** export.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] SQLite migration `0006_budgeting.sql` adds `currency` (default `'CNY'`) and nullable non-negative `budget_minor` to `trips`, paired nullable non-negative `price_min_minor`/`price_max_minor` (`min <= max`) to `cards` and `schedule_entries`, and nullable `category_id` (`ON DELETE SET NULL`) to `schedule_entries`, upgrading existing **Trips** cleanly to `CNY` with no data loss.
- [x] All monetary amounts use uniform 1/100 integer minor units (`100 = 1.00`) across all currencies with a safe upper bound, currency codes are normalized and validated as 3-letter uppercase ASCII ISO codes (defaulting to `CNY`), and paired **Price** bounds reject negative values, `max < min`, or half-populated pairs.
- [x] `VaultService` supports reading and writing `currency` and optional `budget_minor` on **Trips**, setting/clearing **Prices** on **Cards** (including batch creation, group trees, full updates, and a dedicated quick-update command), setting/clearing **Prices** on standalone and linked **Schedule Entries** (where `NULL` on a linked entry inherits its **Card**'s **Price**), and assigning/clearing same-**Trip** `category_id` on standalone **Schedule Entries** (rejecting `category_id` on linked entries).
- [x] Deleting a **Category** non-destructively clears `category_id` to `NULL` on both **Cards** and standalone **Schedule Entries**; deleting a scheduled **Card** with `DetachEntries` preserves the **Card**'s **Category** and effective **Price** (keeping any existing entry-level override) on the detached standalone **Schedule Entry**.
- [x] Core Rust budget rollup module computes exact **Section** subtotals, day totals, per-**Category** rollups (in **Category** sort order plus `Uncategorized`), overall **Schedule** total, priced/unpriced entry counts, and **Budget** status (`Within`, `Straddling`, `Over` with remaining/overage deltas), keeping `Free` (`0–0`) distinct from unpriced (`None`).
- [x] Tauri commands, `ExportItineraryInput` (`includeBudget`, defaulting to `false`), frontend `VaultPersistence` adapter, live Tauri adapter, deterministic `stubServices`, frontend pure domain budget/currency formatting & rollup module (including curated travel currency list with `CNY` first, `CNY` → `¥` and `JPY` → `JP¥` disambiguation, strict 2-decimal parsing, and `.00`-omitting range formatting), and `VaultState` actions/reactive rollups are wired end-to-end.
- [x] Automated Rust core tests (including a v5-to-v6 migration test and rollup/detach/validation suites) and frontend Vitest tests (`budget` domain unit tests + `VaultState` tests) pass cleanly.

## Verification

- Implemented and reviewed; verified under full workspace checks (`cargo check --workspace --all-targets`, `cargo test --workspace` — 120 Rust tests passed, `npm test` — 122 frontend tests passed, `npm run check` — 0 errors/0 warnings, `npm run build` — clean).
