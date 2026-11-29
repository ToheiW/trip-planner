# 02: Separate desktop, Vault, and Itinerary interfaces

**What to build:** The traveler continues to use the Vault, desktop facilities, and Itinerary save and print as before while each responsibility has a separate frontend interface.

**Blocked by:** Completion of architecture review point 1, active Trip state consolidation.

Status: needs-triage

- [x] Vault persistence, desktop operations, and Itinerary operations have separate interfaces; the Itinerary interface hides its use of Vault data and desktop facilities.
- [x] Existing Vault, clipboard, file selection, external link, and Itinerary workflows preserve their behavior.
- [x] Persistence commands are consolidated only for concrete caller or consistency needs, without a target command count.
- [x] Meaningful errors remain available to callers, including distinctions needed between expected Vault failures and IPC failures.
- [x] Relevant frontend and Rust checks pass, and existing Vault data remains compatible.

## Answer

Separated the frontend boundary into `VaultPersistence`, `DesktopOperations`, and `ItineraryOperations`, with production Tauri services and `VaultState` routing each workflow through its focused interface. Existing commands and serialized inputs remain unchanged.

## Comments

Added focused interface-routing and rejection-preservation tests. The full frontend suite, production build, Svelte type checks, and Rust tests pass; no database or command-contract changes were required.
