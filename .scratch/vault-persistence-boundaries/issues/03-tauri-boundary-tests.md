# 03: Test the real Tauri Vault boundary

**What to build:** Representative frontend requests cross the actual Tauri command boundary to a temporary SQLite Vault, giving maintainers confidence that registration, payloads, and errors work together.

**Blocked by:** 01: Open a Trip from a consistent Vault snapshot; completion of architecture review point 1, active Trip state consolidation.

**Status:** ready-for-agent

- [ ] A runnable test harness uses the actual Tauri command boundary and a temporary SQLite Vault; its execution and desktop environment requirements are documented.
- [ ] Tests cover a Trip snapshot read, a mutation, and an error, including command registration and serialized payloads.
- [ ] Tests demonstrate meaningful error information crosses the boundary and expected Vault failures can be distinguished from IPC failures as required by the interface.
- [ ] The boundary checks and relevant Rust and frontend checks pass; mocked IPC or Rust-only tests do not substitute for the boundary checks.
