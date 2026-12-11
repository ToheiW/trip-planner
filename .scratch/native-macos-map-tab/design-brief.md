# UI Design Brief — Native macOS Map Tab

## 1. Job, Audience, and Mode

- **Surface Mode:** **Operate** — precision, scanability, tabular numerals, and calm restraint. Travelers arrive on the **Map** tab mid-planning to verify geographic feasibility: spotting clustered sights, catching single-day backtracking, and pulling nearby unscheduled **Cards** into the right **Day** without losing context.
- **Visual Authority:** Strictly inherit Trip Planner's established **Warm Editorial Travel Studio** visual world (`src/app.css`, `src/lib/domain/categories.ts`): warm parchment surfaces (`--surface-canvas: #f4f2ec`, `--surface-sidebar: #f7f5f0`, `--surface-toolbar: #f9f7f2`), crisp elevated cards (`--surface-elevated: #ffffff`), warm charcoal ink (`--ink-primary: #1c1917`, `--ink-secondary: #524d47`, `--ink-muted: #6b655e`), stone hairlines (`--border-subtle`, `--border-default`), **Atlas Teal** accent (`--accent: #0f766e`, `--accent-soft: #e6f4f1`, `--accent-border: #99d5cb`, `--accent-ink: #115e59`), SF Pro with `tabular-nums`, and `150–200ms` `--ease-out-expo` transitions.

## 2. Structural & Interaction Thesis

Treat the native macOS `MKMapView` as a **calm, zero-overlap geographic stage** framed by warm editorial Svelte chrome:

- **Non-Overlapping Geometry Contract:** Because native AppKit `MKMapView` renders above Tauri's `WKWebView`, every filter, toggle, list row, inspector card, and `Add to Day…` picker lives strictly inside the top toolbar (`44px`) or collapsible left panel (`300px`). **No HTML dropdown, tooltip menu, or popover ever crosses into the `MKMapView` rectangle.**
- **Stable Map Stage on Selection:** The left panel uses a **2-mode stack** (`List` ↔ `Inspector` with a 1-click `← Back` header) rather than a split-pane or bottom drawer, keeping `MKMapView` at a stable size when clicking between markers and staying comfortable down to the app's `640px` minimum window height.

## 3. Surface-by-Surface Specification

### Workspace Tab Bar (Header)
- Extend the centered workspace segmented tablist to three peer tabs: **`Canvas` | `Schedule` | `Map`**.
- Use an authored `1.5px`-stroke folded-map SVG icon (zero emoji), matching the exact active elevated pill treatment of **Canvas** and **Schedule**.
- Keyboard shortcuts: `⌘1` (**Canvas**), `⌘2` (**Schedule**), `⌘3` (**Map**), `⌘.` cycling across all three tabs, plus `ArrowLeft` / `ArrowRight` / `Home` / `End` within the tablist.

### Top Map Toolbar (`min-h-11` / `44px`, `--surface-toolbar`, 1px bottom `--border-subtle`)
- **Left cluster:**
  - Collapsible left-panel toggle button (`32×32`, matching the Trips sidebar toggle icon grammar).
  - Horizontal-scrolling Scope / Day segmented strip: `All`, `Unscheduled`, `Day 1`, `Day 2`, … `Day N`.
- **Middle cluster:**
  - Horizontal-scrolling **Category** filter chips reusing the exact `CanvasToolbar` rounded-full pill grammar (`h-7 px-2.5 text-[11px]`, category color dot + name + visible count, plus `Uncategorized` when present).
- **Right cluster (strictly inline, zero downward popovers):**
  - **`Routes` toggle chip:** Active Atlas Teal soft pill when ON. Defaults ON in single-Day view and OFF in `All` view; disabled with a clear explanatory tooltip when a **Category** filter hides intermediate stops on a Day.
  - **Map Style segmented toggle:** Compact 3-segment control (`Standard` | `Satellite` | `Hybrid`) using the same `--surface-hover` container grammar as the travel-mode switcher.
  - **`Fit All` button:** Secondary button (`tp-btn-secondary`) that re-fits `MKMapView` to all currently visible markers.

### Collapsible Left Panel (`300px` fixed width, `--surface-sidebar`, 1px right `--border-subtle`)

#### Mode 1 — Location List
- **Compact Header:** Shows visible item count (e.g. `14 locations` in `All`, or `4 stops · 38 min · 11.4 km` in single-Day view using the existing `dayTravelSummaryMap` formatting).
- **`All` / `Unscheduled` Rows:** Scannable compact rows showing the **Category** dot (or neutral stone dot for uncategorized), item title (`font-medium text-xs`), truncated **Location** address/subtitle (`text-[11px] text-[var(--ink-muted)]`), and compact status pill (`D1`, `D1 · D3`, or quiet `Unscheduled`). Clicking a row selects and focuses its marker on the **Map** and enters Inspector mode.
- **Single-Day Chronological Rows:** Numbered stop badges (`1`, `2`, `3…`) matching the map markers, interleaved with slim inline **Travel Leg** connector chips (`[ModeIcon] 14 min · 3.1 km` or dashed `[ModeIcon] ~3.1 km` for estimates/Transit, `Same spot` for `< 50 m`). Clicking a **Travel Leg** connector highlights that leg on the **Map** and fits its endpoints.
- **Honest Unlocated Footer:** When the **Trip** (or active **Day**) contains **Cards** or **Schedule Entries** without a **Location**, display a quiet muted footer count (e.g., `"3 items have no Location"`) so nothing feels mysteriously missing.

#### Mode 2 — Selected Location Inspector
- **Sticky Top Bar:** `← Back to <scope> (<count>)` button. Also dismissed by pressing `Esc` or clicking empty map background.
- **Media Header:** Optional `16:9` cover thumbnail for **Cards** with images (omitted cleanly when no image is attached or for standalone **Schedule Entries**).
- **Metadata & Content:**
  - Title (`text-sm font-semibold`), **Category** pill, **Price** range (`tabular-nums`, if present), scheduled Day/Section chips (e.g., `Day 1 · Morning`, `Day 3 · Evening`) or muted `Unscheduled` badge.
  - Full **Location** display name, formatted address (if present), and muted coordinates (`tabular-nums`).
  - Notes preview (when present).
- **Inline `Add to Day…` Accordion (for Cards):** Clicking `Add to Day…` expands a compact Day + **Section** picker **inline inside the panel flow** (pushing content down smoothly without any floating popover), letting travelers schedule an unscheduled **Card** directly from the **Map** and see its marker immediately upgrade to scheduled.
- **Sticky Bottom Action Bar:**
  - `Jump to Canvas` (for **Cards** — switches to **Canvas**, centers viewport on the **Card**, and selects it).
  - `Jump to Schedule` (for scheduled items — switches to **Schedule** and scrolls to/highlights the **Schedule Entry**).
  - `Open in Apple Maps` (opens `maps.apple.com/?ll=...&q=...` externally).

### Cross-Tab Entry Points (`Show on Map`)
- **On Canvas (`LocationPopover`):** Add a crisp `Show on Map` button beside `Maps` whenever a **Card** has a **Location**, switching to the **Map** tab and focusing/selecting that **Card**'s marker.
- **On Schedule (`ScheduleBoard`):** Add a quiet `Show on Map` icon/action next to `Open in Maps` on located **Schedule Entry** tiles, switching to the **Map** tab (filtered to that Day or All, focusing/selecting that marker).

## 4. Native `MKMapView` Visual Grammar

| Element | Visual Spec |
|---|---|
| **Map Appearance** | Light Aqua (`NSAppearanceNameAqua`) harmonized with `color-scheme: light`. |
| **Category Tint Mapping** | `sky` `#0284c7`, `mint` `#059669`, `lavender` `#7c3aed`, `peach` `#ea580c`, `rose` `#e11d48`, `lemon` `#d97706`, `sand` `#57534e`, uncategorized warm stone `#78716c`. |
| **Scheduled Marker (`All` view)** | Solid `MKMarkerAnnotationView` in **Category** tint, white pin glyph, `titleVisibility = .adaptive`, `displayPriority = .defaultHigh`. |
| **Unscheduled Card (`All` view)** | Warm cream balloon (`#f9f7f2`) with **Category**-tinted glyph (`glyphTintColor`) and `displayPriority = .defaultLow`, keeping backup ideas visibly distinct from committed itinerary stops. |
| **Single-Day Stop Marker** | Solid **Category** tint balloon with bold white `glyphText` (`"1"`, `"2"`, `"3"`, or `"1, 4"` if visited multiple times in one day), `displayPriority = .required`. |
| **Cluster Marker** | Solid **Atlas Teal** (`#0f766e`) balloon with white member count (`"4"`). Clicking zooms smoothly to expand. |
| **Driving / Walking Polyline** | `4pt` solid **Atlas Teal** (`#0f766e`, 88% alpha) over a `6.5pt` white casing (`#ffffff`, 75% alpha). |
| **Transit / Loading / Offline Leg** | `3pt` dashed geodesic (`6pt` dash / `5pt` gap) in Atlas Teal (78% alpha) over white casing. |
| **Focused Travel Leg** | Active leg lifts to `5.5pt` bright teal (`#0d9488`); sibling legs dim to `35%` opacity. |

## 5. States, Edge Cases & Accessibility

- **Empty Trip (0 located items):** Hide `MKMapView` and show a centered empty state on the `--surface-canvas` dot grid with an authored compass/map-pin SVG, concise explanation, and a primary `Go to Canvas` CTA.
- **Empty Filter (Trip has locations, active filter matches 0):** Keep `MKMapView` visible at the **Trip**'s region; show a quiet empty-filter notice in the left panel with a 1-click `Show All` reset button.
- **Modal Open (`anyModalOpen`):** Immediately hide native `MKMapView` behind `.tp-modal-backdrop` so the warm `--surface-canvas` backdrop shows cleanly and no HTML modal is ever occluded.
- **Route Loading:** Show dashed geodesic connectors immediately on Day switch; upgrade individual legs smoothly to solid cached/fetched road/walking polylines as they resolve with zero blocking spinners.
- **External `vault-changed` (MCP writes):** Diff markers and polylines cleanly without resetting the user's current camera or closing an active inspector unless the inspected item was deleted.
- **Narrow Window (`960px` min width):** Collapsing the left panel (or Trips sidebar) keeps generous map real estate (`≥ 404px` with both open, `≥ 660px` with one collapsed).
- **Non-macOS / Vitest Stub:** Deterministic Svelte stub surface inside the map rect rendering interactive marker buttons, cluster/route readouts, and click-background handling so every workflow is testable without AppKit.
- **Keyboard & Motion:** Full `focus-visible` `2px solid var(--accent)` rings, Arrow Up/Down + Enter navigation in the list panel, `Esc` to exit Inspector, and `prefers-reduced-motion: reduce` respected on all Svelte transitions and native map animations.
