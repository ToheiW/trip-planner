# 04: MCP Category tools and Itinerary HTML/PDF Category badges

**What to build:** Bring Trip-scoped **Categories** to the standalone `trip-planner-mcp` `stdio` server and the offline HTML/PDF **Itinerary** exporter so AI assistants can manage and assign **Categories** directly and exported **Itineraries** display subtle, print-safe **Category** pills.

**Blocked by:** 01 (Trip Categories persistence, migration, Tauri commands, and VaultState foundation)

**Status:** resolved

- [x] `trip-planner-mcp` exposes `list_categories`, `create_category`, `update_category` (name/color), and `delete_category` (non-destructive reset of affected **Cards** to uncategorized) with clear validation errors on invalid colors, duplicate names, or unknown IDs.
- [x] `get_trip` returns top-level `categories` (`id`, `name`, `color`, `sortOrder`) and includes `categoryId` and resolved `categoryName` on every `SemanticCard` (nested inside **Groups** and in `ungroupedCards`).
- [x] `create_cards`, `create_group` (for nested card items), and `update_card` accept optional `category_id` (with `update_card` distinguishing omitted `category_id` = keep current vs. explicit `null` = clear **Category**), rejecting cross-**Trip** or unknown `category_id` values atomically.
- [x] MCP `SERVER_INSTRUCTIONS` and `docs/mcp.md` concisely document **Categories** and the new tools.
- [x] Exported HTML/PDF **Itineraries** render a subtle, readable, hue-tinted **Category** pill on linked **Schedule Entries** and optional unscheduled backup **Cards** when a **Category** is assigned, and omit the pill cleanly when uncategorized.
- [x] Automated end-to-end MCP `stdio` tests and Rust `itinerary` HTML export tests verify all **Category** tools, semantic reads, card assignment/clearing, error cases, and exported **Itinerary** pills.

## Comments

- Resolved on `feat/trip-categories-and-schedule-tabs` (`a58d1a1`; follow-up E2E coverage in `6f62bad`).
