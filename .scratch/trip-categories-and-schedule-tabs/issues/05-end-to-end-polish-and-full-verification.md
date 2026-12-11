# 05: End-to-end integration, live sync, UI craft polish, and full verification

**What to build:** Perform the final integration pass across **`Canvas`**, **`Schedule`**, **Categories**, `trip-planner-mcp`, and `Itinerary` export after Tickets 02–04 have landed: ensure seamless cross-feature behavior (shared **Category** palette usage across `Canvas` and `Schedule`, external MCP live-refresh across both tabs without clobbering active interactions, removal of any leftover legacy drawer dead code), verify all Operate-mode craft details from `design-brief.md`, and bring every typecheck, test suite, and build cleanly green.

**Blocked by:** 02 (Canvas Category pills, inline manager, and spotlight filtering), 03 (Two-tab Canvas/Schedule shell, multi-day visual Schedule board, and collapsible Cards tray), 04 (MCP Category tools and Itinerary HTML/PDF Category badges)

**Status:** resolved

- [x] **`Canvas`** **Cards**, **`Schedule`** visual entry tiles, and **`Schedule`** tray items all share the single **Category** pill style module with consistent ≥4.5:1 contrast, clean overflow-escaping popovers, keyboard focus rings, and zero orphaned legacy `SchedulePanel` code or unused CSS/state.
- [x] External SQLite commits (simulating `trip-planner-mcp` creating/renaming/deleting a **Category**, categorizing a **Card**, or modifying the **Schedule**) live-refresh both **`Canvas`** and **`Schedule`** tabs cleanly, deferring while inline edits or drags are active and clearing stale filters if an active **Category** is deleted externally.
- [x] End-to-end integration tests exercise the complete user journey: categorizing **Cards** on **`Canvas`**, spotlight-filtering by **Category**, switching to **`Schedule`**, filtering the **`Cards` tray**, scheduling and reordering **Cards** across days and progressive **Sections**, adding a day, jumping back to **`Canvas`** via `Show on Canvas`, and exporting an **Itinerary** containing **Category** pills.
- [x] All workspace checks pass cleanly with zero errors: `npm run check`, `npm test`, `npm run build`, and `cargo test --workspace`.

## Comments

- Resolved on `feat/trip-categories-and-schedule-tabs` (`6f62bad`; code-review fixes merged in `6e4a710`; all feature commits: `207c79a`, `a58d1a1`, `680ee9e`, `ecebfd3`, `6f62bad`, `6e4a710`).
