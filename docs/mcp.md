# Trip Planner MCP Server (`trip-planner-mcp`)

`trip-planner-mcp` is a standalone Rust `stdio` [Model Context Protocol (MCP)](https://modelcontextprotocol.io) server for Trip Planner. It opens your local Trip Planner SQLite **Vault** directly, so MCP-compatible AI clients (Claude Desktop, Claude Code, Cursor, Antigravity) can inspect and collaborate on **Trips** whether the Trip Planner desktop app is open or closed.

When the desktop app *is* open side-by-side, it polls SQLite's `PRAGMA data_version` (~750 ms) to detect external commits from `trip-planner-mcp` and live-refresh the **Trips** list, active **Canvas**, and **Schedule** automatically—preserving your camera position and deferring reloads while you are dragging, resizing, or inline-editing.

## Build

Prerequisites: Rust toolchain (1.90 or newer).

From the repository root, compile the release binary (this builds only `trip-planner-core` and `trip-planner-mcp`—no Tauri or WebKit build is required):

```sh
cargo build --release -p trip-planner-mcp
```

The compiled binary is written to:

```text
target/release/trip-planner-mcp
```

Verify the binary runs cleanly:

```sh
./target/release/trip-planner-mcp --version
./target/release/trip-planner-mcp --help
```

> Tip: If you want a stable path independent of your checkout directory, copy or symlink `target/release/trip-planner-mcp` onto your `PATH` (for example `~/.local/bin/trip-planner-mcp`).

## Configuring the Vault Path

`trip-planner-mcp` resolves which **Vault** directory to open using the following precedence order:

1. **CLI flag** (highest priority): `--vault <path>` or `--vault=<path>`
2. **Environment variable**: `TRIP_PLANNER_VAULT_ROOT`
3. **Default**: `~/TripVault` (the same default **Vault** used by the Trip Planner desktop app)

Examples:

```sh
# Use the default ~/TripVault
./target/release/trip-planner-mcp

# Target a custom Vault via CLI flag
./target/release/trip-planner-mcp --vault /Users/<you>/WorkTripVault

# Target a custom Vault via environment variable
TRIP_PLANNER_VAULT_ROOT=/Users/<you>/WorkTripVault ./target/release/trip-planner-mcp
```

## MCP Client Setup

Replace `/absolute/path/to/trip_planner/target/release/trip-planner-mcp` with the absolute path to your built binary. Omit `args` and `env` to use the default `~/TripVault`, or set `--vault` / `TRIP_PLANNER_VAULT_ROOT` to target a different **Vault**.

### Claude Desktop

Add `trip-planner` to `mcpServers` in your Claude Desktop config file:

- **macOS**: `~/Library/Application Support/Claude/claude_desktop_config.json`
- **Windows**: `%APPDATA%\Claude\claude_desktop_config.json`

```json
{
  "mcpServers": {
    "trip-planner": {
      "command": "/absolute/path/to/trip_planner/target/release/trip-planner-mcp",
      "args": []
    }
  }
}
```

To use a custom **Vault**, pass `--vault` in `args` (or set `TRIP_PLANNER_VAULT_ROOT` in `env`):

```json
{
  "mcpServers": {
    "trip-planner": {
      "command": "/absolute/path/to/trip_planner/target/release/trip-planner-mcp",
      "args": ["--vault", "/Users/<you>/CustomTripVault"]
    }
  }
}
```

Restart Claude Desktop after saving the config.

### Claude Code

Add `trip-planner` to your project's `.mcp.json` or your user `~/.claude.json`:

```json
{
  "mcpServers": {
    "trip-planner": {
      "command": "/absolute/path/to/trip_planner/target/release/trip-planner-mcp",
      "args": [],
      "env": {
        "TRIP_PLANNER_VAULT_ROOT": "/Users/<you>/TripVault"
      }
    }
  }
}
```

Or register it from the CLI:

```sh
claude mcp add trip-planner -- /absolute/path/to/trip_planner/target/release/trip-planner-mcp
```

### Cursor

Add `trip-planner` to `~/.cursor/mcp.json` (global) or `.cursor/mcp.json` (project-scoped):

```json
{
  "mcpServers": {
    "trip-planner": {
      "command": "/absolute/path/to/trip_planner/target/release/trip-planner-mcp",
      "args": ["--vault", "/Users/<you>/TripVault"]
    }
  }
}
```

### Antigravity

Add `trip-planner` to your Antigravity MCP configuration (for example `~/.gemini/antigravity/mcp_config.json`):

```json
{
  "mcpServers": {
    "trip-planner": {
      "command": "/absolute/path/to/trip_planner/target/release/trip-planner-mcp",
      "args": [],
      "env": {
        "TRIP_PLANNER_VAULT_ROOT": "/Users/<you>/TripVault"
      }
    }
  }
}
```

## Available Tools

`trip-planner-mcp` advertises 28 tools with explicit MCP `annotations` (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`) plus concise `server_instructions` during MCP `initialize`.

### Confirmation Policy (MCP Tool Annotations)

To avoid repetitive approval prompts during normal trip planning, every tool declares `openWorldHint: false` and sets confirmation hints intentionally:

- **Read-only (`readOnlyHint: true`, `destructiveHint: false`)**: `list_trips`, `get_trip`, `list_categories`, `get_card_image`.
- **No confirmation needed (`readOnlyHint: false`, `destructiveHint: false`)**: all non-destructive edits and additions on an existing **Trip** (`update_trip`, `create_category`, `update_category`, `create_group`, `update_group`, `move_group`, `create_cards`, `update_card`, `move_card`, `attach_card_image`, `add_schedule_entries`, `update_schedule_entry`, `move_schedule_entry`, `create_section`, `rename_section`, `reorder_sections`, `reorder_days`, `export_itinerary_html`).
- **Confirmation required (`readOnlyHint: false`, `destructiveHint: true`)**: deletes (`delete_card`, `delete_group`, `delete_category`, `delete_schedule_entry`, `delete_section`) and adding a new **Trip** (`create_trip`).

### Trips

| Tool | Purpose |
| --- | --- |
| `list_trips` | List all **Trips** in the **Vault** (`id`, `title`, `startDate`, `dayCount`, `currency`, `budget`, `budgetFormatted`, timestamps; omits camera state). |
| `get_trip` | Read a full coordinate-free semantic snapshot: **Trip** metadata (with `currency` and optional `budget`), computed `budgetSummary` (overall **Schedule** total with priced/unpriced counts, **Budget** cap status & deltas, and per-**Category** breakdown), Trip-scoped **Categories**, nested **Groups**, ungrouped **Cards** (with `categoryId`, `categoryName`, `price`, `hasImage`, resolved `imagePath`, and `scheduledDays`), and ordered 1-based **Schedule** days with computed calendar dates, day `total`, **Sections** with `subtotal`, and **Schedule Entries** with effective `price`, `isPriceOverride`, and resolved `categoryId`/`categoryName`. |
| `create_trip` | Create a new **Trip** with `title`, optional ISO `start_date` (`YYYY-MM-DD`), optional `day_count` (defaults to `3`), optional 3-letter ISO `currency` (defaults to `CNY`), and optional major-unit `budget`. Automatically seeds default **Categories** (`Places to Go`, `Places to Eat`, `Places to Stay`) while leaving the **Canvas** empty. |
| `update_trip` | Update a **Trip**'s `title`, `start_date`, `day_count`, `currency` (relabels display without converting numbers), or `budget` (major-unit decimal number, or `null` to clear). Requires explicit `trim_mode` (`move_to_last_day_all_day` or `delete_entries`) when shortening days that have **Schedule Entries**. |

> **Safety note:** `delete_trip` is intentionally omitted from the MCP server so an AI prompt can never permanently delete an entire **Trip** and its saved photo folder.

### Categories

Every **Trip** owns a customizable list of named, color-coded **Categories** (pre-seeded with `Places to Go`, `Places to Eat`, and `Places to Stay`), using the 7 pastel color keys (`sky`, `mint`, `lavender`, `peach`, `rose`, `lemon`, `sand`). Each **Card** can optionally carry at most one **Category**, completely independent of **Groups**.

| Tool | Purpose |
| --- | --- |
| `list_categories` | List all **Categories** for a **Trip** in sort order (`id`, `name`, `color`, `sortOrder`). |
| `create_category` | Create a custom **Category** on a **Trip** with a unique non-empty `name` and optional pastel `color` (defaults to `sky`). |
| `update_category` | Update a **Category**'s `name` and/or pastel `color`. Omit fields to keep their current values. |
| `delete_category` | Non-destructively delete a **Category**, clearing affected **Cards** and standalone **Schedule Entries** back to uncategorized without deleting them. Returns `{ deletedCategoryId, clearedCardCount, clearedEntryCount }`. |

### Canvas Groups & Cards

| Tool | Purpose |
| --- | --- |
| `create_group` | Create a top-level (auto-placed) or nested (`parent_group_id`) **Group** with a pastel `color` (`sky`, `mint`, `lavender`, `peach`, `rose`, `lemon`, `sand`) and optional atomic `cards` (supporting `category_id` and `price_min`/`price_max`) and recursive `subgroups`. |
| `update_group` | Update a **Group**'s `title` and/or pastel `color`. |
| `move_group` | Move or reorder a **Group** into `target_parent_group_id` at `target_index`, or extract it to the **Canvas** root (`target_parent_group_id: null`) using overlap-safe auto-placement. |
| `delete_group` | Non-destructively delete a **Group**, promoting its child **Cards** and sub-**Groups** into the parent **Group** or onto the **Canvas** root in open space. |
| `create_cards` | Atomically create one or more **Cards** inside a target `group_id` or in a tidy non-overlapping grid on the **Canvas** root. Each **Card** supports `title`, `notes`, `source_url`, optional `category_id`, optional major-unit `price_min`/`price_max`, `image_fit` (`fill` or `fit`), and optional `image_path` or `image_url`. |
| `update_card` | Update a **Card**'s `title`, `notes`, `source_url`, `category_id`, `price_min`/`price_max`, and/or `image_fit` (`fill` or `fit`). Omit fields to keep current values; pass `null` to clear `title`, `notes`, `source_url`, `category_id`, or `price_min` (clears **Price**). |
| `move_card` | Move or reorder a **Card** into `target_group_id` at `target_index`, or extract it to the **Canvas** root (`target_group_id: null`) using overlap-safe auto-placement. |
| `delete_card` | Delete a **Card** from the **Canvas**. Requires `mode` (`delete_entries` or `detach_entries`) whenever the **Card** is linked to **Schedule Entries**. |

### Card Images

| Tool | Purpose |
| --- | --- |
| `get_card_image` | Return a **Card**'s saved **Vault** image as MCP `image` content (base64 + verified MIME type) for on-demand multimodal inspection of pasted screenshots. |
| `attach_card_image` | Attach or replace a **Card**'s image from either a local `image_path` or a direct `http://`/`https://` `image_url` (mutually exclusive), with optional `image_fit` (`fill` or `fit`). Replaced orphaned assets are cleaned up automatically. |

Remote image downloads (on `attach_card_image`, `create_cards`, and `create_group`) enforce:
- `http://` and `https://` schemes only (including every redirect hop, up to 5 redirects)
- 15-second total request timeout and 15 MiB streaming download cap
- Real image-format detection and decode validation (PNG, JPEG, WebP, GIF, BMP, TIFF), rejecting HTML error/login pages or corrupt payloads without modifying the **Vault**

### Schedule, Sections, Days & Itinerary

| Tool | Purpose |
| --- | --- |
| `add_schedule_entries` | Atomically create one or more **Card**-linked (`card_id`) or standalone (`title`) **Schedule Entries**. Target each entry by direct `section_id` or semantically by `trip_id` + 1-based `day_number` + optional `section_name` (defaults to `All-Day`, matches existing **Sections** case-insensitively, and auto-creates missing custom **Sections**). Supports optional major-unit `price_min`/`price_max` (standalone **Price** or linked **Price** override) and optional `category_id` (standalone entries only). |
| `update_schedule_entry` | Update a **Schedule Entry**'s `title` (standalone entries only), `notes`, `price_min`/`price_max` (pass `price_min: null` to clear standalone **Price** or reset a linked entry override back to inherit), and/or `category_id` (standalone entries only; `null` clears). |
| `move_schedule_entry` | Move or reorder a **Schedule Entry** by `section_id` or `day_number` + optional `section_name` (with optional `target_index`). |
| `delete_schedule_entry` | Remove a **Schedule Entry** without deleting any linked **Card**. |
| `create_section` | Create a custom **Section** on a day (by `day_id` or `trip_id` + `day_number`). |
| `rename_section` | Rename a custom **Section** (the default `All-Day` **Section** cannot be renamed). |
| `reorder_sections` | Reorder all **Sections** on a day, keeping `All-Day` first. |
| `delete_section` | Delete a custom **Section** and rescue all of its **Schedule Entries** into that day's `All-Day` **Section**. |
| `reorder_days` | Atomically reorder all days of a **Trip**. |
| `export_itinerary_html` | Generate a self-contained offline HTML **Itinerary** (optionally including unscheduled **Cards** with `include_backup_ideas: true` and/or **Prices**, subtotals, and **Budget** summary with `include_budget: true`) and write it directly to `output_path` (defaulting to `~/Downloads/<trip-slug>-itinerary.html`). Returns `{ path, bytesWritten, tripId, includeBackupIdeas, includeBudget }` instead of dumping raw HTML into context. |

### Budgeting & Price Semantics

- **Major-unit decimal inputs:** `budget`, `price_min`, and `price_max` accept non-negative JSON decimal numbers in major currency units with up to 2 decimal places (e.g. `5000`, `480`, `12.5`). Supplying `price_min` alone sets an exact **Price** (`min == max`), `0` sets `Free`, and passing `null` on update tools clears the **Budget** or **Price**.
- **Inheritance & overrides:** Linked **Schedule Entries** inherit their **Card**'s **Category** and **Price** unless overridden with an entry-level **Price** (`isPriceOverride: true`). Passing `price_min: null` to `update_schedule_entry` resets a linked entry back to inheriting its **Card**'s **Price**.
- **Rollups in `get_trip`:** `budgetSummary` reports the overall **Schedule** `total` (`min`, `max`, `formatted`, `pricedCount`, `unpricedCount`), optional **Budget** `status` (`within`, `straddling`, or `over` with remaining/overage deltas), and per-**Category** `categories` (including `Uncategorized` when present). Each day includes `total` and each **Section** includes `subtotal` (omitting monetary bounds as `null` when `pricedCount == 0`).

## Coordinate-Free Canvas & Anti-Overlap Behavior

All MCP tools intentionally omit raw pixel coordinates (`pos_x`, `pos_y`), pixel dimensions (`width`, `image_height`, `wrap_width`), and camera parameters:

- **Auto-layout inside Groups:** Creating **Cards** and nested sub-**Groups** inside a **Group** lets the desktop app's CSS flex layout arrange them automatically with zero collisions.
- **Reserved top-level Group width:** When MCP places a new top-level **Group** on the **Canvas**, the Rust layout engine reserves its full default wrap width (`600px`) horizontally and arranges sibling **Groups** side-by-side (`64px` horizontal gap, wrapping to a new horizontal band `80px` below the tallest item once a row fills). Empty **Groups** populated later expand downward without colliding horizontally into neighbors.
- **Conservative footprint estimation:** Before placing any new root **Group**, ungrouped root **Card**, or item promoted to root by `move_card`, `move_group`, or `delete_group`, the server computes conservative bounding boxes for every existing root item (accounting for images, wrapped titles/notes, links, footers, and recursive flex-wrapped **Group** children) and chooses verified open **Canvas** space with zero rectangle overlap.
- **Free-form layout preservation:** MCP operations never reposition pre-existing user-placed root **Groups** or ungrouped **Cards**, and never modify a **Trip**'s saved **Canvas** camera. You keep full free-form drag and resize control in the desktop app.
