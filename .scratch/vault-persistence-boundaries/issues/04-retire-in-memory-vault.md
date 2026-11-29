# 04: Retire the in-memory Vault

**What to build:** Maintain confidence in the traveler's existing workflows using real SQLite Vault tests and focused UI stubs, then remove the duplicate in-memory Vault implementation.

**Blocked by:** 02: Separate desktop, Vault, and Itinerary interfaces; 03: Test the real Tauri Vault boundary.

**Status:** ready-for-agent

- [ ] Meaningful existing scenarios are migrated to real Rust Vault tests with temporary SQLite databases or focused frontend stubs, as appropriate, before the in-memory Vault is removed.
- [ ] Vault rule coverage includes relevant observed differences between the fake and real implementation; newly discovered real Vault defects are evaluated separately.
- [ ] Frontend stubs provide scenario-specific responses and failures without reimplementing Vault rules, and existing user-facing UI coverage is preserved.
- [ ] The in-memory Vault is removed and no production path relies on it; a fully functional browser-only replacement is not required.
- [ ] Relevant frontend, Rust, and Tauri-boundary checks pass and existing Vault data and user-visible behavior remain compatible.
