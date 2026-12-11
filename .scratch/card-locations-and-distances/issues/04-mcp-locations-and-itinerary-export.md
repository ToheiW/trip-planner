# 04: MCP server Locations, search_locations, and Itinerary export

**What to build:** Bring `trip-planner-mcp` to full parity for **Locations**, **Trip** travel defaults, per-leg overrides, computed **Travel Legs** in `get_trip`, and a shared macOS MapKit `search_locations` tool, and update the HTML/PDF **Itinerary** exporter to automatically include **Locations** (with Apple Maps links), **Travel Legs**, and daily travel summaries whenever present.

**Blocked by:** 01: Locations, macOS MapKit bridge, route cache, Tauri IPC, and VaultState foundation

**Status:** resolved

- [x] Exported HTML/PDF **Itineraries** automatically render each located stop's **Location** name and optional address with a clickable `https://maps.apple.com/?ll=<lat>,<lng>&q=<encoded-name>` link (for both scheduled entries and optional unscheduled backup **Cards** when included).
- [x] Exported HTML/PDF **Itineraries** automatically render per-day **Travel Leg** connectors (top-to-bottom within each day across `All-Day` and custom **Sections**, skipping unlocated entries, resetting per day) using cached SQLite route results when present and straight-line Haversine estimates otherwise, plus a daily travel summary in each day header, respecting the **Trip**'s `distanceUnit`.
- [x] `trip-planner-mcp` exposes `default_travel_mode` and `distance_unit` on `create_trip` / `update_trip` / `get_trip`; exposes `location` (`name`, `address`, `latitude`, `longitude` or explicit `null` to clear) on **Card** and standalone **Schedule Entry** tools (rejecting `location` on linked entries); and exposes `travel_mode_override` on **Schedule Entry** tools.
- [x] `get_trip` returns computed per-day **Travel Legs** and daily travel rollups (using cached SQLite routes + straight-line fallback) alongside each entry's effective **Location** and `travelModeOverride`.
- [x] `trip-planner-mcp` exposes a `search_locations` tool (query + optional `trip_id` for automatic region bias toward existing **Trip** **Locations**, or explicit region hint) backed by the shared `MapProvider` (native macOS MapKit in production, injectable stub in tests), and updates `SERVER_INSTRUCTIONS` accordingly.
- [x] Automated Rust tests in `trip-planner-core` (itinerary export HTML snapshots/assertions) and `trip-planner-mcp` (new locations MCP test suite with stub `MapProvider`) pass cleanly.
