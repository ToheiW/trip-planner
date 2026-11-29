# Visual Trip Canvas & Scheduler — MVP Specification

Status: ready-for-agent

## Problem Statement

Planning a trip usually starts with scattered visual inspiration — screenshots from Instagram and TikTok, hotel photos, restaurant links, ferry timetables, and rough packing notes — spread across camera rolls, browser tabs, and text documents. Traditional itinerary apps force travelers into rigid, form-heavy timelines too early, while generic whiteboard tools make it painful to turn messy visual brainstorming into a clean, day-by-day plan you can actually reference offline on your phone while traveling.

## Solution

Build an offline-first macOS desktop application that pairs an infinite visual **Canvas** with a collapsible day-by-day **Schedule** drawer and one-click **Itinerary** export. Travelers paste or drop screenshots, photos, links, and notes directly onto a **Canvas**, organize options visually inside auto-sizing nested **Groups** (such as *Siquijor* → *Stay*, *Restaurants*, *Places*), highlight favorite **Cards** by resizing them, schedule winning **Cards** (or standalone logistics) into flexible per-day **Sections**, and export a self-contained offline HTML or print-ready PDF **Itinerary** for AirDrop and airplane-mode reference.

## User Stories

### Vault & Trip Management

1. As a traveler, I want all of my **Trips** and saved images stored in a single user-visible **Vault** on my Mac, so that everything works 100% offline and I can easily inspect or back up my data with standard macOS tools.
2. As a traveler, I want to create a new **Trip** with a title, an optional start date, and a number of days (defaulting to 3), so that I can start brainstorming even before booking fixed travel dates.
3. As a traveler, I want to see all of my **Trips** in a left sidebar and switch between them instantaneously, so that I can plan multiple upcoming getaways without clutter.
4. As a traveler, I want to edit a **Trip**'s title, start date, or duration later, so that my plan evolves cleanly once flights are confirmed.
5. As a traveler, I want to delete a **Trip** after a confirmation prompt (cleaning up its database records and stored images), so that I never lose a trip by accident or leave orphaned files behind in my **Vault**.

### Canvas Navigation & Toolbar

6. As a traveler, I want an infinite dot-grid **Canvas** with smooth macOS trackpad two-finger panning and pinch-to-zoom, so that exploring a large collection of travel ideas feels fluid and tactile.
7. As a traveler, I want a clean top toolbar with quick actions to add a blank **Card**, import images via the macOS file picker, add a **Group**, zoom in/out or fit all content to view, toggle the **Schedule** drawer, and delete the selected item, so that common canvas actions are always one click away.
8. As a traveler, I want each **Trip** to remember its last **Canvas** pan and zoom position (fitting all content on first open), so that switching between **Trips** puts me right back where I left off.

### Inspiration Capture & Cards

9. As a traveler, I want to press `Cmd+V` on an empty **Canvas** with a screenshot or photo in my clipboard to immediately save the image into my **Vault** and spawn an image **Card**, so that capturing inspiration from social media or websites is effortless and never depends on fragile scrapers.
10. As a traveler, I want to press `Cmd+V` on an empty **Canvas** with a URL to spawn a link **Card** (pre-filled with a readable default title derived from the domain), so that I can drop booking or restaurant links onto the board quickly.
11. As a traveler, I want to press `Cmd+V` on an empty **Canvas** with plain text to spawn a text-note **Card**, so that I can capture quick ideas, recommendations, or packing notes without needing an image.
12. As a traveler, I want to drag image files from macOS Finder onto the **Canvas** or choose images through a native macOS file picker to create image **Cards**, so that I can import photos saved on disk just as easily as clipboard screenshots.
13. As a traveler, I want to press `Cmd+V` with an image or URL while an existing **Card** is selected (and not actively typing in a text field) to attach or replace that **Card**'s image or source URL, so that I can pair a pasted screenshot with its Instagram or Google Maps link onto one **Card**.
14. As a traveler, I want every **Card** to support optional title, notes, clickable source URL, and image fields in one unified model, so that image-only, link-only, text-only, and rich combined **Cards** all work seamlessly.
15. As a traveler, I want **Cards** on the **Canvas** to stay visually clean in read mode until I double-click or click an edit control to modify their title, notes, URL, image, or image fit mode, so that the board stays uncluttered for visual comparison.
16. As a traveler, I want clicking a **Card**'s source URL to open it in my default macOS browser, so that I can jump straight back to a booking page, restaurant listing, or social post when needed.
17. As a traveler, I want newly created **Cards** to start at a normalized default width and capped thumbnail height regardless of source image resolution or aspect ratio, so that a tall phone screenshot or 4K photo never randomly dwarfs smaller images next to it.
18. As a traveler, I want to toggle an individual **Card**'s image between Fill (clean cropped preview, default) and Fit (full uncropped image within the preview box), so that text-heavy screenshots or boarding passes remain legible without distorting the layout.
19. As a traveler, I want to click a **Card**'s image to open a full-resolution lightbox preview, so that I can inspect fine details or small text on screenshots without bloating the **Canvas**.
20. As a traveler, I want to manually resize any **Card** using a corner resize handle (within sensible min/max bounds), so that I can intentionally scale up front-runner hotels or must-do spots to visually highlight them as more important.
21. As a traveler, I want unused image files to be removed from the **Vault** when a **Card** is deleted or its image is replaced, so that my **Vault** does not accumulate orphaned media.

### Nested Auto-Layout Groups

22. As a traveler, I want to create labeled, color-coded pastel **Groups** on the **Canvas** and freely position top-level **Groups** and loose **Cards** anywhere on the board, so that I can visually separate regions, categories, or logistics.
23. As a traveler, I want to nest **Groups** inside parent **Groups** to any depth (for example, *Siquijor* containing *Stay*, *Restaurants*, and *Places*), with **Cards** remaining leaf items, so that complex multi-stop trips stay cleanly structured.
24. As a traveler, I want **Groups** to automatically lay out their child **Cards** and sub-**Groups** in a tidy, padded wrapping flow and auto-size around their contents (including reflowing smoothly when I manually resize a **Card**), so that I never have to babysit overlapping boxes or manually resize parent **Groups**.
25. As a traveler, I want an optional horizontal wrap-width handle on top-level **Groups**, so that I can control how many **Cards** sit per row before wrapping while height continues to auto-fit.
26. As a traveler, I want to drag **Cards** and sub-**Groups** to reorder them inside a **Group**, move them into another **Group**, or drag them out onto the root **Canvas**, with safeguards preventing a **Group** from being dropped into itself or its own descendants.
27. As a traveler, I want deleting a **Group** to safely promote its direct children (sub-**Groups** and **Cards**) up one level (to its parent **Group** or the root **Canvas**), so that reorganizing **Groups** never accidentally destroys my saved inspiration.

### Schedule, Days, Custom Sections & Schedule Entries

28. As a traveler, I want a collapsible right-hand **Schedule** drawer with tabs for each day (`Day 1`, `Day 2`, `Day 3`, or `Day 1 · Fri Jun 12` when a start date is set), so that I can focus on full-screen brainstorming or plan my itinerary side-by-side.
29. As a traveler, I want every day in the **Schedule** to start with a permanent **All-Day** **Section** by default, so that hotels, rentals, and full-day activities have a natural home without being forced into a morning or afternoon slot.
30. As a traveler, I want a "+ Add Section" control on each day to create custom-named **Sections** per day (with free-text naming plus one-click quick-pick chips for *Morning*, *Afternoon*, and *Evening*), so that each day can be as coarse or granular as my trip requires.
31. As a traveler, I want to rename, reorder, and delete custom **Sections** on any day — with deleting a non-empty **Section** safely moving its **Schedule Entries** into that day's **All-Day** **Section** — so that reshaping a day's structure never loses planned items.
32. As a traveler, I want to schedule a **Card** either by dragging its dedicated drag-to-schedule grip into any visible **Section** in the **Schedule** drawer or by clicking an "Add to Schedule…" popover on the **Card** to choose any Day and **Section**, so that scheduling is tactile when the drawer is open and still effortless when collapsed without risking accidental drops while moving **Cards** on the **Canvas**.
33. As a traveler, I want scheduled **Cards** to stay on the **Canvas** with a clickable Day badge (such as `Day 1`, `Day 1–3`, or `Day 1, 3`) that jumps the **Schedule** drawer to that day, so that unpicked **Cards** remain visible as backups and I can see at a glance what is already planned.
34. As a traveler, I want to schedule the same **Card** across multiple days or **Sections** (for example, the same resort across Days 1, 2, and 3) with live-linked updates when I edit the **Card**, so that multi-day stays and repeated stops stay in sync without duplicating **Cards**.
35. As a traveler, I want to add an optional entry-specific note on any linked **Schedule Entry** (such as *"Check-in 2pm"* on Day 1 and *"Check-out 11am"* on Day 3), so that repeated **Cards** can carry day-specific context.
36. As a traveler, I want to create standalone **Schedule Entries** directly inside any **Section** of the **Schedule** drawer (without first creating a **Canvas** **Card**), so that simple logistics like *"Flight arrives 10:30am"* take seconds to record.
37. As a traveler, I want a confirmation choice when deleting a **Card** that is linked to one or more **Schedule Entries** — letting me either delete those **Schedule Entries** or detach them into standalone **Schedule Entries** — so that cleaning up the **Canvas** never silently breaks my **Schedule**.
38. As a traveler, I want to drag **Schedule Entries** inside the **Schedule** drawer to reorder them within a **Section**, move them across **Sections** on the same day, or move them to another day (via dragging onto a Day tab or a quick move menu), so that iterating on the itinerary feels effortless.
39. As a traveler, I want to reorder whole days in the **Schedule** (moving all of a day's **Sections** and **Schedule Entries** together and automatically updating displayed dates and **Card** Day badges), so that swapping Day 2 and Day 3 for weather or logistics takes a single action.
40. As a traveler, I want a safety prompt when shortening a **Trip**'s duration while the trimmed day(s) contain **Schedule Entries** — letting me move those entries into the last remaining day's **All-Day** **Section** or delete them — so that reducing trip length never silently discards plans.

### Shareable Itinerary Export

41. As a traveler, I want to export my **Trip**'s **Schedule** into a single self-contained, mobile-friendly offline HTML **Itinerary** via a native macOS Save dialog (with downscaled, compressed base64 thumbnails, notes, per-entry notes, and clickable source URLs), so that I can AirDrop it to my phone and use it reliably in airplane mode.
42. As a traveler, I want an optional "Include unscheduled backup ideas" toggle in the export dialog (off by default) that appends unscheduled **Canvas** **Cards** grouped hierarchically by their **Group** nesting, so that I still have backup restaurants or activities offline if a planned spot is closed.
43. As a traveler, I want to export a print-ready PDF **Itinerary** rendered from the same clean layout with print-friendly page breaks and typography via macOS native print/PDF support, so that I can share or print a polished copy without maintaining a separate document style.

## Implementation Decisions

### Platform & Architecture

- **Desktop runtime**: Tauri v2 targeting macOS, combining a Rust backend (persistence, media file lifecycle, HTML **Itinerary** generation, native dialogs) with a Svelte + TypeScript + Tailwind CSS frontend.
- **Single visible Vault (ADR-0001)**: All **Trips** live under one user-visible **Vault** directory (defaulting to `~/TripVault/`, designed for future configurability) containing a single bundled SQLite database and per-**Trip** media asset directories (`assets/<trip-id>/`). Originals are stored untouched on disk; image deletion/replacement cleans up unreferenced files.
- **Custom Svelte DOM Canvas (ADR-0002)**: Build the **Canvas** directly in Svelte using GPU-accelerated CSS transforms (`translate3d` / `scale`), a zoom-tracked CSS dot grid, and Pointer Events instead of Svelte Flow or a Canvas/WebGL library. This provides a single Svelte state source of truth backed by SQLite, native CSS Flexbox/Grid auto-sizing and reflow for nested **Groups** (including manually resized **Cards**), clean cross-pane pointer handling for drag-to-schedule, and tuned macOS trackpad pan/pinch-zoom (`wheel` + `ctrlKey` pinch handling).

### Core Modules & Boundaries

- **Rust Vault Service (backend application facade)**: Owns SQLite schema migrations, transactional domain operations, asset ingestion/cleanup, and **Itinerary** HTML export. Parameterized by a **Vault** root path so production uses the user's **Vault** and integration tests run directly against temporary **Vault** directories. Thin Tauri command handlers delegate 1:1 to this facade.
- **Typed Frontend Transport & Platform Adapter**: All frontend calls to Rust IPC and native OS surfaces (system clipboard read, native macOS file picker, native Save dialog, open-external-URL, native Print/PDF trigger) flow through a single typed adapter interface, enabling full frontend testing against an in-memory adapter.
- **Canvas State & Interaction Controller**: Manages camera state (`pan_x`, `pan_y`, `zoom`), selection, clipboard `Cmd+V` routing (empty **Canvas** vs. selected **Card** when no text input has focus), Finder file drop handling, drag-and-drop **Group** reparenting with cycle detection, manual **Card** corner resizing, top-level **Group** wrap-width resizing, and the image Lightbox.
- **Schedule State & Drawer Controller**: Manages active day selection, whole-day reordering, per-day **Section** lifecycle, **Schedule Entry** creation/reordering/moving, drag-to-schedule drop targets, and derived **Card** Day-badge summaries.
- **Itinerary Exporter**: Rust module generating one responsive, self-contained HTML document from a **Trip**'s **Schedule** (and optional unscheduled **Cards** grouped by **Group** hierarchy). Downscales and JPEG-compresses images (max ~800px wide) into base64 data URIs for compact offline HTML; shares the exact same template with `@media print` CSS for macOS native WebKit Print/PDF export.

### Data Model & Domain Invariants

- **Trips**: `id`, `title`, optional `start_date`, persisted camera state (`camera_x`, `camera_y`, `camera_zoom`), timestamps. Day count is derived from the **Trip**'s ordered **Schedule** days (initialized to 3 days by default on creation).
- **Groups**: `id`, `trip_id`, optional `parent_group_id` (self-referencing FK for arbitrary nesting depth), `title`, `color`, `sort_order` (for ordering within a parent **Group**), optional `pos_x` / `pos_y` and optional `wrap_width` (used for root-level **Groups** floating on the **Canvas**).
  - *Invariant*: Reparenting rejects cycles (a **Group** cannot become its own ancestor).
  - *Invariant*: Deleting a **Group** atomically promotes its direct child **Groups** and **Cards** to its `parent_group_id` (or root **Canvas** if top-level, assigning sensible non-overlapping positions near the deleted **Group**'s location).
- **Cards**: `id`, `trip_id`, optional `group_id`, `sort_order` (within a **Group**), optional `title`, optional `notes`, optional `source_url`, optional `image_path`, `image_fit` (`fill` default or `fit`), `pos_x` / `pos_y` (used when loose on the root **Canvas**), `width`, `image_height` (normalized defaults on creation; persisted when manually resized within min/max bounds), timestamps.
  - *Invariant*: **Cards** are always leaf items and cannot contain other **Cards** or **Groups**.
  - *Invariant*: Deleting a **Card** requires an explicit mode (`delete_entries` or `detach_entries`) whenever linked **Schedule Entries** exist; detaching copies the **Card**'s resolved title and combines notes into standalone **Schedule Entries** with `card_id = NULL` before deleting the **Card**.
- **Schedule Days**: `id`, `trip_id`, `sort_order`. Reordering days updates `sort_order` atomically so all child **Sections** and **Schedule Entries** move with their day. Trimming days when trimmed day(s) contain **Schedule Entries** requires an explicit mode (`move_to_last_day_all_day` or `delete_entries`).
- **Sections**: `id`, `day_id`, `name`, `is_default_all_day` (boolean), `sort_order`.
  - *Invariant*: Every day has exactly one permanent `is_default_all_day = true` **Section** (cannot be deleted). Deleting any custom **Section** atomically reassigns its **Schedule Entries** to that day's **All-Day** **Section** before removing the **Section**.
- **Schedule Entries**: `id`, `section_id`, optional `card_id` (nullable FK to **Cards**), optional `title` (used for standalone entries), optional `notes` (standalone notes, or optional per-entry note when linked to a **Card**), `sort_order`.
  - *Invariant*: A **Schedule Entry** is either linked (`card_id` set; displays live **Card** title/image/notes/URL plus optional entry-specific note) or standalone (`card_id` null; displays its own title and optional notes). The same `card_id` may appear in multiple **Schedule Entries** across days and **Sections**.

### Specific Interaction Contracts

- **Drag-to-Schedule vs. Canvas Drag**: Dragging a **Card** body repositions/reparents it on the **Canvas**; dragging the **Card**'s dedicated schedule grip starts a cross-pane drag ghost that highlights valid **Section** drop targets in the **Schedule** drawer (or Day tabs to switch days on hover).
- **Card Day Badges**: Computed from all **Schedule Entries** linked to a **Card**, sorted by day order and formatted compactly (e.g., `Day 1`, `Day 1–3` for contiguous ranges, `Day 1, 3` for non-contiguous days). Clicking a badge opens the **Schedule** drawer (if collapsed), switches to the first scheduled day, and briefly highlights the entry.
- **Quick-Pick Sections**: Clicking "+ Add Section" inside a day offers a free-text input alongside one-click suggestion chips (*Morning*, *Afternoon*, *Evening*) filtered to names not already present on that day.
- **Paste Routing**: Global `Cmd+V` handler inspects focus first — if an input/textarea is focused, native text paste runs untouched; otherwise, if a **Card** is selected and clipboard contains an image or URL, it attaches/replaces on that **Card**; otherwise it spawns a new **Card** near the center of the current **Canvas** view.

## Testing Decisions

- **What makes a good test**: Tests verify observable external behavior and domain invariants (persisted state, disk assets, rendered DOM behavior, exported HTML output) rather than private helper functions, SQL query internals, or component implementation details.
- **Backend Seam — Rust Vault Service integration tests**: Every backend behavior is tested through the single Rust **Vault** Service facade against a real temporary **Vault** directory and real SQLite database (zero mocks). Covers:
  - **Trip**, **Group**, **Card**, **Schedule** Day, **Section**, and **Schedule Entry** CRUD & invariants
  - Image ingestion into per-**Trip** asset directories and orphan cleanup on replace/delete
  - Nested **Group** cycle rejection and safe promote-on-delete
  - Whole-day reordering, non-empty day trimming modes, custom **Section** safe-delete into **All-Day**, and scheduled **Card** delete (`delete_entries` vs. `detach_entries`)
  - Offline HTML **Itinerary** generation (chronological ordering, base64 image downscaling/embedding, clickable URLs, per-entry notes, and the optional hierarchical Backup Ideas appendix)
- **Frontend Seam — Svelte App integration tests**: Render the real Svelte application against a single swappable typed backend/platform adapter (in-memory backend + stubbed OS dialogs/clipboard) to verify external user flows:
  - **Canvas** pan/zoom, `Cmd+V` routing (empty **Canvas** vs. selected **Card** vs. active text input), **Group** drag-in/drag-out nesting & auto-layout reflow, **Card** manual corner resizing, Fill/Fit toggle, and Lightbox
  - Drag-to-schedule grip & "Add to Schedule…" popover, clickable Day badge navigation, per-day **Section** add/rename/reorder/safe-delete, whole-day reordering, and destructive confirmation prompts
- **Native macOS smoke checklist**: A brief manual verification pass for OS-native surfaces outside headless tests (Finder file drag-drop, native macOS file picker and Save sheet, system clipboard binary image read, and macOS Print-to-PDF sheet).
- **Prior art**: Greenfield repository — these two high-level seams establish the project's testing baseline.

## Out of Scope

- Interactive maps, geocoding, or GPX track rendering.
- Automatic social media (Instagram, TikTok) or third-party webpage scraping / link unfurling.
- Real-time multiplayer editing, user accounts, or built-in cloud sync (users may sync `~/TripVault/` externally if desired).
- Structured **Card** tags and interactive checklist **Cards** (deferred to v2).
- **Trip** duplication and archiving (deferred to v2).
- Full multi-step Undo/Redo across SQLite and disk assets (deferred to v1.1; mitigated in v1 by confirmation dialogs on destructive actions and safe promote/move defaults).
- Cross-platform builds (Windows/Linux) and native mobile apps (mobile reference is served by the offline HTML **Itinerary**).

## Further Notes

- **Canonical terminology**: Follow `GLOSSARY.md` consistently in UI copy, Rust types, TypeScript types, and tests (**Vault**, **Trip**, **Canvas**, **Group**, **Card**, **Schedule**, **Section**, **Schedule Entry**, **Itinerary**).
- **Architecture Decision Records**: Grounded in ADR-0001 (single user-visible **Vault** with one SQLite database) and ADR-0002 (Custom Svelte DOM **Canvas** instead of Svelte Flow).
- **Visual Direction**: Reference `images/ui_mock.png` — open, tactile dot-grid **Canvas**, soft pastel nested **Group** containers, crisp white photo **Cards** with subtle elevation, clean macOS top toolbar, left **Trip** sidebar, collapsible right **Schedule** drawer, and prominent blue export action.
