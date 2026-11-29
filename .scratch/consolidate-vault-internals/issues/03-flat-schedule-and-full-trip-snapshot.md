# 03: Replace N+1 Schedule reads with flat queries and an atomic full-Trip snapshot

**What to build:** Opening a **Trip** or loading its **Schedule** reads days, **Sections**, **Schedule Entries**, **Cards**, and **Groups** in a small constant number of SQL queries inside one consistent SQLite read transaction—never issuing per-day or per-**Section** N+1 queries or deserializing linked **Cards** twice during a snapshot—while exposing a crate-internal atomic full-**Trip** snapshot (including **Trip** metadata) without changing the serialized `TripSnapshot` wire payload.

**Blocked by:** 01: Modularize Vault internals with shared transaction helpers, busy timeout, and transactional migrations

Status: ready-for-agent

- [ ] Loading a **Trip**'s **Schedule** replaces nested per-day and per-**Section** queries with flat trip-scoped queries assembled in Rust inside a read transaction, covering both `get_trip_schedule_days` and `get_trip_snapshot`.
- [ ] A crate-internal transactional full-**Trip** snapshot loads `Trip`, **Cards**, **Groups**, and **Schedule** days in a single SQLite read transaction, hydrating `ScheduleEntry` linked **Cards** in memory from the snapshot's **Card** map rather than joining and deserializing **Cards** repeatedly.
- [ ] `get_trip_snapshot` projects `{ cards, groups, schedule_days }` from the internal full-**Trip** snapshot, leaving the serialized `TripSnapshot` wire payload and existing **Trip**-not-found error format unchanged.
- [ ] Shortening a **Trip** with trimmed-day rescue avoids per-day query loops inside the `update_trip` transaction while preserving existing rescue and delete trim semantics.
- [ ] Public `VaultService` tests verify constant (`O(1)`) SQL query-count scaling (comparing a 1-day/1-**Section** **Trip** against a multi-day/multi-**Section** **Trip** for `get_trip_schedule_days` and `get_trip_snapshot`), concurrent WAL snapshot consistency, and backward compatibility with the existing hand-authored **Vault** fixture.
