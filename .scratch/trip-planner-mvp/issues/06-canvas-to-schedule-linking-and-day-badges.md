# 06: Canvas-to-Schedule Linking, Day Badges & Safe Card Deletion

**What to build:** Connect **Canvas** **Cards** to **Schedule Entries** non-destructively so travelers can turn visual inspiration into a day-by-day plan without removing backups from the **Canvas**. Users can schedule any **Card** via its dedicated cross-pane drag-to-schedule grip or an "Add to Schedule…" popover, reuse the same **Card** across multiple days or **Sections** with live-linked updates and optional per-entry notes, jump to scheduled days via clickable Day badges on **Cards**, and choose whether deleting a scheduled **Card** removes or detaches its **Schedule Entries**.

**Blocked by:** 02: Custom Svelte DOM Canvas & Text/Link Cards, 05: Collapsible Schedule Drawer, Custom Day Sections & Standalone Entries

**Status:** ready-for-agent

- [ ] Every **Card** provides a dedicated drag-to-schedule grip that drags a compact ghost pill across panes to highlight valid **Section** drop targets in the **Schedule** drawer (and switches days on hovering a Day tab), without interfering with normal **Canvas** dragging.
- [ ] Every **Card** also provides an "Add to Schedule…" popover allowing the user to pick any Day and **Section** (working even when the **Schedule** drawer is collapsed).
- [ ] The same **Card** can be scheduled into multiple days and **Sections**; editing the **Card**'s title, notes, image, or source URL updates all of its linked **Schedule Entries** live.
- [ ] Each linked **Schedule Entry** supports an optional entry-specific note (e.g., *"Check-in 2pm"* on Day 1 and *"Check-out 11am"* on Day 3) that edits independently of the **Card**'s own notes.
- [ ] Scheduled **Cards** remain on the **Canvas** and display a compact Day badge (`Day 1`, `Day 1–3`, or `Day 1, 3`); clicking the badge opens the **Schedule** drawer (if collapsed), switches to that day, and highlights the corresponding entry.
- [ ] Deleting a **Card** that has linked **Schedule Entries** prompts the user to choose between deleting those **Schedule Entries** (`delete_entries`) or keeping them as standalone **Schedule Entries** (`detach_entries`, preserving title and combined notes).
- [ ] Rust **Vault** Service integration tests verify multi-slot linked **Schedule Entries**, live **Card** updates, per-entry notes, and both `delete_entries` and `detach_entries` **Card** deletion modes.
- [ ] Svelte App integration tests verify drag-to-schedule grip drops, "Add to Schedule…" popover, live badge formatting (`Day 1`, `Day 1–3`, `Day 1, 3`) and badge click navigation, per-entry note editing, and the scheduled-**Card** delete confirmation dialog.
