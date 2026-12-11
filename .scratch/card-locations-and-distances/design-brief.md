# UI Design Brief — Card Locations, Relative Canvas Distances & Schedule Travel Legs

## 1. Job, Audience, and Mode

- **Surface Mode:** **Operate** (precision, scanability, tabular numerals, and calm restraint; geographic distance and travel-time feedback should empower quick spatial comparison and itinerary feasibility checks without turning the visual **Canvas** or **Schedule** board into a dense GPS dashboard).
- **Audience & Scene:** A traveler collecting sights, restaurants, and hotels on the **Canvas** and sequencing multi-day plans on the **Schedule** board (often assisted by an AI agent via MCP), comparing how far candidate options are from a chosen anchor (e.g., their hotel) and verifying day-by-day travel feasibility across Driving, Transit, and Walking legs.
- **Visual Authority:** Strictly preserve Trip Planner's incumbent **Warm Editorial Travel Studio** visual world (`src/app.css`): warm paper canvas (`--surface-canvas: #f4f2ec`), warm linen chrome (`--surface-sidebar: #f7f5f0`, `--surface-toolbar: #f9f7f2`), crisp elevated cards (`--surface-elevated: #ffffff`), warm charcoal ink (`--ink-primary: #1c1917`, `--ink-secondary: #524d47`, `--ink-muted: #6b655e`), stone hairline borders (`--border-subtle`, `--border-default`), and **Atlas Teal** (`--accent: #0f766e`, `--accent-soft: #e6f4f1`, `--accent-border: #99d5cb`, `--accent-ink: #115e59`) strictly for active selection, anchor emphasis, and interactive focus.
- **Future Map Lightbox Readiness:** Every **Location** stores canonical `(latitude, longitude)`, place name, and optional formatted address, and every surface uses clean location-pin affordances that naturally accommodate a future "Open Map" lightbox button in the toolbar without changing layout hierarchy.

## 2. Structural & Interaction Thesis

Integrate **Locations** and live distance/travel-time feedback directly into the existing **Canvas** and **Schedule** anatomy with zero persistent clutter when no **Location** is set or no **Card** is selected:

- **On the `Canvas`:** Selecting any located **Card** transforms the canvas into an instant radial distance view—quietly revealing crisp relative-distance badges on every other located **Card** while highlighting the selected **Card** as the anchor and exposing a compact **Travel Mode** segmented switcher (`Driving` / `Transit` / `Walking`) in the toolbar.
- **On the `Schedule`:** Consecutive located **Schedule Entries** within each **Day** are linked by calm inline **Travel Leg** connectors between tiles, paired with a compact daily travel summary right beside the day's budget strip in each **Day** column header.

### Distance, Duration & Mode Formatting Grammar

- **Tabular Numerals Everywhere:** Every distance, travel duration, and daily travel total uses `tabular-nums` so numbers align cleanly and never jitter when cached straight-line estimates upgrade to routed MapKit times.
- **Authored SVG Icons Only (Zero Emoji):** Represent each travel mode and pin with crisp 14px–16px `1.6px` stroke monochrome SVGs (map pin, car, train/tram, walking figure, dashed route arrow, external-link arrow)—never Unicode emoji (`🚗`, `🚶`, `📍`).
- **Distance Formatting (`Trip.distanceUnit`):**
  - **Metric (`km`, default):** `< 1000 m` → rounded to nearest `10 m` (`350 m`, `< 50 m` → `Same spot`); `1.0–9.9 km` → 1 decimal (`1.4 km`); `≥ 10 km` → whole kilometers (`14 km`).
  - **Imperial (`mi`):** `< 0.1 mi` → feet rounded to nearest `50 ft` (`350 ft`, `< 50 m` → `Same spot`); `0.1–9.9 mi` → 1 decimal (`2.3 mi`); `≥ 10 mi` → whole miles (`18 mi`).
- **Duration Formatting:**
  - `< 1 min` → `< 1 min`
  - `1–59 min` → `14 min`
  - `≥ 60 min` → `1h 20m` (omit `0m` → `2h`)
- **Routed vs. Straight-Line Estimate Distinction:**
  - **Routed (MapKit):** `[ModeIcon] 14 min · 6.2 km` (full `--ink-primary` or `--accent-ink`, solid hairline border).
  - **Straight-line estimate (loading, offline, or unroutable):** `[ModeIcon] ~6.2 km` (muted `--ink-secondary`, dashed border `border-dashed`, subtle tooltip explaining *"Straight-line estimate — route loading or unavailable"*). When a route is actively fetching, apply a subtle calm opacity pulse (`tp-pulse-subtle` only on the icon/dot, honoring `prefers-reduced-motion: reduce`), never a spinner obscuring the distance.
  - **Same spot (`< 50 m`):** `Same spot` (no MapKit call needed).

### Surface-by-Surface Layout & Interactions

1. **Trip Create / Edit Modal (`App.svelte`)**
   - Below the `Currency` / `Budget` 2-column row, add a matching 2-column row:
     - **Default Travel Mode:** `<select>` with `Driving` (default), `Transit`, `Walking`.
     - **Distance Unit:** Segmented 2-option toggle (`Kilometers (km)` default / `Miles (mi)`) using warm linen track (`--surface-hover`) and elevated active pill (`--surface-elevated` + `--shadow-xs`).

2. **Shared MapKit Location Search & Coordinate Input (`LocationSearchInput.svelte`)**
   - Reusable across the **Canvas** **Card** popover, **Card** full edit form, and **Schedule** standalone entry add/edit forms.
   - Single text input with leading pin SVG icon (`placeholder="Search place or paste lat, lng…"`), debounced (`250ms`) native MapKit search biased toward the **Trip**'s existing located **Cards** when present.
   - **Smart Coordinate Paste Detection:** Typing or pasting a `lat, lng` pair (e.g., `35.7148, 139.7967` or Apple/Google Maps URL containing `@lat,lng` / `ll=lat,lng`) immediately offers a top one-click `"Use coordinates (35.7148, 139.7967)"` row with an editable place label—working completely offline too.
   - **Autocomplete Dropdown:** Renders cleanly with keyboard navigation (`ArrowDown` / `ArrowUp` / `Enter` / `Escape`), showing place name in `text-xs font-medium text-[var(--ink-primary)]` and formatted address in `text-[11px] text-[var(--ink-muted)] truncate`. Includes explicit `loading` (subtle skeleton rows), `empty` (*"No places found — try a broader query or paste lat, lng"*), and `error` (inline `role="alert"` with offline hint) states.
   - **Selected Location Summary Strip:** When a **Location** is attached, displays the editable display label input, subtle read-only formatted address + coordinates caption (`tabular-nums`), an `"Open in Maps"` external link button (`maps.apple.com/?ll=<lat>,<lng>&q=<encoded-name>`), and a quiet `Clear` button.

3. **`Canvas` Mode — `CanvasToolbar.svelte` & `CardItem.svelte`**
   - **Travel Mode Switcher in `CanvasToolbar`:** Add a compact 3-button segmented control (`Driving` / `Transit` / `Walking` — authored SVG icon + accessible label, active pill in `--accent-soft` / `--accent-border` / `--accent-ink`) on the right cluster of `CanvasToolbar` whenever the **Trip** has at least one located **Card** (or always compactly available). Switching updates the **Trip**'s `defaultTravelMode` immediately and refreshes active **Canvas** distances.
   - **Anchor Status Pill in `CanvasToolbar`:** When a located **Card** is selected, upgrade the existing `Card selected` status chip to a crisp Atlas Teal pill: `[PinIcon] From <Card/Location Name>` (truncated cleanly at ~180px max-width) so the user immediately knows what all relative distances are measured from.
   - **Location Pill on `CardItem`:**
     - When a **Card** has a **Location**, show a compact neutral pill (`h-5 px-2 rounded-full border text-[11px] font-medium max-w-full`) with a leading 12px pin SVG and truncated **Location** name in the card metadata strip alongside **Category** and **Price** (`bg-[var(--surface-hover)] border-[var(--border-default)] text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]`).
     - When unset, show no empty placeholder on the resting card face; reveal a quiet `+ Location` button on hover/focus/select in the footer strip (`chromeRevealClass`) next to `+ Category` and `+ Price`.
     - Clicking the **Location** pill or `+ Location` opens a portaled (`position: fixed`, escaped above pan/zoom via `use:portal`) `LocationPopover` (`w-[300px]`, `--surface-elevated`, `--shadow-popover`, Escape dismisses and restores trigger focus) housing `LocationSearchInput`, optional label edit, `Open in Maps`, and `Clear`. Picking a **Location** on an untitled **Card** auto-fills the **Card**'s title with the **Location**'s name.
     - Include `LocationSearchInput` inside the full **Card** edit form as well.
   - **Relative-Distance Badge on `CardItem` (When Another Located Card Is Selected):**
     - On the **selected (anchor) Card**: subtle `Origin` tag inside its highlighted Atlas Teal ring (no cluttered distance badge to itself).
     - On every **other located Card**: render a crisp, high-legibility relative-distance pill anchored cleanly in the top metadata bar of the card (above or beside the title/image corner without clipping card text):
       - Routed: `bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-ink)]` (`[ModeIcon] 14 min · 6.2 km`, `tabular-nums`).
       - Straight-line estimate / loading / offline: `bg-[var(--surface-elevated)]/95 border-dashed border-[var(--border-strong)] text-[var(--ink-secondary)]` (`[ModeIcon] ~6.2 km`, `tabular-nums`).
       - Same spot: neutral quiet pill `Same spot`.
     - **Unlocated Cards:** Never show a "No location" error badge; stay calm and quiet.
     - **Interaction with Category Spotlight Filter:** Even when a **Category** filter dims non-matching **Cards**, selecting a dimmed hotel **Card** keeps that hotel at full opacity (existing behavior) and displays relative-distance badges clearly on all full-opacity matching **Cards** (e.g., comparing `Places to Eat` against your selected hotel).

4. **`Schedule Cards Tray` (`ScheduleCardsTray.svelte`)**
   - Display a compact muted pin icon + truncated **Location** name on located **Cards** in the tray (alongside **Category** and **Price** pills) so travelers can spot mapped places while building days.

5. **`Schedule` Mode (`ScheduleBoard.svelte`)**
   - **Travel Mode Control in Schedule Sub-header:** Place the same compact 3-button `Driving` / `Transit` / `Walking` default-mode switcher in the **Schedule** toolbar next to the **Budget** summary so switching the **Trip**'s default mode updates all non-overridden **Travel Legs** live.
   - **Location Row on Schedule Entry Tiles:**
     - Located entries (linked or standalone) show a quiet single-line location caption (`[PinIcon] <Location name>`) with a subtle hover-revealed `Open in Maps` icon button (`maps.apple.com/?ll=...`).
     - Standalone entry add/edit forms include `LocationSearchInput` directly inline (matching standalone **Category** and **Price** inputs).
     - Linked entry edit forms display the inherited **Card** **Location** as a read-only reference caption (no override).
   - **Inline `Travel Leg` Connectors Between Consecutive Located Entries:**
     - Between each consecutive pair of located **Schedule Entries** in the same **Day** (flowing top-to-bottom across `All-Day` and custom **Sections**, skipping unlocated entries, resetting on each new **Day**), render a slim centered vertical hairline connector (`h-5` / `py-1`) with a compact clickable pill centered on the hairline:
       - Displays `[ModeIcon] 14 min · 6.2 km` (routed) or `[ModeIcon] ~6.2 km` (straight-line estimate, dashed border) or `Same spot`.
       - **Per-Leg Override Visual Cue:** When the leg uses an explicit `travelModeOverride` different from the **Trip**'s `defaultTravelMode`, tint the pill lightly with `--accent-soft` / `--accent-border` / `--accent-ink` and include a descriptive `aria-label` (e.g., `Travel leg: 8 min, 650 m by Walking (custom mode). Click to change mode`).
       - **One-Click Mode Picker Popover:** Clicking any **Travel Leg** pill opens a compact anchored 3-option popover (`Driving`, `Transit`, `Walking`, plus `Use trip default` when overridden) that persists `travelModeOverride` on the arriving **Schedule Entry** and updates that leg (and day total) immediately.
     - When the previous located entry lives in an earlier **Section** of the same **Day** (e.g., `Morning`'s last stop → `Afternoon`'s first stop), render the **Travel Leg** pill neatly right above the arriving entry at the top of the receiving **Section** with a subtle `"From <Previous stop>"` tooltip so the cross-section continuity is immediately legible.
   - **Day Column Header Travel Summary:**
     - Right alongside (or neatly paired with) the existing secondary budget strip inside each **Day** header, when the **Day** has at least one **Travel Leg**, render a quiet tabular summary: `[RouteIcon] 42 min · 18.5 km` (prefixing `~` on distance or noting `+N est.` if any leg is a straight-line fallback without travel time). Omit completely on days with 0 legs.

## 3. Craft Floor & Accessibility Guardrails

- **No eyebrows/kickers** above headings; **no emoji** for icons (consistent authored 1.6px stroke SVGs only); **no one-sided accent bars** on rounded boxes; **no blocking modals** for location search or travel-leg mode switching (inline forms and anchored/portaled popovers only).
- **Complete interactive states:** every location pill, search input, autocomplete result row, travel-mode switcher, and **Travel Leg** connector handles default, hover, focus-visible, active, disabled, loading, empty, offline/fallback, and validation-error states.
- **Live-refresh safety:** register open `LocationPopover` and inline standalone location editors with `VaultState.setInlineEditing(...)` so external MCP SQLite updates never wipe in-progress search typing.
- **Motion restraint:** `150ms var(--ease-out-expo)` transitions on pills, popovers, and leg connectors; zero layout jump when upgrading from `~6.2 km` to `14 min · 6.2 km`; honor `prefers-reduced-motion: reduce`.
- **Keyboard & a11y:** combobox semantics (`role="combobox"`, `aria-expanded`, `aria-controls`, `role="listbox"`, `role="option"`, `aria-selected`) on MapKit autocomplete; Escape closes popovers and restores trigger focus; `role="alert"` on search/coordinate validation errors; descriptive `aria-label` on every distance badge and **Travel Leg** button.
