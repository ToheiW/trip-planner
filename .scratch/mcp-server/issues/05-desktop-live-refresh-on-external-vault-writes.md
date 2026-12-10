# 05: Automatic desktop live refresh on external Vault commits

**What to build:** Make the Trip Planner desktop app automatically reflect external SQLite commits made by `trip-planner-mcp` while open side-by-side—polling SQLite's `PRAGMA data_version` in the Tauri backend so local writes never trigger spurious reloads, emitting a vault-changed notification to the frontend, and refreshing `VaultState` cleanly while preserving camera position and deferring reloads during active drags or inline edits.

**Blocked by:** 01: Extract core Vault crate and build stdio MCP scaffold with Trip tools

Status: ready-for-agent

- [ ] `VaultService` exposes a lightweight `data_version()` query backed by SQLite `PRAGMA data_version`, verified by a two-connection WAL test to increment when a separate process/connection commits a write and remain unchanged on same-connection writes.
- [ ] The Tauri backend runs a lightweight background polling loop (roughly every 750ms) that emits a `vault-changed` event to the frontend whenever `data_version()` changes compared to the last observed value.
- [ ] The frontend platform adapter exposes a clean subscription hook for external **Vault** change events (wired to Tauri events in production and controllable via stubs in Vitest).
- [ ] When `VaultState` receives an external change notification, it reloads the **Trips** list and active **Trip** snapshot (`cards`, `groups`, `scheduleDays`) without resetting the **Canvas** camera or crashing if the active **Trip** or selected **Card**/**Group** changed externally.
- [ ] If a pointer drag/resize preview session or an inline **Card**/**Group** edit form is active when an external change arrives, `VaultState` defers the reload and automatically runs it as soon as the drag or inline edit finishes or cancels.
- [ ] Automated Rust two-connection WAL tests and frontend Vitest `VaultState` tests verify external-change detection, no-op on same-connection writes, camera preservation, and deferred reload during active drags and inline edits.
