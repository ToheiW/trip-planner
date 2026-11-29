# 05: Render Itineraries from one atomic Trip snapshot and the shared Card title rule

**What to build:** Generating an **Itinerary** reads the **Trip** title, start date, **Schedule**, **Cards**, and **Groups** from one consistent SQLite transaction in a constant number of queries, displays untitled and URL-only **Cards** using the exact same title fallback as the **Schedule** and detached **Schedule Entries**, and reports missing **Trips** with the same error format as every other **Vault** operation.

**Blocked by:** 03: Replace N+1 Schedule reads with flat queries and an atomic full-Trip snapshot; 04: Unify Canvas reparenting, finite coordinate validation, and shared Card title resolution

Status: ready-for-agent

- [ ] `VaultService::export_itinerary_html` remains the public entry point as a thin wrapper that loads one atomic internal full-**Trip** snapshot and delegates HTML generation to a pure snapshot renderer in the **Itinerary** module.
- [ ] Requesting an **Itinerary** for a missing **Trip** returns the standard `"Trip {trip_id} not found"` not-found error.
- [ ] **Itinerary** rendering uses the shared **Card** display-title rule (`non-blank title → non-blank source_url → "Untitled Card"`, treating whitespace-only titles as blank) for both scheduled linked **Cards** and unscheduled backup **Cards**, while standalone **Schedule Entries** without a linked **Card** fall back to `"Untitled"`.
- [ ] Public `VaultService` tests verify concurrent two-connection WAL snapshot isolation for `export_itinerary_html` (concurrent edits mid-export cannot tear **Trip** metadata, **Schedule**, and unscheduled **Cards**/**Groups**), unified title fallback behavior across linked/unscheduled/standalone items, and constant (`O(1)`) SQL query-count scaling for **Itinerary** export.
- [ ] Full Rust, frontend workflow, and live Tauri command boundary regression suites pass with all existing commands, serialized payloads, and error contracts preserved.
