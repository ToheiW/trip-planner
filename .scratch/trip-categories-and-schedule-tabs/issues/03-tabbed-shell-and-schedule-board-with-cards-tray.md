# 03: Two-tab Canvas/Schedule shell, multi-day visual Schedule board, and collapsible Cards tray

**What to build:** Replace the narrow right-hand **Schedule** drawer with two peer top-level tabs (**`Canvas`** and **`Schedule`**) in the **Trip** header and build the full-width horizontal multi-day visual **`Schedule`** board paired with a collapsible left-hand **`Cards` tray**, following `design-brief.md` and preserving full parity with all existing **Schedule** and **Itinerary** export capabilities.

**Blocked by:** 01 (Trip Categories persistence, migration, Tauri commands, and VaultState foundation)

**Status:** resolved

- [x] The **Trip** header displays an accessible segmented tab bar (`Canvas` | `Schedule`, showing a subtle tabular entry count on `Schedule`, supporting Arrow-key navigation and `⌘.` / `Ctrl+.` toggle), completely removing the legacy right-hand **Schedule** drawer and obsolete cross-pane canvas-to-drawer pointer drag state while keeping `Add to Day…` popovers working on **Canvas** **Cards**.
- [x] The **`Schedule`** tab renders a sub-header toolbar (`Cards` tray toggle with unscheduled count, trip entry/day summary, and `Export Itinerary` HTML/PDF + backup-ideas popover) above a horizontally scrollable multi-day column board (`Day 1 | Day 2 | Day 3…`) ending with a one-click **`+ Add Day`** control.
- [x] Each Day column supports dragging (and keyboard/button controls) to reorder days, progressive **Sections** (hiding the redundant `All-Day` subheader when a day has no custom **Sections** yet, and revealing section headers + quick-picks `Morning` / `Afternoon` / `Evening` + rename/reorder/delete once custom **Sections** are added), and full drag-and-drop plus click-move reordering of **Schedule Entries** across **Sections** and Days.
- [x] Linked **Schedule Entries** render as rich visual **Card** tiles (photo thumbnail honoring `imageFit`, title, colored **Category** pill, entry notes, expandable **Card** notes preview, clickable source link, edit/move/remove/`Show on Canvas`), while standalone **Schedule Entries** render as clean compact text cards without an image slot and can be created, edited, moved, and deleted inline.
- [x] A collapsible left-hand **`Cards` tray** shows **All `Cards`** by default with scheduled day badges (allowing reuse across days), **Category** filter chips (`All`, Trip **Categories**, `Uncategorized`), an **`Unscheduled`** toggle, quick search, actionable empty states, drag-to-day/section, and a `+` click-to-schedule picker.
- [x] Bidirectional navigation works end-to-end: clicking a **Card**'s day badge on **`Canvas`** switches to **`Schedule`** and scrolls/highlights that **Schedule Entry**; clicking `Show on Canvas` on a scheduled **Card** switches to **`Canvas`** and pans/selects that **Card**, with **Canvas** camera position preserved across normal tab switches.
- [x] Automated Vitest tests cover two-tab switching, removal of the legacy drawer, multi-day column layout, progressive **Sections**, visual linked vs. standalone entries, collapsible **`Cards` tray** filtering/scheduling, `+ Add Day`, bidirectional tab jumps, and `Export Itinerary` controls.

## Comments

- Resolved on `feat/trip-categories-and-schedule-tabs` (`680ee9e`; follow-up polish & code-review fixes in `6f62bad`, `6e4a710`).
