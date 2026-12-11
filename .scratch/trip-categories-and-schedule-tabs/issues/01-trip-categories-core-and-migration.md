# 01: Trip Categories persistence, migration, Tauri commands, and VaultState foundation

**What to build:** Add end-to-end support for Trip-scoped **Categories** and optional single-assignment `categoryId` on **Cards** across the Rust core **Vault** (SQLite migration `0005_categories.sql`, default seeding for new and migrated existing **Trips**, CRUD operations, cross-trip validation, non-destructive deletion), Tauri backend commands, and frontend platform/state contracts (`VaultPersistence`, Tauri adapter, deterministic test stubs, and `VaultState` tab/category/add-day state).

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] SQLite migration `0005_categories.sql` creates the `categories` table (scoped to `trip_id` with cascade delete) and adds nullable `category_id` (with `ON DELETE SET NULL`) to `cards`, seeding `Places to Go` (`sky`), `Places to Eat` (`peach`), and `Places to Stay` (`lavender`) for all existing **Trips** while leaving existing **Cards** uncategorized and untouched.
- [x] Creating a new **Trip** automatically seeds `Places to Go` (`sky`), `Places to Eat` (`peach`), and `Places to Stay` (`lavender`) in its **Category** list while leaving its **Canvas** blank.
- [x] `VaultService` supports listing, creating, updating (name/color), and deleting **Categories** (validating non-empty names, case-insensitive uniqueness per **Trip**, and valid 7-color pastel keys, and resetting affected **Cards** to uncategorized on delete), plus assigning/clearing `category_id` on **Cards** with same-**Trip** validation and returning `categories` inside **Trip** snapshots.
- [x] Tauri backend commands and frontend platform contracts (`types`, `VaultPersistence`, live Tauri adapter, and `stubServices`) expose all **Category** operations, **Card** `categoryId`, and `TripSnapshot.categories` cleanly with zero regressions to existing commands.
- [x] `VaultState` exposes `categories`, `categoryMap`, **Category** CRUD actions, `activeTab` (`"canvas" | "schedule"`), `activeCanvasCategoryFilter`, `addDay()`, tab-aware jump helpers (`jumpToScheduleEntry`, `jumpToCanvasCard`), and external `vault-changed` live-refresh updating `categories` (clearing any stale deleted-category filter while honoring active inline-edit/drag deferral).
- [x] Automated Rust core tests (including a v4-to-v5 migration upgrade test) and frontend `VaultState` Vitest tests pass cleanly.

## Comments

- Resolved on `feat/trip-categories-and-schedule-tabs` (`207c79a`; follow-up polish & code-review fixes in `6f62bad`, `6e4a710`).
