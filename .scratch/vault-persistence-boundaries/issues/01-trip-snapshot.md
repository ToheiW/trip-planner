# 01: Open a Trip from a consistent Vault snapshot

**What to build:** Opening or switching a Trip loads its Canvas and Schedule together from a consistent Vault snapshot, so the traveler sees coherent views even when data changes during the read.

**Blocked by:** Completion of architecture review point 1, active Trip state consolidation.

Status: needs-triage

- [x] One Vault operation returns the active Trip's Canvas and Schedule from reads in a single SQLite transaction.
- [x] Opening and switching Trips use the snapshot and preserve existing behavior and Vault data compatibility.
- [x] A superseded Trip load cannot replace the currently selected Trip.
- [x] Tests exercise snapshot consistency under concurrent changes and Trip switching.

## Answer

Added a transactional `get_trip_snapshot` Vault/Tauri operation for Cards, Groups, and Schedule days. Active Trip loading now consumes that operation while retaining request sequencing so superseded loads cannot replace the current selection.

## Comments

Verified with a real two-connection SQLite concurrency test, the Trip-switch race test, the full Rust and frontend test suites, Svelte checks, and the production frontend build.
