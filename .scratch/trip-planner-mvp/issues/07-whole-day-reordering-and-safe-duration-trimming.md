# 07: Whole-Day Reordering & Safe Trip Duration Trimming

**What to build:** Let travelers rearrange entire days in one move and safely shorten a **Trip**'s duration without losing planned entries. Dragging Day tabs in the **Schedule** drawer reorders whole days atomically (moving all **Sections** and **Schedule Entries** with their day and updating displayed calendar dates and **Card** Day badges), and reducing a **Trip**'s day count when trimmed days contain **Schedule Entries** prompts the user to either rescue those entries into the last remaining day's **All-Day** **Section** or delete them.

**Blocked by:** 05: Collapsible Schedule Drawer, Custom Day Sections & Standalone Entries

**Status:** ready-for-agent

- [ ] Users can drag Day tabs in the **Schedule** drawer to reorder whole days; all **Sections** and **Schedule Entries** belonging to each day move with it atomically.
- [ ] After reordering days, displayed day numbers (`Day 1`, `Day 2`, ...), optional calendar dates (`Fri Jun 12`), and any linked **Card** Day badges update immediately to reflect the new order.
- [ ] Users can increase a **Trip**'s day count cleanly (appending new days initialized with a permanent **All-Day** **Section**).
- [ ] Shortening a **Trip**'s day count when all trimmed days are empty removes those days directly; when any trimmed day contains **Schedule Entries**, the app prompts the user to choose between moving those entries into the last remaining day's **All-Day** **Section** (`move_to_last_day_all_day`) or deleting them (`delete_entries`).
- [ ] Rust **Vault** Service integration tests verify atomic whole-day reordering (preserving nested **Sections** and **Schedule Entries** order) and both safe duration-trimming modes.
- [ ] Svelte App integration tests verify dragging Day tabs to reorder days, date label updates, and the non-empty duration-trim confirmation prompt for both rescue and delete paths.
