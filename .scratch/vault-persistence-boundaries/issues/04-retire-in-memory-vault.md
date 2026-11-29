# 04: Retire the in-memory Vault

**What to build:** Maintain confidence in the traveler's existing workflows using real SQLite Vault tests and focused UI stubs, then remove the duplicate in-memory Vault implementation.

**Blocked by:** 02: Separate desktop, Vault, and Itinerary interfaces; 03: Test the real Tauri Vault boundary.

Status: needs-triage

- [x] Meaningful existing scenarios are migrated to real Rust Vault tests with temporary SQLite databases or focused frontend stubs, as appropriate, before the in-memory Vault is removed.
- [x] Vault rule coverage includes relevant observed differences between the fake and real implementation; newly discovered real Vault defects are evaluated separately.
- [x] Frontend stubs provide scenario-specific responses and failures without reimplementing Vault rules, and existing user-facing UI coverage is preserved.
- [x] The in-memory Vault is removed and no production path relies on it; a fully functional browser-only replacement is not required.
- [x] Relevant frontend, Rust, and Tauri-boundary checks pass and existing Vault data and user-visible behavior remain compatible.

## Answer

Removed the in-memory platform adapter and the generic frontend response-handler packs. SQLite-backed Rust tests remain authoritative for Vault rules and compatibility; each frontend test now opts into only the fixed command responses, refreshed reads, or failures its user workflow exercises.

## Comments

All 41 frontend workflow tests, 28 Rust tests, and 3 real Tauri IPC boundary tests pass. The Rust suite includes a hand-authored existing-Vault database fixture that is opened independently of current Vault initialization before its saved Trip is read through the snapshot boundary. No browser-only Vault was added and no new real-Vault defect was found.
