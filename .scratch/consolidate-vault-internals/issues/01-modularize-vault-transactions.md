# 01: Modularize Vault internals with shared transaction helpers, busy timeout, and transactional migrations

**What to build:** The traveler's **Vault** opens and persists all **Trips**, **Cards**, **Groups**, **Schedule** days, **Sections**, and **Schedule Entries** with the exact same external behavior and zero schema changes, while every **Vault** read and write flows through shared lock and transaction helpers with a SQLite busy timeout, transactional schema migrations, and clean private submodules behind the unchanged public `VaultService` facade.

**Blocked by:** None (can start immediately)

Status: resolved

- [x] The **Vault** implementation is organized into private submodules (`db`, `assets`, `trips`, `canvas`, `schedule`, `types`, and `tests`) behind the existing public **Vault** facade, preserving all public `VaultService` methods, domain/input/error types, and 37 **Vault** Tauri commands unchanged.
- [x] Opening a **Vault** configures SQLite `foreign_keys`, WAL journaling, and a sensible `busy_timeout`, and executes each pending schema migration inside its own transaction with zero new migrations added.
- [x] All **Vault** reads and writes route through shared lock/transaction helpers (eliminating repeated manual lock blocks), including a transaction helper that supports queuing post-commit asset cleanup effects.
- [x] Multi-statement writes and **Schedule** reads run inside SQLite transactions rather than bare autocommitted statements.
- [x] Existing **Vault** compatibility (including opening the pre-snapshot hand-authored SQLite fixture), all existing Rust **Vault** and **Itinerary** tests, and frontend/Tauri checks pass without modifying external contracts.

## Answer

Modularized `src-tauri/src/vault.rs` into private submodules (`mod`, `db`, `assets`, `trips`, `canvas`, `schedule`, `types`, `tests`) behind the unchanged public `VaultService` facade, added `PRAGMA busy_timeout = 5000` and transactional per-migration execution in `db.rs`, and routed all reads and writes through `with_read`, `with_read_tx`, and `with_tx` with post-commit effect plumbing.

## Comments

Implemented in `ad7e056` and merged into `feat/consolidate-vault-internals` at `11a5328`.
