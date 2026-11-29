# Separate Vault Persistence and Desktop Boundaries

Status: needs-triage

## Problem Statement

A traveler expects the app to load and save a Trip consistently and to report meaningful failures. The tests that support that confidence currently use an in-memory Vault which independently implements persistence rules and can disagree with the real SQLite Vault. The frontend interface also combines persistence, desktop facilities, and Itinerary operations, making changes harder to isolate, while the actual frontend-to-Rust command contract lacks direct coverage.

## Solution

Use the real Rust and SQLite Vault as the authority for persistence behavior. Give the frontend separate interfaces for Vault persistence, desktop operations, and Itinerary operations, and open a Trip through a consistent snapshot of its Canvas and Schedule. Replace the in-memory Vault after moving its meaningful scenarios to appropriate tests. Preserve existing data and user-visible behavior.

## User Stories

1. As a traveler, I want my existing Vault to open after this change, so that my saved Trips remain available.
2. As a traveler, I want to open a Trip with its Canvas and Schedule reflecting one consistent state, so that the two views do not contradict each other.
3. As a traveler, I want to switch Trips rapidly without an older load replacing my selection, so that I see the Trip I chose.
4. As a traveler, I want Trip changes to persist through the real Vault, so that they survive reopening the app.
5. As a traveler, I want Card and Group changes to retain their existing behavior, so that organizing my Canvas remains familiar.
6. As a traveler, I want Schedule changes and linked Card information to retain their existing behavior, so that my plans stay accurate.
7. As a traveler, I want clipboard, file selection, and external links to keep working, so that I can collect travel ideas.
8. As a traveler, I want to save and print an Itinerary as before, so that I can share my plans.
9. As a traveler, I want meaningful errors when a Vault operation fails, so that I can understand what happened.
10. As a maintainer, I want Vault rules tested against SQLite, so that tests expose differences from production persistence.
11. As a maintainer, I want focused UI tests to simulate responses and failures, so that interface behavior can be checked without duplicating Vault rules.
12. As a maintainer, I want representative tests across the actual Tauri command boundary, so that mismatched command registration and serialized payloads are detected.
13. As a maintainer, I want separate persistence, desktop, and Itinerary interfaces, so that each responsibility can change independently.
14. As a maintainer, I want commands to represent useful operations and consistency boundaries, so that callers need not coordinate related reads themselves.
15. As a maintainer, I want meaningful existing test scenarios preserved during migration, so that removing the fake does not silently reduce coverage.

## Implementation Decisions

- Complete the active Trip state consolidation first. Its decision to retain the existing adapter applies to that earlier effort; this spec replaces that arrangement afterward.
- Separate Vault persistence, desktop facilities, and Itinerary operations into interfaces. Hide the Itinerary interface's use of Vault data and desktop facilities behind that interface.
- Rust and SQLite own Vault behavior. A fully functional local app may require the Rust/Tauri backend; a browser-only duplicate Vault is not required.
- Provide one operation to load the active Trip's Canvas and Schedule. Read the snapshot in a single SQLite transaction and retain protection against stale responses on Trip switches.
- Consolidate commands when actual callers need a coherent operation or consistency boundary. Do not target a particular command count.
- Preserve the existing Vault format and user-visible behavior. Preserve meaningful errors across the Tauri boundary, including distinctions needed between expected Vault failures and IPC failures. Avoid a broader error-system redesign unless necessary.
- Migrate meaningful scenarios before removing the in-memory Vault. Confirm no production path relies on it. Evaluate newly discovered real Vault defects separately.

## Testing Decisions

- Good tests assert observable behavior through public interfaces, rather than private implementation details, and remain useful when internals change.
- Test persistence rules through the real Rust Vault with temporary SQLite databases, covering meaningful existing fake scenarios and relevant observed differences. Verify existing Vault compatibility and snapshot consistency under concurrent changes.
- Test frontend state and UI behavior with focused, scenario-specific stubs. Stubs provide responses and failures; they do not reproduce the full Vault rules. Preserve coverage for Trip switching, errors, and user-facing workflows.
- Add a small set of tests through the actual Tauri command boundary for representative reads, mutations, and errors, including registration and serialization. Select and document the harness and desktop environment requirements during implementation. Rust-only tests and mocked IPC do not meet this boundary requirement.
- Existing Rust Vault tests and frontend state and root UI tests provide prior art. Run relevant frontend, Rust, and Tauri-boundary checks.

## Out of Scope

- Broader Vault internal restructuring from architecture review point 3, beyond the transaction needed for the snapshot.
- Broader Itinerary and cross-pane drag work from point 5.
- Schema migrations, product behavior changes, and a browser-only replacement Vault.

## Further Notes

The snapshot is an implementation contract, not a new domain term. The existing glossary and the decisions on a single user-visible Vault and a custom Svelte DOM Canvas remain applicable.

## Answer

All four implementation tickets were completed. The active Trip now loads from one transactional Vault snapshot, frontend persistence/desktop/Itinerary boundaries are separate, representative requests are covered through the real Tauri command boundary, and persistence rules are exercised against SQLite rather than a frontend Vault model.

## Comments

The feature remains marked `needs-triage` so a maintainer can review the completed implementation; ticket-level closure evidence and verification details remain in `issues/01` through `issues/04`.
