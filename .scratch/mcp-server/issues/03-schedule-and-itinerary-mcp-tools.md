# 03: Schedule semantic targeting, batch entries, and file-based Itinerary export

**What to build:** Expose **Schedule** and **Itinerary** MCP tools so AI assistants can build and refine multi-day **Schedules** using either human-friendly `day_number` (1-based) + optional `section_name` (case-insensitive match with automatic creation of missing custom **Sections**) or direct `section_id`, batch-add linked and standalone **Schedule Entries** atomically, manage custom **Sections** and day order, and export self-contained **Itinerary** HTML files directly to disk.

**Blocked by:** 01: Extract core Vault crate and build stdio MCP scaffold with Trip tools

Status: resolved

- [x] `add_schedule_entries` atomically adds one or more **Card**-linked and/or standalone **Schedule Entries** in a single transaction, accepting either a direct `section_id` or semantic targeting (`day_number` 1-based + optional `section_name` defaulting to `All-Day`, matching existing **Sections** case-insensitively and auto-creating missing custom **Sections** on that day).
- [x] `update_schedule_entry`, `move_schedule_entry` (supporting target by `section_id` or `day_number` + `section_name` plus optional `target_index`), and `delete_schedule_entry` (preserving the linked **Card** on the **Canvas**) work over MCP `stdio`.
- [x] `create_section`, `rename_section`, `reorder_sections` (preserving `All-Day` first), `delete_section` (rescuing entries into `All-Day`), and `reorder_days` work over MCP `stdio` with clear validation errors on invalid targets or duplicates.
- [x] `export_itinerary_html` generates self-contained offline **Itinerary** HTML (with `include_backup_ideas` option) and writes it directly to a local file path (explicit `output_path` or sensible default filename under `~/Downloads`), returning the saved path and byte count rather than dumping raw base64 HTML into the tool result.
- [x] Automated MCP `stdio` tests verify single and atomic batch scheduling, case-insensitive **Section** matching and auto-creation, rollback on invalid batch items, moving/deleting entries, **Section**/day management, and on-disk **Itinerary** HTML export (confirming valid HTML on disk and concise metadata response).

## Answer

Implemented Schedule, Section/Day, and file-based Itinerary export tools in `trip-planner-core` and `trip-planner-mcp` (`add_schedule_entries`, `update_schedule_entry`, `move_schedule_entry`, `delete_schedule_entry`, `create_section`, `rename_section`, `reorder_sections`, `delete_section`, `reorder_days`, and `export_itinerary_html`) with atomic batching, semantic `day_number` + case-insensitive `section_name` targeting/auto-creation, and end-to-end `stdio` tests. Hardened `export_itinerary_html_to_file` to require `.html`/`.htm`, reject Vault paths and symlinks, and write atomically via temp file + rename.

## Comments

Implemented and merged into `feat/mcp-server` at `a4f4629`; review hardening merged at `4341eeb`.
