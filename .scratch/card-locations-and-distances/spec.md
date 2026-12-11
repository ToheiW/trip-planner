# Card Locations, Relative Canvas Distances & Schedule Travel Legs

Status: resolved

## Problem Statement

A traveler using Trip Planner collects candidate hotels, restaurants, sights, and logistics on a **Canvas** and sequences them into a multi-day **Schedule**. Today, the app has no geographic awareness:

- Travelers cannot attach a real **Location** to a **Card** or standalone **Schedule Entry**, forcing them to bounce back and forth between Trip Planner and an external maps app to check where places actually are.
- When comparing options on the **Canvas**—such as checking how far candidate restaurants or attractions are from a shortlisted hotel—there is no quick way to anchor on one **Card** and see relative distances and travel times across all other **Cards**.
- When arranging a **Schedule**, travelers cannot tell whether consecutive stops in a day are a 5-minute walk apart or a 90-minute cross-city commute, nor can they see how much total travel time a day requires.
- Paid cloud mapping APIs require billing keys and quotas that conflict with a local-first desktop app with a strict zero-paid-API requirement.

## Solution

Add mappable **Locations**, macOS-native **MapKit** search and routing (zero paid APIs, zero API keys), live relative distance badges on the **Canvas**, and per-day **Travel Legs** across the **Schedule**, exported **Itineraries**, and `trip-planner-mcp`:

- **Mappable `Locations` Ready for a Future Map Lightbox**: Every **Location** stores a display name, optional formatted address, and required `(latitude, longitude)` coordinates—entered via native macOS MapKit place search (biased toward existing **Trip** **Locations** when present) or pasted `lat, lng` coordinates (including Apple/Google Maps links). **Locations** attach optionally to **Cards** and standalone **Schedule Entries**; linked **Schedule Entries** inherit their **Card**'s **Location** directly with no override, and detaching a **Card** preserves its **Location** onto the resulting standalone **Schedule Entry**.
- **Free macOS-Native MapKit Routing with SQLite Cache & Instant Fallback**: Power Driving, Transit, and Walking route queries with native macOS **MapKit** (`MKLocalSearch` and `MKDirections`), caching successful directed `(origin, destination, mode)` route responses in SQLite and showing instant straight-line (Haversine) distance estimates while loading, offline, or when a route is unavailable.
- **`Trip` Travel Defaults & Units**: Every **Trip** stores a default travel mode (**Driving**, **Transit**, or **Walking**—defaulting to **Driving**) and a distance unit (**metric `km`/`m`** default, switchable to **imperial `mi`/`ft`**).
- **Automatic `Canvas` Relative Distances**: Selecting any located **Card** on the **Canvas** automatically turns it into the distance anchor, showing relative distance and travel-time badges on all other located **Cards** (instant from SQLite cache or straight-line fallback, upgraded progressively via a throttled, viewport-prioritized MapKit queue) and clearing them when selection clears.
- **Per-Day `Schedule` `Travel Legs` & Daily Rollups**: Consecutive located **Schedule Entries** within each **Day** (flowing top-to-bottom across `All-Day` and custom **Sections**, skipping unlocated entries, resetting on each new **Day**) display clickable **Travel Leg** connectors with one-click per-leg travel mode overrides, plus a daily travel time + distance summary in each **Day** header.
- **Automatic `Itinerary` Export & MCP Parity**: Exported HTML/PDF **Itineraries** automatically include **Locations** (with clickable Apple Maps links) and **Travel Legs** (cached routes with straight-line fallback) whenever present, and `trip-planner-mcp` exposes **Location** fields, **Trip** travel defaults, per-leg overrides, computed **Travel Legs** in `get_trip`, and a shared macOS MapKit `search_locations` tool.

Visual design, typography, spacing, icons, and interaction states are documented in the companion design brief (`design-brief.md` in this feature folder). Core architectural trade-offs are recorded in ADR-0007.

## User Stories

### Trip Travel Defaults & Distance Units

1. As a traveler creating a new **Trip**, I want its default travel mode to be **Driving** and its distance unit to be **metric (`km`/`m`)**, so that distances work out of the box without extra configuration.
2. As a traveler creating or editing a **Trip**, I want to change the **Trip**'s default travel mode (**Driving**, **Transit**, or **Walking**) and distance unit (**km** or **mi**), so that urban walking/transit trips and US road trips match how I travel.
3. As a traveler opening an existing **Trip** after upgrading, I want the schema migration to default its travel mode to **Driving** and distance unit to **metric (`km`)** without altering any existing **Cards**, **Groups**, or **Schedule Entries**.
4. As a traveler switching a **Trip**'s distance unit between metric and imperial, I want all **Canvas** badges, **Schedule** **Travel Legs**, daily summaries, and exported **Itineraries** to reformat immediately without re-querying MapKit.

### Attaching, Searching & Managing Locations

5. As a traveler on the **Canvas**, I want to search for a place by name or address using free native macOS MapKit autocomplete directly from a **Card**'s inline **Location** popover or full edit form, so that I can attach a real **Location** in seconds without paid API keys.
6. As a traveler planning a **Trip** in another city or country, I want place search results to bias toward the bounding region of **Locations** already in my **Trip** (while still finding places elsewhere when I type another city), so that ambiguous queries like "Central Station" or "Hilton" surface relevant results first.
7. As a traveler who already has coordinates or a map link copied from Apple Maps or Google Maps (or who is currently offline), I want to paste `lat, lng` coordinates (or a map URL containing coordinates) with a custom display label, so that I can still save an exact mappable **Location**.
8. As a traveler pasting a photo onto the **Canvas** without typing a title yet, I want selecting a **Location** on that untitled **Card** to automatically fill the **Card**'s title with the **Location**'s name, so that I don't have to type the place name twice.
9. As a traveler, I want to edit a **Location**'s display name or clear a **Card**'s **Location** at any time, and I want invalid coordinates (outside `[-90, 90]` latitude or `[-180, 180]` longitude, non-finite numbers, or empty display names) rejected with a clear validation error.
10. As a traveler, I want to click "Open in Maps" on any located **Card** or **Schedule Entry**, so that it opens that coordinate and label in Apple Maps on macOS.
11. As a traveler adding or editing a standalone **Schedule Entry** (such as an airport arrival or train station), I want to attach, edit, or clear an optional **Location** using the same MapKit search / coordinate input, so that standalone logistics participate in **Schedule** **Travel Legs**.
12. As a traveler scheduling a linked **Card** across multiple days or **Sections**, I want every linked **Schedule Entry** to automatically inherit its **Card**'s **Location** (with no per-entry override), so that updating a **Card**'s **Location** updates every linked placement and keeps a 1:1 mapping ready for a future map lightbox.
13. As a traveler deleting a scheduled **Card** with `DetachEntries`, I want the resulting standalone **Schedule Entry** to inherit and preserve the **Card**'s **Location**, so that detaching a **Card** does not break my **Schedule**'s **Travel Legs**.

### Canvas Relative Distance View

14. As a traveler on the **Canvas**, I want clicking/selecting any located **Card** to automatically highlight it as the origin anchor and show relative distance badges on every other located **Card**, so that I can visually compare how close candidate hotels, restaurants, and sights are to each other.
15. As a traveler selecting a located **Card** on the **Canvas**, I want relative distances to appear instantaneously (from the local SQLite route cache or straight-line Haversine estimate) and upgrade smoothly in place to MapKit travel time + route distance without layout jitter.
16. As a traveler panning or zooming a large **Canvas** with many located **Cards**, I want MapKit route lookups to prioritize **Cards** visible in the viewport with bounded concurrency and request debouncing, so that dragging or rapid clicking never spams or triggers Apple throttling.
17. As a traveler switching the active travel mode (**Driving** / **Transit** / **Walking**) from the **Canvas** toolbar, I want the **Trip**'s default travel mode to update and all relative distance badges on the **Canvas** to immediately reflect the selected mode.
18. As a traveler selecting a **Card** without a **Location** (or clearing selection by clicking empty **Canvas** or pressing `Escape`), I want relative distance badges to stay hidden so normal canvas editing stays uncluttered.
19. As a traveler viewing **Cards** without **Locations** alongside located **Cards**, I want unlocated **Cards** to simply omit distance badges rather than showing error text.
20. As a traveler filtering the **Canvas** by **Category** (e.g., filtering `Places to Eat`) and clicking a dimmed hotel **Card** (`Places to Stay`), I want the hotel to act as the anchor so every matching restaurant shows its distance from that hotel.
21. As a traveler comparing two **Cards** at essentially the same spot (`< 50 m` apart), I want the badge to display `Same spot` immediately without wasting a MapKit request.

### Schedule Travel Legs & Daily Summaries

22. As a traveler on the **Schedule** board, I want each located **Schedule Entry** after another located entry in the same **Day** to display a **Travel Leg** connector showing travel mode, duration, and distance from the previous located stop.
23. As a traveler organizing a **Day** across `All-Day` and custom **Sections** (`Morning`, `Afternoon`, `Evening`), I want **Travel Legs** to chain continuously top-to-bottom across **Sections** within the same **Day**, so that moving from the last stop in `Morning` to the first stop in `Afternoon` shows the travel time between them.
24. As a traveler inserting non-locational notes (such as "Rest" or "Buy tickets") between located stops, I want **Travel Legs** to skip over unlocated entries and calculate distance from the most recent located entry before them, so notes never break the chain.
25. As a traveler planning a multi-day **Trip**, I want **Travel Legs** to reset at the start of each new **Day**, so that Day 2's first stop does not falsely calculate travel from Day 1's late-night dinner.
26. As a traveler mixing travel modes within a single day (e.g., driving from the airport to the hotel, then walking between downtown sights), I want to click any **Travel Leg** connector and override that leg's travel mode (**Driving**, **Transit**, or **Walking**, or reset to **Trip** default), stored on the arriving **Schedule Entry**.
27. As a traveler dragging or reordering **Schedule Entries** within a day or across days, I want affected **Travel Legs** and daily totals to recompute automatically based on the new sequence.
28. As a traveler scanning a multi-day **Schedule**, I want each **Day** header with at least one **Travel Leg** to display a compact daily travel time + distance summary (distinguishing when any leg is a straight-line estimate), omitted cleanly on days with zero legs.
29. As a traveler browsing the collapsible **Cards** tray on the **Schedule** tab, I want located **Cards** to display their **Location** name alongside **Category** and **Price**, so that I know where each candidate is before scheduling it.

### Offline Resilience, Itinerary Export & MCP Server

30. As a traveler working offline or planning in an area where MapKit cannot compute a route (such as transit in a rural town or driving across an ocean), I want every badge and **Travel Leg** to fall back gracefully to a clearly marked straight-line estimate (`~X km`) without error banners or permanently caching transient offline failures.
31. As a traveler exporting an HTML or PDF **Itinerary**, I want every located stop to automatically include its **Location** name/address with a clickable Apple Maps link, and every **Day** to include its **Travel Legs** (using cached SQLite route results with straight-line fallback) and daily travel summary.
32. As a traveler collaborating with an AI assistant over `trip-planner-mcp`, I want the assistant to search verified places via a MapKit-backed `search_locations` tool, read and write **Locations** on **Cards** and standalone **Schedule Entries**, read and write **Trip** travel defaults and per-leg **Schedule Entry** mode overrides, and inspect computed **Travel Legs** in `get_trip`.

## Implementation Decisions

- **SQLite Schema & Migration**:
  - Add a new numbered migration (`0007_locations_and_routes.sql`) extending `trips` with `default_travel_mode` (`TEXT NOT NULL DEFAULT 'driving'`, constrained to `'driving' | 'transit' | 'walking'`) and `distance_unit` (`TEXT NOT NULL DEFAULT 'km'`, constrained to `'km' | 'mi'`).
  - Extend both `cards` and `schedule_entries` with paired location columns: `location_name` (`TEXT`), `location_address` (`TEXT`), `location_lat` (`REAL`), `location_lng` (`REAL`), enforced by a check constraint requiring either all core fields (`location_name`, `location_lat`, `location_lng`) to be non-null with valid finite WGS-84 bounds (`-90 <= lat <= 90`, `-180 <= lng <= 180`) or all four columns to be `NULL` (so coordinate-less text locations are impossible at both domain and schema layers).
  - Add nullable `travel_mode_override` (`TEXT`, constrained to `'driving' | 'transit' | 'walking'`) to `schedule_entries` representing the travel mode for the incoming **Travel Leg** arriving at that entry.
  - Add a `route_cache` table keyed by quantized directed coordinates (`origin_lat_e5`, `origin_lng_e5`, `dest_lat_e5`, `dest_lng_e5` as integers scaled by `100_000` ≈ 1.1 m precision) plus `travel_mode`, storing `distance_meters` (`INTEGER NOT NULL`), `duration_seconds` (`INTEGER NOT NULL`), and `fetched_at` (`TEXT NOT NULL`). Only successful MapKit route results are persisted; transient network/throttling errors are never cached in SQLite.
- **Shared Core & macOS MapKit Bridge**:
  - Define a `MapProvider` trait in the shared Rust core exposing place search (query + optional region bias bounding box/center) and single-pair route calculation (`origin`, `destination`, `travel_mode` → `distance_meters`, `duration_seconds`).
  - Implement a `#[cfg(target_os = "macos")]` native Objective-C bridge compiled via `cc` in the core crate's build script and linked against `MapKit`, `CoreLocation`, and `Foundation`. Use `MKLocalSearch` for place search and `MKDirections` (`calculateETAWithCompletionHandler:`, with `calculateDirectionsWithCompletionHandler:` fallback when needed and a daytime departure date hint for `.transit` so late-night planning doesn't fail timetable lookups). Handle both calling contexts safely: when called on the main thread (headless `trip-planner-mcp`), pump `CFRunLoopRunInMode` until completion or timeout; when called on a background thread (Tauri async command), wait on a `dispatch_semaphore_t` with timeout while the app's main run loop delivers completion callbacks.
  - Provide a clean non-macOS / test stub implementation behind `MapProvider` so pure-Rust tests, Linux builds, and frontend Vitest suites never touch Apple servers.
- **Core Vault & Pure Domain Logic**:
  - Expose read/write support for `defaultTravelMode`, `distanceUnit`, `location` (on **Cards** and standalone **Schedule Entries**; rejecting explicit `location` writes on linked **Schedule Entries**), dedicated quick-update commands for **Card** **Location** and **Schedule Entry** `travelModeOverride`, and automatic **Location** preservation during `DetachEntries`.
  - Implement pure Haversine straight-line calculation (`< 50 m` short-circuiting to same-spot `0 m` / `0 s`), **Schedule** **Travel Leg** chaining (top-to-bottom within each **Day** across all **Sections** including `All-Day`, skipping unlocated entries, resetting per **Day**), and daily travel rollups in both the shared Rust core (for `get_trip` and **Itinerary** export) and a mirrored TypeScript domain module (for instantaneous reactive UI updates).
  - Add a SQLite-backed route resolution service method (`resolve_route` / batch `get_cached_routes`) that checks same-spot first, then `route_cache`, and on cache miss invokes `MapProvider::calculate_route`, persisting successful results to `route_cache` and returning a typed fallback result on unavailable/offline errors.
- **Tauri IPC, Frontend Adapter & Request Queue**:
  - Add Tauri commands for `search_locations`, `resolve_route`, `get_cached_routes`, `update_card_location`, and `update_schedule_entry_travel_mode`, plus extending existing `create_trip`, `update_trip`, `create_card`, `update_card`, `create_standalone_entry`, and `update_schedule_entry` payloads.
  - Extend the frontend platform services seam with a `MapOperations` interface (`searchLocations`, `resolveRoute`, `getCachedRoutes`) implemented by the live Tauri adapter and deterministic `stubServices`.
  - Manage route resolution centrally in `VaultState`: on Trip load, hydrate all cached routes for that Trip's located pairs from SQLite; expose a reactive route lookup map keyed by quantized directed `(origin, dest, mode)`; run a bounded-concurrency (max 2 in-flight), viewport-prioritized queue with short selection debounce (skipping active drags) and an in-memory session negative cache for unroutable pairs so Apple MapKit is never flooded.
- **UI & Live-Refresh Safety**:
  - Follow `design-brief.md` strictly: authored 1.6px stroke SVGs only (no emoji), `tabular-nums`, portaled `LocationPopover`, shared `LocationSearchInput` (with coordinate & map-URL paste detection and Trip region biasing), `CanvasToolbar` travel mode switcher + anchor chip, `CardItem` location pill + relative-distance badge, `ScheduleBoard` inline **Travel Leg** connectors + one-click mode popover + daily travel header summary, and `VaultState.setInlineEditing(...)` registration whenever location popovers/forms are open.
- **Itinerary Export & MCP Server**:
  - Update the HTML/PDF **Itinerary** renderer to automatically render each located entry's **Location** name/address with a clickable `https://maps.apple.com/?ll=<lat>,<lng>&q=<encoded-name>` link, plus **Travel Leg** connectors between consecutive located entries per day (using `route_cache` when present, Haversine straight-line fallback otherwise) and a daily travel summary.
  - Extend `trip-planner-mcp` tools (`create_trip`, `update_trip`, `get_trip`, `create_card`, `update_card`, `create_card_batch`, `create_schedule_entry`, `update_schedule_entry`) with location, travel-mode, and distance-unit fields, include computed **Travel Legs** and daily travel totals in `get_trip`, and add a `search_locations` MCP tool backed by `MapProvider` (with injectable stub in MCP tests).

## Testing Decisions

- **Testing Philosophy**: Test observable external behavior through the highest seams—SQLite persistence/migrations and `VaultService` + `Itinerary` + `MapProvider` stub in Rust, MCP JSON-RPC protocol in `trip-planner-mcp`, and full Svelte component / `VaultState` + `stubServices` user workflows in Vitest—rather than asserting on private helper internals or CSS class names.
- **Primary Testing Seams**:
  1. **Rust Core (`trip-planner-core`)**: Migration upgrade test from v6 to v7, Location validation & `DetachEntries` preservation, Haversine + **Travel Leg** chaining & daily rollups (across `All-Day` + custom **Sections**, unlocated skipping, day reset, per-leg overrides, same-spot), `route_cache` hit/miss/no-error-caching behavior with a deterministic fake `MapProvider`, and **Itinerary** HTML output assertions for Apple Maps links and **Travel Legs**.
  2. **MCP Server (`trip-planner-mcp`)**: JSON-RPC integration tests covering `search_locations` (via stub `MapProvider`), setting/updating/clearing **Locations** on **Cards** and standalone **Schedule Entries**, rejecting **Location** on linked entries, **Trip** travel mode/unit settings, per-leg overrides, and `get_trip` **Travel Leg** output.
  3. **Frontend Domain & State (`Vitest`)**: Pure unit tests for coordinate/URL parsing, distance & duration formatting (metric/imperial, `< 50 m` same-spot, rounded thresholds), Haversine math, **Travel Leg** chaining, and `VaultState` route-cache hydration, queue deduplication, negative caching, and live-refresh safety.
  4. **Frontend UI & End-to-End Integration (`Vitest` + Testing Library)**: Component and full-app tests covering Trip settings (mode/unit), `Canvas` **Location** search/paste/auto-title + selecting a **Card** to display/update/clear relative distance badges across mode switches and **Category** filters, `Schedule` **Travel Leg** connectors + per-leg overrides + drag/reorder recomputation + daily travel totals, and cross-tab round-trips.
- **Prior Art**: Follows the exact test architecture established in the budgeting and categories suites (core vault tests, MCP integration tests, `Canvas.test.ts`, `ScheduleBoard.test.ts`, `App.test.ts`, `VaultState.test.ts`, and `EndToEndIntegration.test.ts`).

## Out of Scope

- Rendering an interactive map lightbox or embedded map tiles (explicitly deferred to a future feature; this spec guarantees the coordinate data model and affordances are ready for it).
- Turn-by-turn route polylines, step-by-step navigation instructions, or live real-time traffic alerts.
- Time-of-day departure scheduling per **Schedule Entry** (Transit routing uses a representative daytime departure hint rather than user-specified clock times).
- Non-macOS native routing backends (non-macOS platforms compile cleanly and degrade to coordinate paste + straight-line Haversine estimates).

## Further Notes

- Native macOS MapKit (`MKDirections`) inside mainland China uses AutoNavi (AMap) data when on a mainland network; when querying mainland China routes from outside China, Apple may return directions-unavailable, in which case the straight-line fallback keeps the UI functional and clean without errors.
- Quantizing route cache keys to `1e-5` degrees (~1.1 m) prevents floating-point cache misses while ensuring moving a **Location** to a different building invalidates the old leg naturally.
