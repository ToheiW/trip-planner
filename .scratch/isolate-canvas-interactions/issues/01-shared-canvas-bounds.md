# 01: Share Canvas zoom, Card size, and Group wrap-width bounds across frontend and Vault

**What to build:** A single cross-language source of truth defines **Canvas** zoom limits (`0.2..3.0`), **Card** dimension limits (`180..640` width, `100..600` image height), and **Group** wrap-width limits (`280..1400`) so live frontend previews, **Group** layout minimums, and Rust **Vault** persistence enforcement can never drift apart.

**Blocked by:** None (can start immediately)

Status: resolved

- [x] One shared JSON bounds configuration defines canonical minimum and maximum limits for **Canvas** zoom, **Card** width, **Card** image height, and **Group** wrap width, consumed by both TypeScript and Rust at build/compile time with no duplicated magic numbers.
- [x] Frontend **Canvas** zoom clamping, **Card** resize clamping, **Group** wrap-width drag clamping, active **Trip** preview clamping, and top-level **Group** minimum width all read from the shared bounds module.
- [x] Rust **Vault** **Card** size updates clamp width and image height to the shared bounds, **Group** creation and wrap-width updates reject non-finite values or widths outside the shared `280..1400` bounds with a validation error, and **Trip** camera updates continue rejecting non-positive or non-finite zoom with a validation error while clamping positive finite zoom to the shared `0.2..3.0` bounds.
- [x] Rust **Vault** tests verify shared-bounds clamping and validation across **Card** resize, **Group** wrap-width creation/updates, and **Trip** camera updates, and all existing Rust and frontend test suites pass.

## Answer

Added repo-root `canvas-bounds.json` as the single cross-language source of truth, wired TypeScript (`src/lib/canvas/bounds.ts`, `Canvas.svelte`, `VaultState.svelte.ts`, `GroupContainer.svelte`) and Rust (`src-tauri/src/vault/bounds.rs`, `canvas.rs`, `trips.rs`) to consume it directly, and added Rust `VaultService` tests verifying clamping and validation.

## Comments

Implemented in `486c5d2` (`ticket/01-shared-canvas-bounds` at `3129b6a`) and merged into `feat/isolate-canvas-interactions` at `2d1be34`.
