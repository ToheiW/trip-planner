# 01: Open a Trip from a consistent Vault snapshot

**What to build:** Opening or switching a Trip loads its Canvas and Schedule together from a consistent Vault snapshot, so the traveler sees coherent views even when data changes during the read.

**Blocked by:** Completion of architecture review point 1, active Trip state consolidation.

**Status:** ready-for-agent

- [ ] One Vault operation returns the active Trip's Canvas and Schedule from reads in a single SQLite transaction.
- [ ] Opening and switching Trips use the snapshot and preserve existing behavior and Vault data compatibility.
- [ ] A superseded Trip load cannot replace the currently selected Trip.
- [ ] Tests exercise snapshot consistency under concurrent changes and Trip switching.
