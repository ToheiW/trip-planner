# 03: Test the real Tauri Vault boundary

**What to build:** Representative frontend requests cross the actual Tauri command boundary to a temporary SQLite Vault, giving maintainers confidence that registration, payloads, and errors work together.

**Blocked by:** 01: Open a Trip from a consistent Vault snapshot; completion of architecture review point 1, active Trip state consolidation.

**Status:** resolved

- [x] A runnable test harness uses the actual Tauri command boundary and a temporary SQLite Vault; its execution and desktop environment requirements are documented.
- [x] Tests cover a Trip snapshot read, a mutation, and an error, including command registration and serialized payloads.
- [x] Tests demonstrate meaningful error information crosses the boundary and expected Vault failures can be distinguished from IPC failures as required by the interface.
- [x] The boundary checks and relevant Rust and frontend checks pass; mocked IPC or Rust-only tests do not substitute for the boundary checks.

## Answer

Added a feature-gated WebdriverIO/Tauri harness that drives the production frontend Vault adapter through a real WebView, registered Rust commands, and a per-run temporary SQLite Vault. It covers serialized mutation and snapshot payloads plus distinguishable Vault and IPC failures; setup and desktop requirements are in `docs/testing/tauri-boundary.md`.

## Comments

- The embedded driver makes the same harness runnable on macOS, Windows, and Linux without replacing the boundary with mocked IPC.
- Normal application builds do not include the WebDriver server or honor the boundary Vault override.
