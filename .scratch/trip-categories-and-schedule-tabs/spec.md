# Trip Categories & Tabbed Canvas / Schedule Board

Status: ready-for-agent

## Problem Statement

A traveler using Trip Planner gathers places to visit, eat, and stay on an infinite **Canvas** and turns them into a chronological **Schedule**. Today, two gaps limit that workflow and block future distance-calculation and budgeting features:

- **Cards** have no lightweight classification independent of spatial **Groups**. If a traveler groups their **Canvas** by `Places to Go`, `Places to Eat`, and `Places to Stay` and later reorganizes by neighborhood or shortlist, the app loses track of what kind of place each **Card** represents—making cross-view filtering and future category-level budgeting impossible without forcing rigid **Group** layouts.
- The **Schedule** is confined to a narrow right-hand drawer showing only one day at a time. Travelers cannot visually scan Day 1, Day 2, and Day 3 **Cards** side-by-side to rough out a multi-day plan, nor does the narrow drawer leave clear visual room for future daily budget rollups and leg-by-leg distance connectors between consecutive stops.

## Solution

Evolve each **Trip**'s workspace into two clean, peer top-level tabs—**`Canvas`** and **`Schedule`**—backed by the existing single **Canvas** and **Schedule** data model, and introduce Trip-scoped, customizable **Categories** on **Cards**:

- **Trip-scoped `Categories`**: Every **Trip** owns a customizable list of named, color-coded **Categories**—pre-seeded with `Places to Go`, `Places to Eat`, and `Places to Stay` for both new **Trips** and migrated existing **Trips**—while new **Trips** keep a completely blank **Canvas**. Each **Card** can optionally carry at most one **Category**, fully independent of **Groups**, so **Groups** stay free-form, future relative distance can anchor from *any* **Card**, and future budgeting has non-overlapping buckets.
- **Enhanced `Canvas` tab**: **Cards** display editable colored **Category** pills, and the toolbar provides **Category** filter chips with non-destructive spotlight dimming (non-matching **Cards** fade in place without reflowing **Groups**) alongside an inline **Category** manager popover.
- **Full-width visual `Schedule` tab**: Replaces the right-hand **Schedule** drawer with a horizontal multi-day column board (`Day 1 | Day 2 | Day 3…`) where linked **Schedule Entries** render as rich visual **Cards** (thumbnails, titles, **Category** pills, notes, links) and standalone entries render cleanly as compact cards. A collapsible left-hand **`Cards` tray** lets travelers search, filter by **Category** or `Unscheduled`, and drag (or click-add) **Cards** directly into any Day or **Section**, with progressive **Sections**, a trailing `+ Add Day` action, inline **Itinerary** export, and bidirectional **`Canvas` ↔ `Schedule`** navigation.
- **Full ecosystem parity**: `trip-planner-mcp` exposes **Category** CRUD and **Card** category assignment for AI-assisted planning, and exported HTML/PDF **Itineraries** render subtle **Category** pills on linked **Schedule Entries** and backup **Cards**.

UI craft and interaction details are captured in the companion design brief (`design-brief.md` in this feature folder).

## User Stories

### Trip-Scoped Categories & Data Model

1. As a traveler creating a new **Trip**, I want my **Trip**'s **Category** picker to start with `Places to Go`, `Places to Eat`, and `Places to Stay` while my **Canvas** starts completely blank, so that I get immediate structure without forced empty **Groups**.
2. As a traveler opening an existing **Trip** after upgrading, I want the migration to seed `Places to Go`, `Places to Eat`, and `Places to Stay` into my **Trip**'s **Category** list while leaving every existing **Card** uncategorized and untouched on the **Canvas**, so that old **Trips** get the new workflow safely.
3. As a traveler, I want to create custom **Categories** (with a name and color from the 7-color pastel palette) on any **Trip**, so that I can tailor classifications to my trip (such as `Transit`, `Viewpoints`, or `Gear`).
4. As a traveler, I want to rename and recolor any **Category** on a **Trip** (including the three pre-seeded defaults), so that my **Categories** evolve with my trip plan.
5. As a traveler, I want deleting a **Category** to be non-destructive—automatically clearing affected **Cards** back to uncategorized rather than blocking deletion or deleting **Cards**—so that I never lose travel ideas when tidying up **Categories**.
6. As a traveler, I want each **Card** to have at most one optional **Category** that stays completely independent of **Groups**, so that regrouping **Cards** by neighborhood never overwrites their **Category** and future budget-by-category totals never double-count a **Card**.
7. As a traveler, I want **Categories** to be strictly scoped to a single **Trip** (and deleted automatically when their **Trip** is deleted), so that custom **Categories** from one trip never pollute another **Trip**.

### Canvas Tab — Category Pills, Spotlight Filtering & Navigation

8. As a traveler viewing my **Canvas**, I want categorized **Cards** to display a compact, high-contrast colored **Category** pill, so that I can distinguish sights, restaurants, stays, and custom types at a glance even inside **Groups**.
9. As a traveler on the **Canvas**, I want to assign, change, or clear a **Card**'s **Category** directly from the **Card** (via a clickable pill / quiet `+ Category` trigger and inside the inline **Card** editor), so that categorizing ideas takes one click.
10. As a traveler on the **Canvas**, I want **Category** filter chips on the **Canvas** toolbar (`All`, each **Category** with its dot and count, and `Uncategorized` when present), so that I can focus on one kind of place across my entire **Canvas**.
11. As a traveler filtering by a **Category** on the **Canvas**, I want non-matching **Cards** to dim smoothly in place (spotlight mode) rather than disappearing, so that auto-layout **Groups** never collapse or jump and I keep spatial context.
12. As a traveler on the **Canvas**, I want a `Categories` manager popover right on the toolbar where I can add, rename, recolor, and delete **Categories** inline without opening a blocking modal, so that I stay in flow.
13. As a traveler on the **Canvas**, I want each **Card** to keep its quick `Add to Day…` popover so I can still schedule a winning **Card** directly from the **Canvas** without switching tabs first.
14. As a traveler on the **Canvas**, I want clicking a **Card**'s scheduled day badge (e.g., `Day 1`) to switch directly to the **`Schedule`** tab and scroll/highlight that **Schedule Entry**, so that I can verify where it fits in the day.

### Two-Tab Workspace Shell

15. As a traveler, I want two top-level tabs in the **Trip** header—**`Canvas`** and **`Schedule`**—replacing the old right-hand **Schedule** drawer, so that both stages of trip planning share one clean, non-duplicated interface.
16. As a traveler, I want the **`Schedule`** tab to show a subtle count of scheduled entries when non-empty and support keyboard tab switching (Arrow keys on the tablist and `⌘.` / `Ctrl+.` to toggle between **`Canvas`** and **`Schedule`**), so that switching views feels effortless and native.
17. As a traveler switching between **`Canvas`** and **`Schedule`**, I want my **Canvas** camera position and zoom to be preserved when I return to **`Canvas`**, so that I never lose my place.

### Schedule Tab — Full-Width Horizontal Multi-Day Visual Board

18. As a traveler on the **`Schedule`** tab, I want to see Day 1, Day 2, Day 3, and beyond as side-by-side vertical columns in a horizontally scrollable board, so that I can visually compare and balance multiple days at once.
19. As a traveler on the **`Schedule`** tab, I want linked **Schedule Entries** to render as visual **Card** tiles showing their photo thumbnail (when present, honoring `imageFit`), title, colored **Category** pill, entry notes, expandable **Card** notes preview, and clickable source link, so that my rough plan feels visual and scannable.
20. As a traveler on the **`Schedule`** tab, I want standalone **Schedule Entries** (such as flights or check-in times) to render as clean compact text cards without an empty photo frame, and I want to add, edit, move, and delete them directly inside any Day or **Section**.
21. As a traveler roughing out a day that only has the default `All-Day` **Section**, I want the redundant `All-Day` subheader hidden so the column shows a clean stack of **Cards**, with a subtle `+ Section` control (`Morning`, `Afternoon`, `Evening` quick-picks or custom name) that reveals **Section** headers as soon as I subdivide the day.
22. As a traveler using custom **Sections** (`Morning`, `Afternoon`, `Evening`, or custom names), I want to rename, reorder, and delete custom **Sections** (rescuing entries into `All-Day` on deletion, matching existing **Schedule** rules) directly inside each Day column.
23. As a traveler on the **`Schedule`** tab, I want to drag **Schedule Entries** to reorder them within a **Section** or move them across **Sections** and Days (plus a keyboard/click `Move` fallback), so that reshaping my rough plan is immediate.
24. As a traveler on the **`Schedule`** tab, I want to reorder Days (via dragging Day column headers or keyboard/button controls) and click a trailing **`+ Add Day`** control at the right edge of the board to append a new day without opening `Edit Trip`.
25. As a traveler on the **`Schedule`** tab, I want clicking `Show on Canvas` on any linked **Schedule Entry** to switch to the **`Canvas`** tab and pan/select that **Card**, so that I can jump back to its spatial neighborhood effortlessly.
26. As a traveler on the **`Schedule`** tab, I want an **`Export Itinerary`** button in the **`Schedule`** toolbar (supporting offline HTML and print-ready PDF with the `Include unscheduled backup ideas` option), preserving all existing export capabilities.

### Schedule Tab — Collapsible Cards Tray

27. As a traveler on the **`Schedule`** tab, I want a collapsible left-hand **`Cards` tray** so that I can drag **Cards** left-to-right into Day 1, Day 2, or Day 3 and collapse the tray when I want maximum width for Day columns.
28. As a traveler using the **`Cards` tray**, I want it to display **All `Cards`** by default—with scheduled day badges (e.g., `Day 1, 2`) on already-scheduled **Cards**—so that reusable **Cards** like hotels never vanish after dropping them on Day 1.
29. As a traveler using the **`Cards` tray**, I want **Category** filter chips (`All`, each Trip **Category**, `Uncategorized`), an **`Unscheduled`** toggle, and a quick search input, so that I can rapidly find unplaced sights, restaurants, or hotels.
30. As a traveler using the **`Cards` tray**, I want both drag-and-drop onto any Day/**Section** AND a quick `+` click-to-schedule picker on each tray item, so that scheduling works equally smoothly with mouse, trackpad, or keyboard.

### MCP Server, Live Sync & Exported Itinerary

31. As an AI assistant using `trip-planner-mcp`, I want tools to list, create, update (name/color), and delete **Categories** for a **Trip**, so that I can set up or adapt custom **Categories** when collaborating with the traveler.
32. As an AI assistant using `trip-planner-mcp`, I want `get_trip` to include the **Trip**'s `categories` list and each **Card**'s `categoryId` / `categoryName`, and I want `create_cards`, `create_group` (for nested cards), and `update_card` to accept an optional `category_id` (including clearing it on update), so that I can categorize **Cards** cleanly in one pass.
33. As a traveler working side-by-side with an AI assistant while Trip Planner is open, I want external SQLite commits that add/edit **Categories**, categorize **Cards**, or update the **Schedule** to live-refresh both **`Canvas`** and **`Schedule`** tabs automatically without interrupting active drags or inline edits.
34. As a traveler exporting a shareable HTML or PDF **Itinerary**, I want linked **Schedule Entries** and optional unscheduled backup **Cards** to display a subtle, readable **Category** pill when assigned, so that exported itineraries carry the same place classification.

## Implementation Decisions

### Domain & Schema Architecture (ADR-0005)

- **SQLite Migration (`0005_categories.sql`)**:
  - Add a `categories` table (`id TEXT PRIMARY KEY`, `trip_id TEXT NOT NULL REFERENCES trips(id) ON DELETE CASCADE`, `name TEXT NOT NULL`, `color TEXT NOT NULL DEFAULT 'sky'`, `sort_order INTEGER NOT NULL DEFAULT 0`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`) with an index on `(trip_id, sort_order)` and case-insensitive uniqueness per **Trip** (enforced cleanly in service validation / unique index on `trip_id, LOWER(TRIM(name))`).
  - Add nullable `category_id TEXT REFERENCES categories(id) ON DELETE SET NULL` to `cards` with an index on `(trip_id, category_id)`.
  - Inside the migration, seed the three default **Categories** for every existing **Trip** (`Places to Go` → `sky`, `Places to Eat` → `peach`, `Places to Stay` → `lavender`, ordered `0, 1, 2`), leaving all existing **Cards** with `category_id = NULL` and untouched coordinates/groups.
- **Core `VaultService` Contracts**:
  - On `create_trip`, seed the same three default **Categories** (`Places to Go` / `sky`, `Places to Eat` / `peach`, `Places to Stay` / `lavender`) inside the trip creation transaction while leaving the **Canvas** empty.
  - Validate **Category** colors against the existing 7 pastel palette keys (`sky`, `mint`, `lavender`, `peach`, `rose`, `lemon`, `sand`) and validate non-empty trimmed names with case-insensitive duplicate rejection within the same **Trip**.
  - Validate that any `category_id` assigned to a **Card** belongs to the same **Trip** as the **Card** (reject cross-trip `category_id`).
  - Expose `list_categories`, `create_category`, `update_category` (name/color), and `delete_category` (deletes the row and sets `cards.category_id = NULL` for referencing **Cards** cleanly inside a transaction, returning cleanly even when cards referenced it).
  - Include `categories: Vec<Category>` on `TripSnapshot` / `FullTripSnapshot` and `category_id: Option<String>` on `Card` (as well as optional `category_id` on `CreateCardInput`, batch card creation inputs, and `UpdateCardInput`—taking care that updating a card's text fields preserves or explicitly sets/clears `category_id` intentionally via an explicit patch or field contract).
  - Expose `add_day` (or cleanly support incrementing `dayCount` via `update_trip`) so `+ Add Day` on the **`Schedule`** board works atomically.
- **Tauri & Frontend Platform Adapter**:
  - Mirror the new **Category** commands in the Tauri command handler and frontend `VaultPersistence` adapter, updating both the live Tauri adapter and deterministic test stub services so all frontend state & UI tests run without a live Tauri backend.
  - In `VaultState`, manage `categories`, a derived `categoryMap`, `activeTab: "canvas" | "schedule"`, `activeCanvasCategoryFilter: string | "uncategorized" | null`, category CRUD actions, `addDay()`, and tab-aware navigation helpers (`jumpToScheduleEntry(dayId, entryId)` switching to `"schedule"` and highlighting; `jumpToCanvasCard(cardId)` switching to `"canvas"` and requesting pan/selection).
  - Ensure external `vault-changed` live-refresh reloads `categories` alongside `cards`, `groups`, and `scheduleDays`, clearing stale filter selections if an externally deleted **Category** was active, while honoring active inline-edit/drag deferral on both tabs.

### Frontend UI Architecture

- **Replace `SchedulePanel` with Two-Tab Shell**:
  - Remove the collapsible right-hand `SchedulePanel` drawer and obsolete cross-pane canvas-to-drawer pointer drag state; replace the header `Schedule` toggle button with an accessible segmented tab bar (`Canvas` | `Schedule`).
  - Update `⌘.` / `Ctrl+.` to toggle between `Canvas` and `Schedule`, and preserve **Canvas** camera state cleanly across tab switches.
  - Keep `CardItem`'s inline `Add to Day…` popover so quick scheduling from the **Canvas** remains one click away.
- **Category UI Modules**:
  - Introduce a shared frontend category palette helper mapping the 7 pastel keys (`sky`, `mint`, `lavender`, `peach`, `rose`, `lemon`, `sand`) to accessible pill fill, border, dot, and hue-tinted ink classes (≥4.5:1 contrast).
  - Add inline **Category** pill + picker popover on `CardItem`, inline **Category** select inside `CardItem`'s edit form, toolbar filter chips + spotlight dimming (`opacity-25` on non-matching **Cards**) on `CanvasToolbar`/`Canvas`, and an inline `CategoryManagerPopover` for add/rename/recolor/delete.
- **Full-Width `Schedule` Board & Collapsible `Cards` Tray**:
  - Build a dedicated `ScheduleBoard` component (sub-header toolbar with tray toggle, summary, and `Export Itinerary` HTML/PDF popover; horizontal multi-day columns; day drag/keyboard reorder; progressive `All-Day` section header hiding when no custom **Sections** exist; rich visual linked **Card** tiles + compact standalone entry cards; drag-and-drop and click-move across days/**Sections**; trailing `+ Add Day` button).
  - Build a dedicated collapsible left-hand `ScheduleCardsTray` component (search, `Unscheduled` toggle, **Category** filter chips, draggable **Card** items with scheduled day badges, and `+` quick-schedule popover).
  - Wire inline-editing deferral into `VaultState.setInlineEditing("schedule", ...)` and `VaultState.setInlineEditing("categories", ...)` so external MCP commits never wipe active edits on either tab.

### MCP Server & Itinerary Export

- **`trip-planner-mcp`**:
  - Add `list_categories`, `create_category`, `update_category`, and `delete_category` tools; note `delete_category` in `SERVER_INSTRUCTIONS` alongside existing delete tools (or clarify its non-destructive reset behavior).
  - Update `get_trip` semantic payload to include top-level `categories` (`id`, `name`, `color`, `sortOrder`) and on each `SemanticCard` include `categoryId` and resolved `categoryName` (omitted or `null` when uncategorized).
  - Accept optional `category_id` in `create_cards`, `create_group` (on card specs), and `update_card` (supporting explicit `null` to clear a **Category** vs. omitting the field to leave it unchanged).
  - Update `SERVER_INSTRUCTIONS` and `docs/mcp.md` to document **Categories**.
- **`Itinerary` HTML/PDF Export**:
  - Update `itinerary.rs` to look up each linked **Card**'s **Category** from `FullTripSnapshot.categories` and render a subtle hue-tinted, print-safe **Category** pill on linked **Schedule Entries** and backup **Cards** (with zero layout breakage when uncategorized).

## Testing Decisions

### What Makes a Good Test

- Test observable user and protocol behavior at the highest practical seams—persisted SQLite **Vault** operations, end-to-end MCP `stdio` JSON-RPC calls, rendered Svelte component DOM interactions via `FrontendServices` stubs, and exported **Itinerary** HTML output—rather than internal CSS class names or private helper internals.
- Every persistence and migration test runs against real temporary SQLite WAL databases (`tempfile::TempDir`), including upgrading a pre-migration v4 database populated with existing **Trips** and **Cards** to verify safe default **Category** seeding and `ON DELETE SET NULL` behavior.

### Modules & Seams Tested

- **Core Vault & Migration Seam (`trip-planner-core`)**:
  - Migration upgrade test from schema v4 → v5 confirming existing **Trips** receive `Places to Go`, `Places to Eat`, `Places to Stay` while existing **Cards** keep `category_id = None` and unchanged positions.
  - `create_trip` default **Category** seeding, CRUD validation (empty name, case-insensitive duplicate name, invalid color, cross-trip `category_id` rejection), and non-destructive `delete_category` clearing `cards.category_id` back to `None`.
  - `Itinerary` HTML export tests confirming **Category** pills appear cleanly on categorized scheduled entries and backup **Cards**, and are omitted when uncategorized.
- **MCP `stdio` Seam (`trip-planner-mcp`)**:
  - End-to-end JSON-RPC tests for `list_categories`, `create_category`, `update_category`, `delete_category`, `get_trip` returning `categories` + `categoryId`/`categoryName`, setting/clearing `category_id` via `create_cards`, `create_group`, and `update_card`, and error handling for invalid/cross-trip categories.
- **Frontend State & UI Seam (Vitest + Testing Library via `stubServices`)**:
  - `VaultState.test.ts`: **Category** CRUD, optimistic/synced state updates, `activeTab` switching, `addDay`, external `vault-changed` reload refreshing categories and clearing stale filters while deferring during inline edits.
  - `Canvas.test.ts` / `Groups.test.ts`: **Category** pill rendering, inline category assignment/clearing, toolbar **Category** filter spotlighting (dimming non-matching **Cards** while keeping **Groups** intact), `CategoryManagerPopover` CRUD, and clicking a **Card**'s day badge switching to `Schedule`.
  - `App.test.ts` & `ScheduleBoard.test.ts`: Two-tab `Canvas` | `Schedule` switching (click & `⌘.`), absence of old right-hand drawer, multi-day horizontal column rendering, visual linked **Card** tiles vs. compact standalone entries, progressive `All-Day` header hiding/showing when custom **Sections** are added, collapsible left-hand `Cards` tray (`All` default with day badges, `Category` filter, `Unscheduled` toggle, search, drag & quick-add), `+ Add Day`, day/entry reordering, `Show on Canvas` jump, and `Export Itinerary` HTML/PDF controls.

### Prior Art

- `crates/trip-planner-core` SQLite persistence and `itinerary.rs` unit tests using `tempfile::TempDir`.
- `crates/trip-planner-mcp/tests/canvas_mcp.rs` and `schedule_mcp.rs` end-to-end `stdio` MCP protocol tests.
- `src/lib/state/VaultState.test.ts`, `src/App.test.ts`, `src/Canvas.test.ts`, and `src/test/stubServices.ts` for deterministic frontend testing.

## Out of Scope

- Distance calculation, geocoding, coordinates/addresses on **Cards**, interactive maps, or leg-by-leg route durations (future feature; this spec builds the clean structural runway for it).
- Budget/cost fields, currency conversion, or daily/trip cost calculations (future feature; single-assignment **Categories** and multi-day column headers prepare the runway for it).
- Separate per-category **Canvas** tabs or automatic seeding of starter **Groups** on new **Trips**.
- Multi-label **Tags** on **Cards** (explicitly rejected in favor of single-assignment **Categories** per ADR-0005).
- Keeping the legacy right-hand **Schedule** drawer alongside the **`Schedule`** tab.

## Further Notes

- **ADR Alignment**: Implements ADR-0005 (`0005-trip-categories-and-tabbed-schedule-board.md`), while preserving ADR-0001 (single SQLite WAL **Vault**), ADR-0002 (custom Svelte DOM **Canvas**), ADR-0003 (standalone `stdio` MCP + `PRAGMA data_version` live refresh), and ADR-0004 (coordinate-free MCP **Canvas** auto-placement).
- **Domain Glossary**: Uses all canonical terms in `GLOSSARY.md` (**Vault**, **Trip**, **Canvas**, **Group**, **Card**, **Category**, **Schedule**, **Section**, **Schedule Entry**, **Itinerary**).
