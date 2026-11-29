# 02: Separate desktop, Vault, and Itinerary interfaces

**What to build:** The traveler continues to use the Vault, desktop facilities, and Itinerary save and print as before while each responsibility has a separate frontend interface.

**Blocked by:** Completion of architecture review point 1, active Trip state consolidation.

**Status:** ready-for-agent

- [ ] Vault persistence, desktop operations, and Itinerary operations have separate interfaces; the Itinerary interface hides its use of Vault data and desktop facilities.
- [ ] Existing Vault, clipboard, file selection, external link, and Itinerary workflows preserve their behavior.
- [ ] Persistence commands are consolidated only for concrete caller or consistency needs, without a target command count.
- [ ] Meaningful errors remain available to callers, including distinctions needed between expected Vault failures and IPC failures.
- [ ] Relevant frontend and Rust checks pass, and existing Vault data remains compatible.
