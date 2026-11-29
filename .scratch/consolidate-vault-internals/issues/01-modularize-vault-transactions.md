# 01: Modularize Vault internals with shared transaction helpers, busy timeout, and transactional migrations

**What to build:** The traveler's **Vault** opens and persists all **Trips**, **Cards**, **Groups**, **Schedule** days, **Sections**, and **Schedule Entries** with the exact same external behavior and zero schema changes, while every **Vault** read and write flows through shared lock and transaction helpers with a SQLite busy timeout, transactional schema migrations, and clean private submodules behind the unchanged public `VaultService` facade.

**Blocked by:** None (can start immediately)

Status: ready-for-agent

- [ ] The **Vault** implementation is organized into private submodules (`db`, `assets`, `trips`, `canvas`, `schedule`, `types`, and `tests`) behind the existing public **Vault** facade, preserving all public `VaultService` methods, domain/input/error types, and 37 **Vault** Tauri commands unchanged.
- [ ] Opening a **Vault** configures SQLite `foreign_keys`, WAL journaling, and a sensible `busy_timeout`, and executes each pending schema migration inside its own transaction with zero new migrations added.
- [ ] All **Vault** reads and writes route through shared lock/transaction helpers (eliminating repeated manual lock blocks), including a transaction helper that supports queuing post-commit asset cleanup effects.
- [ ] Multi-statement writes and **Schedule** reads run inside SQLite transactions rather than bare autocommitted statements.
- [ ] Existing **Vault** compatibility (including opening the pre-snapshot hand-authored SQLite fixture), all existing Rust **Vault** and **Itinerary** tests, and frontend/Tauri checks pass without modifying external contracts.
