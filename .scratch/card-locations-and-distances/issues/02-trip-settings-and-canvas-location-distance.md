# 02: Trip travel settings and Canvas Card locations & relative distances

**What to build:** Wire **Trip** default travel mode and distance unit controls into the **Trip** create/edit modal, add inline **Location** editing and "Open in Maps" to **Canvas** **Cards** (including auto-filling empty **Card** titles), add the **Canvas** travel mode switcher and anchor indicator to the toolbar, and display live relative distance & travel-time badges on all other located **Cards** whenever a located **Card** is selected.

**Blocked by:** 01: Locations, macOS MapKit bridge, route cache, Tauri IPC, and VaultState foundation

**Status:** resolved

- [x] **Trip** create and edit modals include **Default Travel Mode** (`Driving` default, `Transit`, `Walking`) and **Distance Unit** (`Kilometers (km)` default / `Miles (mi)` segmented toggle), persisting cleanly and reformatting distances immediately on change.
- [x] **Canvas** **Cards** show a compact neutral **Location** pill with authored pin SVG when located (or hover/focus/select-revealed `+ Location` when unset); clicking opens a portaled `LocationPopover` using the shared search/coordinate input (biased toward existing **Trip** **Locations**), editable label, `Open in Maps` action, and `Clear`, while registering inline-editing safety with `VaultState`; full **Card** edit form also supports editing/clearing **Location**; selecting a **Location** on an untitled **Card** auto-fills the **Card**'s title.
- [x] Selecting any located **Card** on the **Canvas** automatically highlights it as the origin anchor (showing an Atlas Teal anchor chip in `CanvasToolbar` and an `Origin` tag on the anchor **Card**) and renders relative distance badges on all other located **Cards** (instant from SQLite cache or dashed `~X km` straight-line estimate, upgrading smoothly in place to routed `[ModeIcon] 14 min · 6.2 km`, or `Same spot` under 50 m), prioritizing viewport-visible **Cards** and skipping lookups while actively dragging.
- [x] Unlocated **Cards** omit distance badges cleanly; selecting an unlocated **Card** or clearing selection hides all distance badges; selecting a dimmed located **Card** under a **Category** spotlight filter still computes relative distances to matching **Cards**.
- [x] `CanvasToolbar` provides a compact 3-mode travel switcher (`Driving` / `Transit` / `Walking` with authored SVGs, zero emoji) that updates the **Trip**'s default travel mode and refreshes active **Canvas** distance badges immediately.
- [x] Frontend Vitest suites (`App.test.ts` and `Canvas.test.ts`) verify Trip travel settings, **Location** search/paste/auto-title/clear, anchor selection relative distances, mode switching, viewport queueing, and Category-filter interaction.
