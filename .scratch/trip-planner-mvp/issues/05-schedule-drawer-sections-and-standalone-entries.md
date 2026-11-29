# 05: Collapsible Schedule Drawer, Custom Day Sections & Standalone Entries

**What to build:** Build the collapsible right-hand **Schedule** drawer (with a top-toolbar toggle) showing Day tabs formatted as `Day 1`, `Day 2`, `Day 3` (or `Day 1 · Fri Jun 12` when a **Trip** start date is set). Every day has a permanent non-deletable **All-Day** **Section** plus a "+ Add Section" control supporting custom names and quick-pick chips (*Morning*, *Afternoon*, *Evening*) with rename, reorder, and safe delete. Users can create, edit, and delete standalone **Schedule Entries** directly in any **Section** and drag them to reorder within a **Section** or move across **Sections** and Days.

**Blocked by:** 01: App Shell, Vault Initialization & Trip CRUD

**Status:** ready-for-agent

- [ ] Users can expand and collapse the right-hand **Schedule** drawer from the toolbar or drawer header without disturbing **Canvas** state.
- [ ] Day tabs display `Day N` when the **Trip** has no start date, and include the calculated weekday and calendar date (e.g., `Day 1 · Fri Jun 12`) when a start date is set.
- [ ] Each day displays its permanent **All-Day** **Section** (cannot be deleted) and a "+ Add Section" control offering free-text naming alongside one-click quick-pick chips (*Morning*, *Afternoon*, *Evening*, filtered to names not already present on that day).
- [ ] Users can rename, reorder, and delete custom **Sections** on any day; deleting a non-empty custom **Section** atomically moves all of its **Schedule Entries** into that day's **All-Day** **Section**.
- [ ] Users can add, edit, and delete standalone **Schedule Entries** (title and optional notes, no **Card** required) directly inside any **Section**.
- [ ] Users can drag **Schedule Entries** to reorder them within a **Section**, move them to another **Section** on the same day, or move them to another day (via dragging onto a Day tab or a quick move menu).
- [ ] Rust **Vault** Service integration tests verify permanent **All-Day** protection, custom **Section** CRUD/reordering/safe-delete migration, and standalone **Schedule Entry** CRUD/reordering/cross-day moves.
- [ ] Svelte App integration tests verify drawer toggle, optional date formatting, "+ Add Section" free-text and quick-pick chips, **Section** rename/reorder/safe-delete, and standalone entry creation and drag reordering.
