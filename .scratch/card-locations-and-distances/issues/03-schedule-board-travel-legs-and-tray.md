# 03: Schedule board Travel Legs, per-leg overrides, daily summaries, and tray locations

**What to build:** Display **Locations** in the **Schedule** **Cards** tray and on **Schedule Entry** tiles (with inline **Location** editing on standalone entries and inherited read-only display on linked entries), render clickable per-day **Travel Leg** connectors between consecutive located entries with one-click per-leg travel mode overrides, add the **Schedule** toolbar default travel mode switcher, and display daily travel time + distance summaries in each **Day** header.

**Blocked by:** 01: Locations, macOS MapKit bridge, route cache, Tauri IPC, and VaultState foundation

**Status:** resolved

- [x] Located **Cards** in the collapsible **Schedule** **Cards** tray display a compact pin icon + truncated **Location** name alongside **Category** and **Price** pills.
- [x] Standalone **Schedule Entry** add and edit forms support attaching, editing, and clearing an optional **Location** using the shared MapKit search / coordinate input (registering live-refresh inline-editing safety); linked **Schedule Entries** display their inherited **Card** **Location** read-only; all located **Schedule Entries** show a quiet location caption with an `Open in Maps` action.
- [x] Consecutive located **Schedule Entries** within each **Day** (flowing top-to-bottom across `All-Day` and custom **Sections**, skipping unlocated entries, resetting at each new **Day**) render inline clickable **Travel Leg** connectors showing `[ModeIcon] 14 min · 6.2 km` (routed), `[ModeIcon] ~6.2 km` (dashed straight-line estimate), or `Same spot`, with cross-section continuity cues when bridging from an earlier **Section**.
- [x] Clicking any **Travel Leg** connector opens an anchored mode popover (`Driving`, `Transit`, `Walking`, and `Use trip default` when overridden) that persists `travelModeOverride` on the arriving **Schedule Entry**, visually distinguishes overridden legs with a soft Atlas Teal tint, and updates the leg and day total immediately.
- [x] Each **Day** column header with at least one **Travel Leg** displays a compact tabular daily travel summary (total travel time + distance, noting when any leg is a straight-line estimate) omitted cleanly when a day has zero legs; the **Schedule** sub-header includes the 3-mode default travel switcher; dragging or reordering entries recomputes legs and totals automatically.
- [x] Frontend Vitest suite (`ScheduleBoard.test.ts`) verifies standalone/linked locations, cross-section chaining, unlocated skipping, per-day reset, per-leg mode overrides, reorder recomputation, daily summaries, and tray location display.
