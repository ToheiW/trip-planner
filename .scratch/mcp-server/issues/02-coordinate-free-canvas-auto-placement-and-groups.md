# 02: Coordinate-free Canvas auto-placement and Group/Card MCP tools

**What to build:** Implement conservative Rust footprint estimation and overlap-free auto-placement for top-level **Canvas** items—reserving full `wrap_width` (or `600px` default CSS max-width) for top-level **Groups** and never silently moving existing root items or the camera—and expose coordinate-free **Group** and **Card** MCP tools including atomic batch creation, updates, moves/reordering, and safe deletes.

**Blocked by:** 01: Extract core Vault crate and build stdio MCP scaffold with Trip tools

Status: resolved

- [x] A deterministic Rust footprint and placement engine in `trip-planner-core` estimates conservative bounding boxes for root **Cards** (accounting for width, optional image height, title/notes text wrapping, source URL, and chrome) and root **Groups** (reserving full `wrap_width` or `600px` default max-width horizontally and simulating recursive flex-wrap height).
- [x] Auto-placement puts newly created top-level **Groups** and ungrouped root **Cards** in open **Canvas** space (starting near `(80, 80)` on an empty **Canvas**, placing new top-level **Groups** horizontally side-by-side with generous margin and wrapping cleanly below existing content once a row grows wide) with zero pairwise bounding-box intersection against any existing root item.
- [x] No MCP **Canvas** tool accepts raw `(pos_x, pos_y)` coordinates or pixel dimensions (`width`, `image_height`, `wrap_width`), and no MCP operation ever silently changes the position of any pre-existing root **Group** or ungrouped **Card** or mutates the **Trip** camera.
- [x] `create_group` supports top-level or nested creation, pastel `color` (`sky`, `mint`, `lavender`, `peach`, `rose`, `lemon`, `sand`), and optional atomic creation of initial `cards` and recursive `subgroups` in a single SQLite transaction (rolling back completely on any validation failure and returning all created IDs).
- [x] `create_cards` atomically creates one or more **Cards** directly inside an existing `group_id` or auto-placed as a non-overlapping cluster at the **Canvas** root, supporting `title`, `notes`, `source_url`, and `image_fit` (`fill` or `fit`).
- [x] `update_group` (`title`, `color`), `update_card` (`title`, `notes`, `source_url`, `image_fit`), `move_group` (reparent/reorder with cycle prevention and auto-placed root extraction), and `move_card` (reparent/reorder and auto-placed root extraction) work cleanly over MCP `stdio`.
- [x] `delete_card` requires explicit `delete_entries` or `detach_entries` mode whenever linked to **Schedule Entries**, and `delete_group` preserves all child **Cards**/**Groups**—promoting children of a deleted top-level **Group** onto the root **Canvas** using overlap-safe auto-placement.
- [x] Automated MCP `stdio` and geometry tests prove zero overlap across sequential empty-**Group** creation followed by heavy **Card** population, ungrouped **Card** batches, root extraction, and top-level **Group** deletion, while proving pre-existing user-placed root items stay at their exact original coordinates.

## Answer

Added deterministic conservative Canvas footprint estimation and overlap-free auto-placement in `trip_planner_core::vault::layout`, atomic auto-placed `VaultService` Canvas operations, and all 8 coordinate-free MCP Canvas tools (`create_group`, `update_group`, `move_group`, `delete_group`, `create_cards`, `update_card`, `move_card`, `delete_card`) with full geometry and MCP `stdio` tests. Hardened with `subgroups` JSON Schema `items`, pre-download scalar/ID/batch-cap validation, and multi-row wrapping for promoted root Cards on top-level Group deletion.

## Comments

Implemented and merged into `feat/mcp-server` at `44b28d0`; review hardening merged at `4341eeb`.
