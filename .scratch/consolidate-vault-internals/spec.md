# Consolidate Vault Internals Around Atomic Trip Snapshots

Status: ready-for-agent

## Problem Statement

A traveler relies on their **Vault** to safely store every **Trip**, its **Canvas** of **Cards** and **Groups**, its **Schedule**, and its saved images, and to produce accurate **Itineraries** on demand. Today, the backend **Vault** implementation concentrates every persistence concern into one large flat module with several structural weaknesses that threaten reliability, consistency, and maintainability:

- Deleting a **Card** removes its saved image file from disk *before* SQLite commits the deletion. If the commit fails, the process crashes mid-commit, or a concurrent reader inspects the **Trip** before commit completes, a live **Card** can be left pointing to a permanently deleted image. Conversely, replacing an image or deleting a **Trip** propagates post-commit filesystem cleanup errors as failures even though SQLite has already committed the change.
- Generating an **Itinerary** acquires multiple separate database locks across **Trip** metadata, **Schedule**, **Cards**, and **Groups**, allowing concurrent changes to produce a torn **Itinerary** that disagrees between its header, daily **Schedule**, and unscheduled **Cards**.
- Untitled **Cards** follow inconsistent display rules: detaching a linked **Schedule Entry** and viewing the **Schedule** fall back through the **Card**'s source URL to `"Untitled Card"`, whereas **Itinerary** rendering skips the source URL, falls back to `"Untitled"`, and lets a whitespace-only **Card** title mask a fallback title.
- Reading a **Trip**'s **Schedule** runs nested N+1 SQL queries (one query per day and one per **Section**, plus duplicate **Card** loading during snapshots) and executes non-transactionally when loading **Schedule** days directly, while multi-statement writes and schema migrations also run outside transactions without a SQLite busy timeout.
- Moving **Cards** and moving **Groups** duplicate nearly identical reparenting and sibling-reindexing logic across dozens of repeated database lock blocks, and several **Card** coordinate writes omit the finite-number checks enforced everywhere else.

## Solution

Reorganize the backend **Vault** into focused private submodules behind the existing public **Vault** facade, centered on shared lock/transaction helpers, flat constant-query **Trip** reads, one atomic full-**Trip** snapshot powering both active **Trip** loading and **Itinerary** rendering, strictly post-commit best-effort asset cleanup, and shared domain rules for reparenting and **Card** titles.

For travelers, saved **Card** images can never be lost to a failed delete, **Itineraries** always reflect one consistent snapshot of the **Trip** with titles matching the **Schedule** view, multi-day **Trips** load in a small constant number of queries without tearing, and existing **Vaults** open with zero schema migration risk. For maintainers, all locking, transaction boundaries, post-commit asset effects, **Canvas** reparenting, and **Card** title rules each live in one place behind a stable public **Vault** and command surface.

## User Stories

### Atomic Snapshots & Itinerary Consistency

1. As a traveler, I want opening or switching a **Trip** to load its **Canvas** (**Cards** and **Groups**) and **Schedule** from one consistent database transaction, so that both views always agree even if data changes concurrently.
2. As a traveler, I want generating an **Itinerary** (both with and without unscheduled **Cards**) to read the **Trip** title, start date, **Schedule**, **Cards**, and **Groups** from a single consistent transaction, so that concurrent edits cannot produce a mismatched **Itinerary**.
3. As a traveler, I want loading a **Trip**'s **Schedule** days directly to also run inside a consistent read transaction, so that days, **Sections**, and **Schedule Entries** cannot be observed mid-update.
4. As a traveler, I want requesting an **Itinerary** for a missing **Trip** to return the same clear not-found error format as every other **Trip** operation, so that error reporting stays predictable.
5. As a traveler, I want multi-day **Trips** with many **Sections** and **Schedule Entries** to load their **Schedule**, snapshot, and **Itinerary** in a constant number of SQL queries rather than issuing a query per day and per **Section**, so that larger **Trips** stay fast.
6. As a traveler, I want linked **Cards** inside a **Trip** snapshot to be hydrated once from the snapshot's **Card** set rather than loaded repeatedly per **Schedule Entry**, so that **Cards** reused across many days do not multiply database work.

### Unified Card & Schedule Entry Title Rules

7. As a traveler, I want a **Card** with a non-blank title to display that title consistently across the **Schedule**, detached **Schedule Entries**, and generated **Itineraries**, so that my labels never change unexpectedly between views.
8. As a traveler, I want a URL-only **Card** (blank or missing title, non-blank source URL) to fall back to its source URL in both detached **Schedule Entries** and generated **Itineraries** (both scheduled entries and unscheduled **Cards**), so that clipped links remain recognizable everywhere.
9. As a traveler, I want a **Card** with neither a title nor a source URL (such as a photo-only **Card**) to fall back consistently to `"Untitled Card"` in detached **Schedule Entries** and generated **Itineraries**, so that fallback wording matches the app UI.
10. As a traveler, I want a **Card** whose title contains only whitespace to be treated as blank rather than masking its source URL or `"Untitled Card"` fallback in an **Itinerary**, so that blank titles never appear broken.
11. As a traveler, I want a standalone **Schedule Entry** with no linked **Card** to continue using its own non-blank title and fall back to `"Untitled"` (rather than `"Untitled Card"`) in an **Itinerary**, so that standalone plans are never mislabeled as **Cards**.

### Safe Asset Lifecycle & Post-Commit Cleanup

12. As a traveler, I want deleting a **Card** with an attached image to delete the image file from disk only after SQLite successfully commits the deletion, so that a failed or rolled-back delete can never leave a live **Card** with a broken missing image.
13. As a traveler, I want concurrent readers inspecting a **Trip** or generating an **Itinerary** while a **Card** is being deleted never to observe a live **Card** whose backing image file has already been unlinked, so that **Itinerary** image embedding stays reliable.
14. As a traveler, I want an image file that is still referenced by another **Card** never to be unlinked when one **Card** is deleted or has its image replaced, so that shared assets remain intact.
15. As a traveler, I want replacing a **Card**'s image to write the new file before updating SQLite and clean up the old unreferenced file only after SQLite commits, so that a failed write or failed DB update leaves the previous image intact.
16. As a traveler, I want deleting a **Card**, replacing a **Card**'s image, or deleting a **Trip** to succeed once SQLite has committed even if removing an old asset file or directory on disk encounters a missing file or transient filesystem error, so that already-committed changes never report false failure.
17. As a traveler, I want creating a **Trip** to prepare its per-**Trip** asset directory before committing the database transaction (cleaning up the empty directory if the commit rolls back), so that a filesystem error cannot fail **Trip** creation after the **Trip** has already been saved in SQLite.

### Canvas Reparenting, Coordinate Safety & Transactional Integrity

18. As a traveler, I want moving a **Card** or a **Group** into a **Group**, reordering siblings inside a **Group**, or extracting an item back to the root **Canvas** to obey identical ordering, same-**Trip**, and reindexing rules, so that **Canvas** nesting behaves predictably.
19. As a traveler, I want moving a **Group** into itself or any of its descendants to remain rejected without altering existing **Group** or **Card** positions, so that circular nesting remains impossible.
20. As a traveler, I want **Card** creation, image-**Card** creation, and **Card** position updates to reject non-finite (`NaN` or infinite) coordinates just like **Group** and move operations already do, so that invalid geometry can never be persisted to the **Vault**.
21. As a traveler, I want multi-statement **Vault** writes (such as creating or renaming **Sections**, creating or updating **Schedule Entries**, attaching images, and deleting **Trips**) to execute inside SQLite transactions, so that partial writes cannot occur on failure.
22. As a traveler, I want opening a **Vault** to configure a SQLite busy timeout and apply each pending schema migration inside its own transaction, so that brief lock contention waits cleanly instead of failing immediately and a crash mid-migration cannot leave half-applied tables.

### Compatibility & Maintainability

23. As a traveler, I want my existing **Vault** database and saved images to open and work identically with zero schema migrations or data loss, so that upgrading is seamless.
24. As a traveler, I want all existing **Trip**, **Canvas**, **Schedule**, and **Itinerary** workflows to preserve their behavior, payloads, and error messages across the desktop app, so that nothing breaks during internal cleanup.
25. As a maintainer, I want the **Vault** implementation organized into focused private submodules behind the existing public **Vault** facade, so that database locking, asset cleanup, **Trip** snapshots, **Canvas** rules, and **Schedule** queries can evolve independently without editing a 4,000-line monolith.
26. As a maintainer, I want all **Vault** database access routed through shared lock and transaction helpers that structurally separate transaction execution from post-commit asset cleanup, so that new mutations cannot accidentally repeat manual lock boilerplate or delete files before commit.
27. As a maintainer, I want **Itinerary** HTML rendering expressed as a pure snapshot-driven function invoked by the thin `VaultService::export_itinerary_html` facade method, so that **Itinerary** logic stays decoupled from SQL queries and lock management while preserving the existing public API.
28. As a maintainer, I want tests to verify post-commit asset safety, concurrent **Itinerary** snapshot isolation, shared **Card** title resolution, and constant (`O(1)`) query-count scaling through the public **Vault** interface, so that regressions are caught without coupling tests to private submodules.

## Implementation Decisions

### Public Surface & Wire Compatibility

- Keep the existing public `VaultService` method signatures, public domain/input/error types, and all 37 **Vault** Tauri commands and serialized contracts completely unchanged. Do not collapse commands or modify the frontend persistence boundary as part of this effort.
- Keep the SQLite schema completely untouched with zero new migration files, preserving exact compatibility with existing **Vaults** and ADR-0001's single-**Vault** SQLite layout.

### Private Submodule Architecture

- Convert the monolithic **Vault** module into a module directory whose root facade re-exports the exact same public symbols (`VaultService`, domain types, input types, `VaultError`, and mode enums) so external callers remain unaffected.
- Organize internals into private submodules by responsibility:
  - **Database (`db`)**: Owns `Mutex<Connection>` acquisition, `PRAGMA foreign_keys = ON`, `PRAGMA journal_mode = WAL`, a sensible `PRAGMA busy_timeout` (e.g., 5 seconds), transactional per-migration execution in `run_migrations`, and shared read/write execution helpers (`with_read` / `with_read_tx` / `with_tx`) that eliminate repeated manual `.lock()` boilerplate.
  - **Assets (`assets`)**: Owns per-**Trip** asset directory creation, pre-commit asset writes with rollback removal on DB error, unreferenced-asset checks inside the transaction, and a post-commit effect collector executed strictly *after* SQLite `commit()`.
  - **Trips & Snapshots (`trips`)**: Owns **Trip** CRUD, camera updates, and the single transactional full-**Trip** snapshot loader.
  - **Canvas (`canvas`)**: Owns **Card** and **Group** CRUD, shared **Card** display-title resolution, uniform finite-coordinate validation, and one shared reparenting helper backing both `move_card` and `move_group`.
  - **Schedule (`schedule`)**: Owns flat trip-scoped **Schedule** reads and transactional day/**Section**/**Schedule Entry** mutations.
  - **Types (`types`)**: Owns the public domain structs, input structs, mode enums, `VaultError`, and crate-internal full-**Trip** snapshot type.

### Atomic Full-Trip Snapshot & Flat Queries

- Introduce a crate-internal transactional full-**Trip** snapshot struct holding `trip`, `cards`, `groups`, and `schedule_days` loaded in a single SQLite read transaction.
- Power `get_trip_snapshot` from this internal snapshot by projecting `{ cards, groups, schedule_days }` into the unchanged serialized `TripSnapshot` wire payload.
- Replace nested N+1 **Schedule** loading (`1 + D + S` queries) with flat trip-scoped queries (days for trip, **Sections** joined to days for trip, and **Schedule Entries** joined to **Sections** and days for trip), assembled into nested `ScheduleDay` / `Section` / `ScheduleEntry` structures in Rust.
- When building a full **Trip** snapshot, hydrate `ScheduleEntry.linked_card` in memory from the snapshot's loaded **Cards** map rather than joining and deserializing **Cards** a second time per entry. When `get_trip_schedule_days` is called standalone, run its flat **Schedule** read inside a read transaction so days, **Sections**, and entries reflect one consistent snapshot.
- Replace the per-trimmed-day query loop in `update_trip` with a single set-based query or clean transactional read inside the existing `update_trip` transaction.

### Itinerary Boundary & Shared Title Rule

- Keep `VaultService::export_itinerary_html` as a thin public wrapper that loads one atomic internal full-**Trip** snapshot (even when unscheduled **Cards** are excluded, keeping one consistent read path) and delegates rendering to a pure snapshot-driven function in the **Itinerary** module.
- Because the internal snapshot loads the **Trip** row directly by ID, standardize `export_itinerary_html`'s missing-**Trip** error to `"Trip {trip_id} not found"`, matching every other **Trip** operation.
- Define one shared **Card** display-title helper in the **Vault** (`canvas`) module and reuse it in both `delete_card(DetachEntries)` and **Itinerary** rendering: trim and pick non-blank `card.title`, else non-blank `card.source_url`, else `"Untitled Card"`.
- In **Itinerary** rendering, use the shared **Card** title helper whenever rendering a backup **Card** or a **Schedule Entry** with a linked **Card**, and for standalone **Schedule Entries** (no linked **Card**) resolve non-blank `entry.title` else `"Untitled"`.

### Shared Reparenting & Validation Uniformity

- Consolidate the duplicated control flow of `move_card` and `move_group` behind one shared internal reparenting helper that handles finite coordinate checks, target **Group** existence and same-**Trip** verification, optional ancestor-cycle detection (enabled for **Groups**), source-**Group** sibling reindexing, target-**Group** unified mixed-child insertion and `0..N` reindexing, and root **Canvas** extraction with `sort_order = 0`.
- Apply uniform `is_finite()` coordinate validation to `create_card`, `update_card_position`, `create_card_from_image_bytes`, and `create_card_from_image_file`, matching the existing validation on **Group** and move operations.

### Post-Commit Best-Effort Asset Cleanup & Transaction Helpers

- Structure `with_tx` so transaction closures queue post-commit asset deletions (individual unreferenced image files or a deleted **Trip**'s asset directory) onto a post-commit effect list rather than deleting files during the transaction.
- Execute queued asset deletions only *after* `tx.commit()` succeeds (and after releasing or outside rollback scope), treating post-commit removal failures (missing path, transient OS lock, permission error) as best-effort so an already-committed database mutation never returns an error.
- For `delete_card`, check whether the **Card**'s image path is still referenced by any remaining **Card** inside the transaction after `DELETE FROM cards`, queue the path if unreferenced, commit, and only then unlink on disk.
- For `attach_image_bytes_to_card` and `attach_image_file_to_card`, write the new asset file before the transaction (removing the newly written file best-effort if the transaction fails), perform the `UPDATE` and old-asset orphan check inside `with_tx`, and remove the old unreferenced asset post-commit best-effort.
- For `create_trip`, create the per-**Trip** asset directory before committing the transaction (cleaning up the empty directory best-effort if the transaction fails) so `create_trip` cannot fail after DB commit while preserving the guarantee that the directory exists upon return.
- Route all multi-statement reads and all writes (including `create_section`, `rename_section`, `create_standalone_entry`, `create_linked_entry`, `update_schedule_entry`, `create_card`, `update_card*`, `update_group*`, `attach_image_*`, `create_card_from_image_*`, `delete_trip`, and `get_trip_schedule_days`) through the shared lock/transaction helpers.

## Testing Decisions

### What Makes a Good Test

- Good tests assert observable behavior through public interfaces—persisted **Vault** state, returned snapshots, rendered **Itinerary** HTML, filesystem state on disk, and error variants—rather than private submodule internals.
- Tests remain useful when private submodules or internal SQL details change, and fail only when a real user-visible or concurrency invariant breaks.

### Modules & Seams Tested

- **Single Primary Seam (`VaultService` against real temporary SQLite Vaults)**: All new tests exercise the public `VaultService` API on real temporary **Vault** directories (`VaultService::open`). Private submodules (`db`, `assets`, `trips`, `canvas`, `schedule`) are never tested directly in isolation.
  - **Post-commit asset safety**: Force a real SQLite transaction failure during `delete_card` (e.g., via a SQLite trigger or second-connection constraint/error) to assert that a rolled-back delete preserves the **Card** row and its image file on disk; pre-remove or obstruct target files/directories before `delete_card`, `attach_image_*`, and `delete_trip` to assert that best-effort post-commit cleanup never fails an already-committed mutation.
  - **Atomic Itinerary snapshot isolation**: Reuse the existing two-connection WAL concurrency pattern (`#[cfg(test)]` mid-snapshot pause hook generalized to the internal full-**Trip** snapshot loader) to commit a concurrent mutation mid-export and assert that `export_itinerary_html` renders a consistent **Trip** title, **Schedule**, and unscheduled **Cards**/**Groups**.
  - **Unified untitled-Card title resolution**: Test titled **Cards**, URL-only **Cards**, whitespace-titled **Cards** (with and without source URLs), photo-only **Cards**, linked **Schedule Entries**, detached **Schedule Entries** via `delete_card(DetachEntries)`, and standalone **Schedule Entries** across both **Vault** and **Itinerary** outputs.
  - **Constant (`O(1)`) query-count scaling**: Use SQLite's built-in statement profiling/tracing hook in `#[cfg(test)]` to compare query counts for a 1-day/1-**Section** **Trip** against a multi-day/multi-**Section** **Trip** across `get_trip_schedule_days`, `get_trip_snapshot`, and `export_itinerary_html`, asserting the query count does not grow with days or **Sections**.
  - **Adjacent consistency fixes & compatibility**: Verify non-finite coordinate rejection on **Card** creation/position methods, transactional migration handling, `create_trip` directory creation/rollback behavior, shared **Card**/**Group** reparenting parity, and opening the existing hand-authored pre-snapshot SQLite **Vault** fixture.
- **Upper Regression Seam (existing, unchanged)**: Run the existing live Tauri command boundary suite and frontend workflow test suite untouched to confirm command registration, serialized payloads, and error string contracts remain intact.

### Prior Art

- Existing Rust **Vault** unit tests (including the hand-authored existing-**Vault** compatibility test and the two-connection WAL `trip_snapshot` concurrency test) and existing **Itinerary** export tests establish the temporary-directory `VaultService::open` pattern and concurrency harness.
- Existing live Tauri IPC boundary tests verify end-to-end serialization and `"Not found: Trip <id> not found"` error formatting.

## Out of Scope

- Narrowing, collapsing, or renaming public `VaultService` methods, Tauri commands, or the frontend `VaultPersistence` interface.
- Modifying the serialized `TripSnapshot` wire type or touching frontend TypeScript types, state, or UI components.
- Any SQLite schema changes or new migration files (including optional lookup indexes or table-rebuild foreign keys).
- Detaching **Itinerary** desktop orchestration (native Save dialog, temporary print HTML file cleanup) from the Tauri commands layer or changing cross-pane **Card**-to-**Schedule** drag behavior (covered separately by architecture review point 5).
- Extracting **Canvas** camera and pointer gesture logic in the frontend (covered separately by architecture review point 4).

## Further Notes

- **ADR Alignment**: Preserves ADR-0001 (single user-visible **Vault** directory with one SQLite database and per-**Trip** asset directories) and remains fully compatible with ADR-0002 (custom Svelte DOM **Canvas** backed by SQLite). No new ADR is required because these internal Rust structuring decisions are straightforwardly reversible and follow established project boundaries.
- **Domain Glossary**: All concepts map cleanly to existing terms in the root glossary (**Vault**, **Trip**, **Canvas**, **Group**, **Card**, **Schedule**, **Section**, **Schedule Entry**, **Itinerary**); the crate-internal full-**Trip** snapshot remains an implementation contract rather than a new domain term.
