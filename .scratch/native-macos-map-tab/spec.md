# Native macOS Map Tab & Cached Day Route Polylines

Status: ready-for-agent

## Problem Statement

A traveler using Trip Planner already attaches **Locations** to **Cards** and standalone **Schedule Entries** and checks point-to-point **Travel Legs** on the **Canvas** and **Schedule**. However, numbers alone do not replace seeing geography spatially:

- Travelers cannot view all of a **Trip**'s **Locations** together on a single interactive map to understand neighborhood clusters, spot geographic outliers, or see which unscheduled **Canvas** **Cards** sit near a planned **Day**'s stops.
- When verifying a **Day**'s **Schedule**, travelers cannot visually trace the stop sequence and road/walking route on a map to catch awkward zig-zagging or backtracking.
- Web-based free map tile services (such as OpenFreeMap or OpenStreetMap) are blocked behind China's Great Firewall without a VPN, have sparse mainland China detail, and use WGS-84 coordinates that misalign by 100–700 meters against the GCJ-02 coordinates Apple's `MKLocalSearch` returns inside mainland China—while Apple's web MapKit JS SDK requires a paid \$99/year developer membership.

## Solution

Add **Map** as a 3rd peer workspace tab (`Canvas | Schedule | Map`) powered by Apple's free native macOS `MKMapView` embedded alongside warm-editorial Svelte controls, backed by cached Driving/Walking route polylines in SQLite:

- **Free, China-Ready Interactive Apple Maps**: Embed a native macOS `MKMapView` subview inside the desktop window aligned to a dedicated non-overlapping rectangle beside Svelte chrome. Native MapKit requires zero API keys and no paid developer account, works inside mainland China without a VPN via Apple's AutoNavi (AMap) partnership, and matches the exact coordinate system returned by `MKLocalSearch` and `MKDirections`.
- **All Trip Locations Highlighted at a Glance**: Plot every located **Card** (deduplicated across multi-day links in `All` view, with distinct visual styling for scheduled vs. unscheduled **Cards**) and every standalone located **Schedule Entry**. Color markers by **Category**, show adaptive always-visible labels, cluster tightly overlapping markers when zoomed out, and switch to bold numbered stop badges (`1, 2, 3…`) in single-Day views.
- **Non-Overlapping Svelte Controls & Two-Mode Side Panel**: Pair the `MKMapView` rectangle with a top control bar (Scope/Day selector, **Category** filter chips, `Routes` toggle, `Standard`/`Satellite`/`Hybrid` map style toggle, `Fit All`) and a collapsible left panel that swaps cleanly between a scrollable **Location** / chronological **Day** stop list and a rich selected-item inspector (with photo, **Category**, **Price**, notes, scheduled days, inline `Add to Day…`, `Jump to Canvas`, `Jump to Schedule`, and `Open in Apple Maps`)—with zero HTML popovers overlapping the native map and automatic hiding whenever a full-window modal opens.
- **Per-Day Travel Leg Polylines Cached in SQLite**: Automatically draw a **Day**'s **Travel Leg** routes when viewing a single **Day** (with a `Routes` toggle and automatic pause when a **Category** filter hides intermediate stops). Persist Driving and Walking `MKRoute.polyline` geometry in SQLite's existing `route_cache` table for instant offline reuse, while rendering dashed geodesic connectors for Transit legs and loading/offline fallbacks.
- **Two-Way Workspace Navigation**: Jump seamlessly from any located **Card** or **Schedule Entry** directly to its marker on the **Map** (`Show on Map`), and jump back from the **Map** inspector to the exact **Card** on the **Canvas** or **Schedule Entry** on the **Schedule**—or schedule an unscheduled **Card** inline into a **Day** right from the **Map**.

Visual design, color tokens, marker styling, layout proportions, and states are documented in the companion design brief (`design-brief.md` in this feature folder). Core architectural trade-offs are recorded in ADR-0008.

## User Stories

### Workspace Navigation & Tab Architecture

1. As a traveler viewing a **Trip**, I want a **Map** tab alongside **Canvas** and **Schedule** in the top workspace tab bar, so that I can switch seamlessly between spatial brainstorming, chronological scheduling, and geographic overview.
2. As a keyboard-first traveler, I want to press `⌘1`, `⌘2`, and `⌘3` to jump directly to **Canvas**, **Schedule**, and **Map** (and `⌘.` to cycle across all three tabs, plus Arrow keys inside the tablist), so that switching views stays effortless.
3. As a traveler using Trip Planner inside mainland China without a VPN, I want the **Map** tab to load native Apple Maps tiles (backed by AutoNavi inside mainland China and Apple Maps internationally) with accurate pin placement matching my `MKLocalSearch` results, so that my maps work everywhere with zero API keys or coordinate drift.
4. As a traveler opening a full-window modal (such as `Edit Trip`, `Delete Trip`, or `Trim Days`) while on the **Map** tab, I want the native map view to hide cleanly behind the modal backdrop and reappear smoothly when the modal closes, so that modals are never occluded behind the map.
5. As a traveler resizing the window or collapsing/expanding either the **Trips** sidebar or the **Map** left panel, I want the native map rectangle to stay tightly aligned with its Svelte container with no visual gaps or clipped controls.

### Plotting, Highlighting & Clustering Locations

6. As a traveler opening the **Map** tab for a **Trip**, I want every located **Card** (both scheduled and unscheduled) and every standalone located **Schedule Entry** to appear highlighted on the **Map**, so that I can see my entire **Trip** geographically in one view.
7. As a traveler who linked the same hotel **Card** onto both Day 1 and Day 3, I want the `All` view on the **Map** to show one deduplicated marker for that **Card** (listing `Day 1, Day 3` in its metadata), so that identical markers do not stack redundantly on top of each other.
8. As a traveler scanning the **Map**, I want markers tinted by their **Category** color (matching the **Canvas** and **Schedule** **Category** palette, with warm stone for uncategorized items) and displaying adaptive always-visible title labels, so that I can tell sights, restaurants, and hotels apart at a glance without clicking every marker.
9. As a traveler comparing committed itinerary stops against backup ideas on the `All` view, I want scheduled stops to render as solid **Category**-colored markers and unscheduled **Cards** to render with a softer cream/outlined **Category**-tinted marker style, so that I can instantly spot nearby unscheduled ideas around my planned stops.
10. As a traveler viewing a dense city neighborhood at a wide zoom level, I want overlapping markers to group automatically into a clean **Atlas Teal** numbered cluster bubble that smoothly expands when I zoom in or click the cluster, so that close **Locations** never hide each other.
11. As a traveler with a **Trip** that has **Cards** or **Schedule Entries** missing a **Location**, I want the left panel to show a quiet footer count of unlocated items, so that I know why those items are not on the **Map**.

### Filtering, Map Style & Camera Behavior

12. As a traveler planning a multi-day **Trip**, I want a Scope/Day selector in the **Map** toolbar (`All`, `Unscheduled`, `Day 1`, `Day 2`, … `Day N`), so that I can inspect the whole **Trip**, review unscheduled backup ideas, or isolate a single **Day**.
13. As a traveler looking for food or lodging near a neighborhood, I want **Category** filter chips in the **Map** toolbar (combining independently with the Scope/Day filter), so that I can filter down to e.g. `Places to Eat` across the whole **Trip** or within `Unscheduled` **Cards**.
14. As a traveler inspecting terrain, parks, or building footprints, I want an inline `Standard | Satellite | Hybrid` segmented control in the **Map** toolbar, so that I can switch map imagery style without any dropdown crossing over the map.
15. As a traveler switching **Trips** or changing the Scope/Day filter, I want the **Map** camera to automatically fit all currently visible markers with comfortable padding (using a neighborhood ~1.5 km span when only one marker is visible), so that I never have to manually hunt across the globe.
16. As a traveler flipping back and forth between **Canvas**, **Schedule**, and **Map** during a planning session, I want the **Map** to remember my manual pan and zoom in memory for the current **Trip** and filter, while offering a one-click `Fit All` button to re-center on all visible markers at any time.
17. As a traveler opening the **Map** tab on a **Trip** with zero located items, I want to see a clean empty state explaining how to attach a **Location** (with a `Go to Canvas` button) instead of an empty world map.
18. As a traveler applying a Day or **Category** filter that matches zero located items on a **Trip** that does have other locations, I want the **Map** to remain visible at the **Trip**'s region while the left panel displays a quiet empty-filter notice with a `Show All` reset button.

### Single-Day Stop Order & Travel Leg Route Polylines

19. As a traveler selecting a specific **Day** on the **Map**, I want each located stop on that **Day** to display a bold sequential stop number (`1`, `2`, `3…`) inside its **Category**-colored marker (and combined numbers like `1, 4` if the same **Card** is visited more than once on that day), so that I can immediately read the day's chronological order.
20. As a traveler inspecting a single **Day** on the **Map**, I want **Travel Leg** route lines drawn automatically between consecutive located stops (following the exact top-to-bottom **Schedule** order across `All-Day` and custom **Sections**, skipping unlocated entries), so that geographic backtracking stands out immediately.
21. As a traveler viewing Driving or Walking **Travel Legs** on the **Map**, I want the map to render real road/footpath polylines from Apple MapKit (`MKDirections` `MKRoute.polyline`) in high-contrast **Atlas Teal** with a crisp white casing, cached in SQLite so revisiting the day loads instantaneously and works offline.
22. As a traveler viewing **Transit** **Travel Legs** (or legs that are still loading, offline, or unroutable), I want the map to render a clean dashed geodesic connector immediately and seamlessly upgrade Driving/Walking legs to real polylines as they resolve without blocking spinners.
23. As a traveler viewing a single **Day** in the left panel, I want to see the day's total travel time and distance in the panel header and each **Travel Leg** connector between numbered stops, and click any **Travel Leg** to highlight and fit that segment on the **Map**.
24. As a traveler filtering a single **Day** by **Category** (hiding intermediate stops in other categories), I want **Travel Leg** route lines to pause automatically with a clear disabled tooltip on the `Routes` toggle, so that the map never displays a misleading direct line skipping real stops in between.
25. As a traveler viewing `All` locations, I want `Routes` off by default to prevent multi-day spaghetti, while allowing me to toggle `Routes` on or off from the toolbar whenever useful.

### Side Panel List, Inspector, Scheduling & Two-Way Navigation

26. As a traveler browsing the **Map**, I want a collapsible left list panel showing every visible located item so that I can scan names, addresses, categories, and scheduled days alongside the map (and collapse the panel for maximum map width on smaller screens).
27. As a traveler clicking any marker on the **Map** or any row in the left list, I want the left panel to swap cleanly into an Inspector view showing the item's thumbnail photo (if present), title, **Category** pill, **Price** range, scheduled Day/Section chips, full address and coordinates, and notes—without shifting or resizing the map.
28. As a traveler finished inspecting a marker, I want to click `← Back`, press `Escape`, or click empty map background to return to the list view cleanly.
29. As a traveler discovering an unscheduled **Card** right next to a planned stop on the **Map**, I want to click `Add to Day…` inside the Inspector to expand an inline Day + **Section** picker (staying strictly inside the left panel) and schedule that **Card** directly, immediately updating its marker and day badges.
30. As a traveler inspecting a **Card** or **Schedule Entry** on the **Map**, I want one-click `Jump to Canvas` (switching to **Canvas**, centering, and selecting that **Card**), `Jump to Schedule` (switching to **Schedule** and scrolling to/highlighting that **Schedule Entry**), and `Open in Apple Maps` actions.
31. As a traveler working on the **Canvas** (inside a **Card**'s **Location** popover) or on the **Schedule** board (on a located **Schedule Entry** tile), I want a `Show on Map` action that switches directly to the **Map** tab and focuses/selects that exact **Location**'s marker.
32. As a traveler whose **Vault** is updated externally by `trip-planner-mcp` while the **Map** tab is open, I want markers, stop numbers, and routes to refresh live without resetting my manual pan/zoom (and cleanly exiting the Inspector only if the inspected item was deleted).

## Implementation Decisions

- **SQLite Schema & Polyline Caching (`route_cache` Extension)**:
  - Add a new numbered migration (`0008`) adding a nullable `polyline` column (`TEXT`) to the existing `route_cache` table to store encoded polyline coordinates (compact JSON array of `[lat, lng]` pairs or standard polyline encoding, deterministic and bounded in point count via simplification if needed for very long drives).
  - Existing v7 `route_cache` rows migrate cleanly with `polyline = NULL`. Transit legs always persist `polyline = NULL`.
  - When resolving a Driving or Walking route via `VaultService` with polyline geometry requested: if a cached row exists *with* a non-null polyline, return it immediately from SQLite; if a cached Driving/Walking row exists from v7 with `polyline = NULL`, re-query `MapProvider` for directions to populate and update `polyline` in `route_cache` (falling back gracefully to the existing cached distance/duration with `polyline = NULL` if offline/unavailable). Transient failures are never permanently cached.
- **Shared Core & macOS MapKit Route Bridge**:
  - Extend `MapRouteResult` and the `MapProvider::calculate_route` contract (or an explicit `include_polyline` parameter on route calculation) so macOS `MKDirections` extracts `MKRoute.polyline` coordinates via `calculateDirectionsWithCompletionHandler:` whenever a Driving or Walking polyline is requested, while preserving the lightweight `calculateETAWithCompletionHandler:` path for Transit (and for non-polyline lookups when desired).
  - Keep non-macOS and test `StubMapProvider` deterministic with optional synthetic polyline support for tests.
- **Native macOS `MKMapView` Subview Controller (Desktop App Layer)**:
  - Add a dedicated macOS Objective-C/AppKit `MKMapView` controller compiled for `#[cfg(target_os = "macos")]` in the Tauri desktop crate, attached as a managed subview on the main window's `NSWindow` content view.
  - Design the native controller as a thin, declarative state receiver: Rust commands accept a single cohesive state snapshot (visibility, logical CSS rect `(x, y, width, height)` converted to AppKit bottom-left coordinates using the content view's bounds and backing scale, map style `standard | satellite | hybrid`, declarative list of markers with ID, coordinates, title, Category tint key, scheduled/unscheduled variant, optional glyph stop text, and display priority, declarative list of polylines with ID, coordinates, solid/dashed style, and highlighted/dimmed state, selected marker ID, and explicit camera commands such as fit-bounds or focus-marker).
  - Configure `MKMapView` with Aqua light appearance (`NSAppearanceNameAqua`), `MKMarkerAnnotationView` reuse with exact Category 600 tint hex values, warm cream balloons with Category-tinted glyphs for unscheduled **Cards**, Atlas Teal cluster markers (`clusteringIdentifier` for markers that can cluster; single-Day required stops cluster only if overlapping), and two-pass white-cased Atlas Teal `MKPolylineRenderer` overlays (solid for routed Driving/Walking, dashed for Transit/fallback, elevated width for focused leg).
  - Emit lightweight Tauri events back to the WebView when the user interacts natively with the map: marker selected (by marker ID), cluster tapped (zooms natively), and empty map background clicked (clears selection).
  - Track container layout continuously via `ResizeObserver` + window resize / sidebar collapse listeners, immediately hiding the native `MKMapView` whenever `activeTab !== "map"`, the **Trip** has 0 located items, or `anyModalOpen` is true.
- **Frontend Platform Seam (`MapOperations`) & Deterministic Stub**:
  - Extend the existing `MapOperations` interface in the frontend platform adapter with the declarative native map surface methods (`syncNativeMap`, `hideNativeMap`, `fitNativeMap`, `focusNativeMapMarker`, `onNativeMapEvent`) and extend `RouteEstimate` with optional `polyline?: Array<[number, number]> | null`.
  - In the live Tauri adapter on macOS, wire `MapOperations` to the new Tauri commands and event listener.
  - In `stubServices` (used by Vitest and non-macOS builds), report native map capability cleanly and render a deterministic Svelte stub map surface inside the map rect that exposes interactive marker buttons, active route lines, and background-click dismissal so all UI/integration tests exercise real user interactions.
- **Pure Map Domain Projection & Reactive State**:
  - Add a pure TypeScript Map projection module that derives visible map markers and route line specs from `(cards, scheduleDays, categories, routeMap, scopeFilter, categoryFilter, routesEnabled)`:
    - Resolves every located **Card** and standalone located **Schedule Entry**.
    - Deduplicates multi-day linked **Cards** into a single marker in `All` view while recording all scheduled day/section references.
    - Computes chronological stop numbers (`1`, `2`, `3…`, merging same-day repeated **Cards** such as `"1, 4"`) and maps each **Day**'s **Travel Legs** to either solid cached polyline coordinates or dashed geodesic endpoint pairs (automatically suppressing route lines when a **Category** filter hides intermediate stops).
    - Computes padded bounding regions (with a ~1.5 km neighborhood span for a single marker).
  - Extend `VaultState` workspace tab state to `"canvas" | "schedule" | "map"`, add transient cross-tab focus intents (`focusCardOnCanvas`, `focusEntryOnSchedule`, `focusLocationOnMap`), keep in-memory per-Trip Map session state (filters, collapsed panel, selected marker, focused leg), and reuse the existing bounded-concurrency route-resolution queue to lazily fetch missing Driving/Walking polylines for the active single-Day view.
- **UI Components & Accessibility**:
  - Follow `design-brief.md` strictly: extend the header tablist (`Canvas | Schedule | Map`, `⌘1`/`⌘2`/`⌘3`/`⌘.`), build the `MapView` workspace panel (`MapToolbar`, collapsible 2-mode `MapSidebar` for List ↔ Inspector with inline `Add to Day…` accordion, empty states, and map rect host), add `Show on Map` triggers to the **Card** **Location** popover and located **Schedule Entry** tiles, and preserve `VaultState.setInlineEditing(...)` / `vault-changed` live-refresh safety without resetting the user's map camera.

## Testing Decisions

- **Testing Philosophy**: Test observable behavior through the two highest existing seams in the codebase—`VaultService` + stub `MapProvider` in Rust, and `App` / `MapView` / `VaultState` + `stubServices` (`MapOperations`) in Vitest—rather than asserting on private helper internals or CSS class names.
- **Primary Testing Seams**:
  1. **Rust Core (`VaultService` + `MapProvider` trait)**:
     - Schema migration upgrade test from v7 to v8 preserving all existing `route_cache` rows with `polyline = NULL`.
     - Polyline caching tests with a deterministic fake `MapProvider`: Driving/Walking polylines persist and round-trip from SQLite; legacy v7 Driving/Walking rows with `polyline = NULL` upgrade on polyline-requested lookup; Transit legs store `polyline = NULL`; transient failures never overwrite or populate cache.
     - Pure Rust coordinate/rect math tests for converting WebView CSS rects (top-left origin) to macOS AppKit window rects (bottom-left origin) across window heights and sidebar widths.
  2. **Frontend Domain, State & UI (`Vitest` + Testing Library via `FrontendServices.maps` / `stubServices`)**:
     - Pure Map projection unit tests: deduplicating multi-day linked **Cards**, keeping standalone located **Schedule Entries**, single-Day stop numbering (including same-day revisits `"1, 4"`), Scope/Day + **Category** filter composition, route suppression under **Category** filter, solid vs. dashed **Travel Leg** resolution, and bounding-region / single-marker span calculation.
     - `VaultState` tests: `"map"` tab state, cross-tab focus intents, lazy polyline hydration via the route queue, and `vault-changed` live-refresh preservation of active selection/camera (clearing selection only if deleted).
     - Component & full-app integration tests: switching tabs via clicks and `⌘1`/`⌘2`/`⌘3`/`⌘.`; empty **Trip** vs. empty-filter states; clicking list rows and stub map markers to open/dismiss the Inspector (`← Back`, `Esc`, map background click); inline `Add to Day…` scheduling an unscheduled **Card** and updating its marker state; clicking a single-Day **Travel Leg** to focus it; `Show on Map` from **Canvas** and **Schedule** + `Jump to Canvas` / `Jump to Schedule` round-trips; and verifying native map hide/show calls when `Edit Trip` / `Delete Trip` modals open and close.
  3. **macOS Manual / Build Verification**: Verify `cargo test`, `npm test`, `npm run check`, and live macOS `cargo tauri dev` smoke test (including `MKMapView` alignment during resize/sidebar collapse, clustering, Category marker colors, Day route polylines, and modal hiding).
- **Prior Art**: Follows the exact testing architecture established in the locations & routes feature (`trip-planner-core` vault/migration tests, `VaultState.test.ts`, `Canvas.test.ts`, `ScheduleBoard.test.ts`, `App.test.ts`, and `EndToEndIntegration.test.ts`).

## Out of Scope

- Creating new **Cards** or editing **Locations** by clicking/long-pressing empty points on the **Map** (creating/editing **Locations** remains in **Canvas** and **Schedule** via `LocationSearchInput`).
- Persisting **Map** camera coordinates in SQLite (camera state stays in-memory per session with auto-fit on fresh **Trip** open and filter changes).
- Embedding static `MKMapSnapshotter` map images in exported HTML/PDF **Itineraries**.
- Exposing route polylines or map commands through `trip-planner-mcp`.
- Non-macOS native interactive map engines (non-macOS platforms compile cleanly and render the deterministic Svelte stub map surface).

## Further Notes

- Native macOS `MKMapView` renders via Apple's AutoNavi (AMap) partnership inside mainland China without requiring a VPN and automatically switches to standard Apple Maps globally (including Hong Kong and Macau), staying 100% coordinate-aligned with `MKLocalSearch` and `MKDirections`.
- Because `MKDirections` does not return route geometry for Transit on Apple MapKit, Transit legs intentionally render as dashed geodesic connectors alongside their cached MapKit ETA duration and distance.
