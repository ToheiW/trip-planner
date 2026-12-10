# Trip Planner MCP Server

Status: ready-for-agent

## Problem Statement

A traveler uses Trip Planner as a local-first, visual desktop tool—pasting screenshots and links onto a free-form **Canvas**, organizing options into pastel **Groups**, and dragging winners into a day-by-day **Schedule** that exports into a shareable **Itinerary**. Today, all planning and organization must be done manually in the desktop UI:

- AI assistants cannot read an existing **Trip**'s **Canvas**, **Groups**, **Cards**, pasted screenshots, or **Schedule** to help research destinations, extract details from pasted screenshots, organize ideas, or draft a day-by-day **Schedule**.
- Naive CRUD exposure of raw **Canvas** geometry (`pos_x`, `pos_y`, pixel widths/heights) makes AI assistants painful and fragile to use: LLMs guess overlapping coordinates, create awkward card dimensions, juggle dozens of sequential UUID calls to build a single **Group** or day's **Schedule**, or accidentally scramble the traveler's carefully arranged free-form **Canvas** layout.
- When a traveler works side-by-side with an AI assistant while Trip Planner is open, external SQLite edits would go unseen in the desktop app unless the UI detects external commits safely without interrupting active drags or inline editing.

## Solution

Add a standalone Rust `stdio` MCP server (`trip-planner-mcp`) sharing the core **Vault** and **Itinerary** logic with the Tauri desktop app via a clean Cargo workspace, paired with automatic `PRAGMA data_version` live refresh in the desktop app.

For the traveler, any MCP-compatible AI client (Claude Desktop, Claude Code, Cursor, Antigravity) can read and collaborate on **Trips** whether the desktop app is open or closed—inspecting pasted screenshots on demand, researching and batch-creating color-coded **Groups** and **Cards** (with local or downloaded remote images), organizing **Cards** across **Groups**, drafting and adjusting the day-by-day **Schedule** using human-friendly day numbers and **Section** names, and exporting shareable **Itinerary** HTML files to disk. Every AI-created root item is placed automatically in open **Canvas** space using conservative Rust footprint estimation, raw pixel coordinates and sizes are hidden from AI tools, and existing user-positioned root items are never silently moved—preserving 100% free-form control in the desktop app while keeping AI additions clean and overlap-free.

## User Stories

### Runtime, Configuration & Live Sync

1. As a traveler, I want to run `trip-planner-mcp` as a standalone `stdio` MCP server, so that my AI assistants can inspect and edit my **Trips** even when the Trip Planner desktop app is closed.
2. As a traveler, I want `trip-planner-mcp` to open my default `~/TripVault` **Vault** automatically and accept a `--vault` CLI flag or `TRIP_PLANNER_VAULT_ROOT` environment variable override, so that it works out of the box and supports custom or test **Vaults**.
3. As a traveler, I want the MCP server to include concise `server_instructions` during initialization, so that any AI client immediately understands Trip Planner's domain model (organizing **Cards** inside **Groups**, inspecting pasted screenshots via `get_card_image`, linking **Cards** into the **Schedule**, and leaving free-form coordinates to the server).
4. As a traveler working side-by-side with an AI assistant while the desktop app is open, I want the desktop app to automatically detect external SQLite commits via `PRAGMA data_version` and refresh the **Trips** list, active **Canvas**, and **Schedule** within roughly one second, so that AI changes appear live without manual reloading.
5. As a traveler, I want live refresh never to fire spuriously on my own edits in the desktop app, so that normal interactive work stays smooth and flicker-free.
6. As a traveler, I want live refresh to preserve my current **Canvas** camera position and active selections, so that AI additions never yank my viewport around.
7. As a traveler dragging a **Card**/**Group** or typing inside an inline edit form, I want incoming live-refresh updates to defer until my drag or inline edit finishes (and then apply cleanly), so that external AI edits never interrupt or wipe my in-progress work.
8. As a traveler, I want the desktop app to gracefully recover if the currently open **Trip** or selected item is modified externally, keeping the UI consistent without crashing or showing stale ghosts.

### Semantic Reads & Trip Management

9. As an AI assistant, I want to list all **Trips** in the **Vault** with their IDs, titles, start dates, day counts, and timestamps, so that I can identify which **Trip** the traveler is asking about.
10. As an AI assistant, I want to read a complete **Trip** as a clean, coordinate-free semantic hierarchy—nested **Groups** containing their ordered child **Cards** and sub-**Groups**, a separate list of ungrouped **Cards**, and ordered **Schedule** days (`dayNumber` 1-based, computed calendar date when `startDate` is set, `dayId`) with **Sections** and **Schedule Entries** (including resolved display titles)—so that I can reason about the **Trip** without pixel-coordinate or camera noise.
11. As an AI assistant, I want each **Card** in a **Trip** read to include a `hasImage` flag, its resolved asset path when present, and which days it is scheduled on, so that I know which **Cards** have screenshots worth inspecting and which options are still unscheduled backups.
12. As an AI assistant, I want to create a new **Trip** with a title, optional start date, and optional day count, so that I can bootstrap a brand-new **Trip** from a prompt.
13. As an AI assistant, I want to update an existing **Trip**'s title, start date, or day count (requiring explicit `trim_mode` when shortening days that contain **Schedule Entries**), so that I can adjust dates or duration safely.
14. As a traveler, I want `delete_trip` omitted from the MCP server, so that a misunderstood AI prompt can never permanently wipe out an entire **Trip** and its saved photo folder.

### Coordinate-Free Canvas, Anti-Overlap & Free-Form Preservation

15. As a traveler, I want raw `(pos_x, pos_y)` coordinates and pixel dimensions (`width`, `image_height`, `wrap_width`) hidden from all MCP tools, so that AI cannot guess colliding pixel positions or awkward card sizes while I retain full free-form dragging and resizing in the desktop app.
16. As an AI assistant, I want to create a **Card** directly inside a target **Group** in a single call (with optional title, notes, source URL, `image_fit`, and optional local or remote image), so that CSS auto-layout inside the **Group** prevents overlaps automatically.
17. As an AI assistant, I want to create an ungrouped root **Card** when appropriate and have the server automatically place it in guaranteed open **Canvas** space, so that loose **Cards** never stack on top of each other or overlap existing items.
18. As an AI assistant, I want to create a top-level **Group** (with title and pastel `color` from `sky`, `mint`, `lavender`, `peach`, `rose`, `lemon`, `sand`) and have the server automatically place it in open **Canvas** space with generous breathing room, so that new **Groups** never collide with my existing **Canvas** layout.
19. As an AI assistant, I want to create nested sub-**Groups** inside an existing **Group**, so that I can organize complex categories (such as neighborhoods or hotel tiers) cleanly with zero manual positioning.
20. As an AI assistant, I want to create a **Group** together with its initial **Cards** and optional nested sub-**Groups** in a single atomic tool call (returning all created IDs), so that building a whole category of options takes one round-trip with no half-written state on validation errors.
21. As an AI assistant, I want to add multiple **Cards** to an existing **Group** (or as a tidy non-overlapping cluster at the root **Canvas**) in a single atomic batch call, so that I can populate options quickly without dozens of sequential calls.
22. As a traveler, I want newly placed top-level **Groups** to reserve their full `wrap_width` (or default `600px` CSS max-width) horizontally from creation time, so that if an AI creates several empty **Groups** first and populates them with **Cards** afterward, expanding **Groups** never collide horizontally with their neighbors.
23. As a traveler, I want the server's Rust footprint estimator to conservatively account for **Card** images, titles, notes, URLs, and recursive flex-wrapped **Group** contents, so that auto-placement stays overlap-free even when the desktop app is closed and no live DOM measurements exist.
24. As a traveler, I want MCP operations never to silently reposition any existing root-level **Group** or ungrouped **Card** (nor alter my saved **Canvas** camera), so that my manual free-form **Canvas** arrangement always stays exactly where I put it.
25. As an AI assistant, I want to update a **Card**'s title, notes, source URL, or `image_fit` (`fill` or `fit`) and update a **Group**'s title or pastel `color`, so that I can refine details and color-code categories cleanly.
26. As an AI assistant, I want to move or reorder **Cards** and **Groups** into another **Group**, reorder siblings inside a **Group**, or move an item out to the root **Canvas** (auto-placed in open space), while enforcing cycle-prevention and same-**Trip** rules.
27. As an AI assistant, I want to delete an individual **Card** (requiring explicit `delete_entries` or `detach_entries` mode whenever the **Card** is linked to **Schedule Entries**), so that scheduled plans are never broken silently.
28. As an AI assistant, I want to delete a **Group** non-destructively (promoting its children into the parent **Group**, or onto the root **Canvas** using overlap-safe placement when deleting a top-level **Group**), so that ungrouping never destroys **Cards** or drops them on top of neighboring items.

### Card Images (Inspecting Screenshots & Attaching Local/Remote Media)

29. As an AI assistant, I want an on-demand `get_card_image` tool that returns a **Card**'s saved image as MCP image content (base64 + MIME type), so that multimodal models can read screenshots the traveler pasted onto the **Canvas** (for example, to fill in titles, notes, URLs, or schedule entries) without bloating every **Trip** read.
30. As an AI assistant, I want to attach or replace a **Card**'s image from a local file path (and specify a local file path when creating a **Card**), reusing **Vault** image validation and asset storage, so that local photos or screenshots can be added offline.
31. As an AI assistant, I want to attach or replace a **Card**'s image from a direct remote `http://` or `https://` `image_url` (and specify `image_url` when creating a **Card**), so that I can populate visual **Cards** when researching destinations online.
32. As a traveler, I want remote image downloads to enforce strict `http(s)` scheme checks, request timeouts, maximum file-size limits, and real image-format verification on the downloaded bytes, so that broken links, HTML error/login pages, or huge payloads are rejected cleanly without saving corrupt assets into my **Vault**.

### Schedule & Itinerary Ergonomics

33. As an AI assistant, I want to add **Card**-linked or standalone **Schedule Entries** by targeting either a direct `section_id` or a semantic `trip_id` + 1-based `day_number` + optional `section_name` (defaulting to `All-Day`, matching existing **Sections** case-insensitively, and automatically creating a missing custom **Section** such as `"Morning"` or `"Dinner"`), so that building a multi-day **Schedule** requires minimal round-trips and avoids UUID juggling.
34. As an AI assistant, I want to add multiple **Schedule Entries** (linked and/or standalone across days and **Sections**) in a single atomic batch call, so that I can draft an entire multi-day **Schedule** cleanly.
35. As an AI assistant, I want to update a **Schedule Entry**'s title (for standalone entries) or notes, move/reorder a **Schedule Entry** across days or **Sections** (by `section_id` or `day_number` + `section_name`), and delete a **Schedule Entry** without deleting its linked **Card**.
36. As an AI assistant, I want to create, rename, reorder, and delete custom **Sections** (keeping `All-Day` first and rescuing deleted **Section** entries into `All-Day`), and reorder days within a **Trip**.
37. As an AI assistant, I want an `export_itinerary_html` tool that generates the self-contained offline **Itinerary** HTML (optionally including unscheduled backup **Cards**) and writes it directly to a local file path on disk—returning the saved file path and byte size rather than dumping megabytes of base64 HTML into context.

### Client Setup & Maintainability

38. As a traveler, I want clear setup documentation with build commands and ready-to-paste MCP client configuration snippets (Claude Desktop, Claude Code, Cursor, Antigravity), so that connecting `trip-planner-mcp` takes under a minute.
39. As a maintainer, I want shared **Vault** and **Itinerary** logic extracted into a core Rust workspace crate cleanly decoupled from Tauri and MCP dependencies, so that compiling and testing the MCP server never builds Tauri/WebKit and desktop builds never pull in MCP or HTTP client crates.

## Implementation Decisions

### Workspace & Process Architecture (ADR-0003)

- Convert the Rust project into a 3-crate Cargo workspace:
  - A core library crate (`trip-planner-core`) owning `VaultService`, domain/input/error types, SQLite migrations, shared canvas bounds, conservative footprint/auto-placement layout helpers, `PRAGMA data_version` querying, and pure **Itinerary** HTML generation—with zero dependency on Tauri, MCP, or HTTP crates.
  - The existing Tauri desktop crate (`src-tauri`) depending on `trip-planner-core`, preserving all existing Tauri commands, serialized wire payloads, and boundary tests unchanged while adding a lightweight background watcher for external **Vault** commits.
  - A standalone `stdio` MCP binary crate (`trip-planner-mcp`) depending on `trip-planner-core`, an official Rust MCP SDK (e.g., `rmcp`) over `stdio`, and an HTTP client for validated direct remote image downloads.
- Support `--vault <path>` CLI argument and `TRIP_PLANNER_VAULT_ROOT` environment variable in `trip-planner-mcp`, defaulting to `VaultService::default_vault_root()` (`~/TripVault`).
- Keep SQLite schema unchanged (zero new schema migrations); preserve ADR-0001's single-**Vault** SQLite WAL layout and ADR-0002's custom Svelte DOM **Canvas**.

### Desktop Live Refresh via `PRAGMA data_version` (ADR-0003)

- Expose a lightweight read helper on `VaultService` that queries SQLite's `PRAGMA data_version` on the app's connection. Because SQLite increments `PRAGMA data_version` only when *another* database connection commits a write, the desktop app will never trigger false reloads from its own saves.
- Run a lightweight background polling task in the Tauri backend (e.g., every ~750ms) that tracks the last observed `data_version` and emits a `vault-changed` Tauri event to the frontend whenever the version changes.
- In frontend `VaultState` (wired through the existing platform adapter seam so tests remain deterministic without live Tauri), listen for external vault-change notifications and reload the **Trips** list and active **Trip** snapshot (updating `trips`, `cards`, `groups`, `scheduleDays` without resetting camera state).
- If a drag/resize preview session or an inline **Card**/**Group** edit is currently active, record a pending-reload flag instead of clobbering UI state mid-gesture, and immediately run the deferred reload once the preview/edit completes or cancels.

### Coordinate-Free Canvas Auto-Placement Engine (ADR-0004)

- Implement a pure, deterministic layout module in `trip-planner-core` that computes conservative bounding boxes for every top-level item on a **Canvas**:
  - **Card footprint**: Uses stored `width`, `image_height` (when `image_path` is present), conservative text-wrapping line estimates for `title` and `notes` (respecting explicit newlines and line-width wrapping), `source_url` line height, footer badge/button bar height, and card padding/margins—intentionally biased slightly tall so real DOM rendering never exceeds the estimate.
  - **Top-level Group footprint**: Uses `wrap_width.unwrap_or(600.0)` as the reserved horizontal footprint width (matching the desktop app's `max-width: 600px` CSS rule so an empty **Group** placed before its **Cards** are added will never expand horizontally into its neighbor), and simulates recursive CSS flex-wrap rows (`12px` gap, container padding, header height, minimum empty body height) to compute conservative height.
- Auto-placement rules for new root-level items:
  - **Empty Canvas**: Start near `(80, 80)`.
  - **Top-level Groups**: Place horizontally side-by-side to the right of existing root content with generous margin (e.g., `64px` gap) up to a readable canvas row width (e.g., ~`2400px` / ~3–4 Groups across), wrapping to a fresh horizontal band cleanly below the maximum estimated bottom (`max_bottom + 80px`) once a row is full. Placing top-level **Groups** side-by-side lets each **Group** grow downward freely as **Cards** are added without colliding with siblings.
  - **Ungrouped root Cards**: Place in open space (either extending a neat horizontal mini-row / grid of ungrouped cards with `32px` gaps or starting a clear region beside/below existing content) and verify zero rectangle intersection against every existing root item's conservative bounding box before committing.
  - **Immutability**: Never modify `pos_x`/`pos_y` of any existing root **Group** or ungrouped **Card**, and never modify the **Trip**'s camera.
  - **Overlap-safe `delete_group` promotion**: When MCP deletes a top-level **Group** that has children, promote each child to the root **Canvas** using overlap-safe auto-placement (avoiding collisions with other root items on the **Canvas**).

### MCP Protocol Surface & Tool Design

- Expose **MCP Tools + `server_instructions`** (no Resources or Prompts in v1).
- All read payloads return a coordinate-free semantic view:
  - `list_trips`: Trips summary (`id`, `title`, `startDate`, `dayCount`, `createdAt`, `updatedAt`; no camera fields).
  - `get_trip`: Full semantic snapshot with `trip`, `canvas: { groups: NestedGroup[], ungroupedCards: SemanticCard[] }`, and `schedule: { days: SemanticDay[] }` where each day has 1-based `dayNumber`, optional ISO `date` derived from `startDate`, `dayId`, and ordered `sections` → `entries` with resolved titles. Each `SemanticCard` omits `posX`/`posY`/`width`/`imageHeight` and includes `id`, `title`, `notes`, `sourceUrl`, `hasImage`, `imagePath` (absolute asset path when present), `imageFit`, and `scheduledDays` (1-based day numbers).
- Tool set covering the full lifecycle (excluding `delete_trip`):
  - **Trips**: `list_trips`, `get_trip`, `create_trip`, `update_trip`
  - **Canvas Groups & Cards**:
    - `create_group` (supports top-level or `parent_group_id`, `color` from the 7 pastel keys, and optional atomic `cards` and recursive `subgroups` arrays)
    - `update_group` (`title`, `color`)
    - `move_group` (`target_parent_group_id`, `target_index`; root extraction auto-places in open space)
    - `delete_group` (non-destructive; overlap-safe root promotion)
    - `create_cards` (atomic creation of one or more **Cards** into a target `group_id` or auto-placed at root, each supporting `title`, `notes`, `source_url`, `image_fit`, and optional `image_path` or `image_url`)
    - `update_card` (partial or explicit updates to `title`, `notes`, `source_url`, `image_fit`)
    - `move_card` (`target_group_id`, `target_index`; root extraction auto-places in open space)
    - `delete_card` (supports `mode: "delete_entries" | "detach_entries"` when linked to **Schedule Entries**)
  - **Card Images**:
    - `attach_card_image` (accepts either local `image_path` or remote `image_url`, plus optional `image_fit`)
    - `get_card_image` (returns the **Card**'s saved asset as MCP `ImageContent` with base64 data and accurate MIME type)
  - **Schedule & Itinerary**:
    - `add_schedule_entries` (atomic single or batch creation of **Card**-linked and/or standalone **Schedule Entries**, targeting either `section_id` or `day_number` (1-based) + optional `section_name` defaulting to `All-Day` with case-insensitive match and auto-creation of missing custom **Sections**)
    - `update_schedule_entry`, `move_schedule_entry` (supporting `section_id` or `day_number` + `section_name`), `delete_schedule_entry`
    - `create_section`, `rename_section`, `reorder_sections`, `delete_section`, `reorder_days`
    - `export_itinerary_html` (`trip_id`, optional `output_path` defaulting cleanly under `~/Downloads/<trip-slug>-itinerary.html`, optional `include_backup_ideas`; writes file to disk and returns `{ path, bytesWritten }`)
- Remote image download validation:
  - Allow only `http://` and `https://` URLs.
  - Enforce a strict timeout (e.g., 15s) and maximum download size (e.g., 15 MiB) while streaming/reading so oversized responses are aborted early.
  - Detect and validate real image bytes (via magic bytes / `image` crate format guessing for PNG, JPEG, WebP, GIF, BMP, TIFF, plus supported extensions) so HTML error pages, redirects to login forms, or non-image payloads return a clear validation error without touching the **Vault**.

### Vault Core Additions for Atomicity

- Add atomic core methods on `VaultService` as needed (such as creating a **Card** directly inside a **Group**, atomic batch creation of a **Group** tree / **Cards** / **Schedule Entries**, overlap-safe root promotion, and `data_version()`), keeping all existing public `VaultService` methods and Tauri command contracts 100% backwards-compatible.

## Testing Decisions

### What Makes a Good Test

- Test observable behavior at high architectural seams—MCP JSON-RPC `stdio` tool requests/responses, persisted SQLite **Vault** state and saved asset files on disk, non-overlapping bounding-box invariants, and frontend `VaultState` reload/deferral behavior—rather than private internal helper functions.
- Use real temporary **Vault** directories and real SQLite WAL databases; for remote image downloads, use an in-process local HTTP test server (never hitting the public internet in tests).

### Modules & Seams Tested

- **Primary MCP Seam (End-to-end `stdio` MCP protocol tests)**: Spawn or connect an in-process MCP client/transport against the real `trip-planner-mcp` server backed by a temporary SQLite **Vault**:
  - Verify `initialize` capabilities, `server_instructions`, tool listing (confirming `delete_trip` is absent and no tool accepts raw `pos_x`/`pos_y`/pixel size parameters).
  - Verify semantic `get_trip` hierarchy (nested **Groups**, `ungroupedCards`, 1-based `dayNumber`, calendar dates, `hasImage`, `scheduledDays`, absence of coordinate/camera noise).
  - Verify atomic batch `create_group` (with nested `subgroups` and `cards`) and `create_cards` rollback completely on any invalid child item.
  - Verify anti-overlap invariants: creating multiple empty top-level **Groups** and then populating them with many **Cards**, creating ungrouped root **Cards**, extracting items from **Groups** to root, and deleting top-level **Groups** all yield zero pairwise bounding-box intersections while leaving pre-existing user-placed root items at their exact original `(pos_x, pos_y)`.
  - Verify `get_card_image` returns valid MCP `ImageContent` matching the persisted asset, local file image attachment copies into `assets/<trip-id>/`, and remote `image_url` downloading against a local HTTP server succeeds for valid images and rejects HTML responses, non-HTTP schemes, and oversized payloads.
  - Verify **Schedule** semantic targeting (`day_number` + `section_name` case-insensitive matching and auto-creation, batch scheduling, moving, deleting) and `export_itinerary_html` writing valid self-contained HTML to disk without returning raw HTML in the tool response.
- **Core Vault Seam (`trip-planner-core` tests)**: Verify all existing **Vault** and **Itinerary** tests continue passing after workspace extraction, plus `PRAGMA data_version` incrementing across two independent connections to the same SQLite WAL **Vault** (and staying unchanged on same-connection writes).
- **Desktop Live-Refresh Seam (Frontend `VaultState` Vitest suite)**: Extend existing `VaultState` unit tests using the stub `FrontendServices` adapter to assert that an external `vault-changed` event reloads `trips`/`cards`/`groups`/`scheduleDays`, preserves camera/state, and defers reload during active drag/resize previews or inline editing until completion.
- **Upper Regression Seam (Existing Tauri & Frontend Suites)**: Run existing Rust tests and Vitest suites unchanged to guarantee zero regressions across the desktop app.

### Prior Art

- Existing Rust **Vault** tests using `tempfile::TempDir` and two-connection SQLite WAL concurrency tests establish the persistence test pattern.
- Existing `VaultState.test.ts` and `stubServices.ts` establish deterministic frontend state testing through the `FrontendServices` adapter.

## Out of Scope

- Bundling `trip-planner-mcp` as a macOS `.app` sidecar binary or adding an in-app MCP settings / "Copy MCP config" UI.
- MCP Resources (`trip://...`) and MCP Prompt templates (deferred beyond v1).
- Exposing `delete_trip` or raw pixel positioning/resizing/camera control via MCP.
- Social media (Instagram/TikTok) page scraping—remote image support is strictly direct image URL download, not HTML scraping.
- Automatic layout/re-tidying of user-positioned root **Groups** or ungrouped **Cards**.
- Persisting live DOM bounding-box measurements from Svelte into SQLite.

## Further Notes

- **ADR Alignment**: Preserves ADR-0001 (single user-visible **Vault** with one SQLite database in WAL mode) and ADR-0002 (custom Svelte DOM **Canvas**), and implements ADR-0003 (standalone `stdio` MCP binary with `PRAGMA data_version` live refresh) and ADR-0004 (coordinate-free MCP **Canvas** API with conservative Rust auto-placement).
- **Domain Glossary**: Uses all canonical terms from `GLOSSARY.md` (**Vault**, **Trip**, **Canvas**, **Group**, **Card**, **Schedule**, **Section**, **Schedule Entry**, **Itinerary**); no new domain glossary terms are required.
