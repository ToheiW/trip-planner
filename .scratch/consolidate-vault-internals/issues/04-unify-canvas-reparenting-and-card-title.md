# 04: Unify Canvas reparenting, finite coordinate validation, and shared Card title resolution

**What to build:** Moving **Cards** and moving **Groups** on the **Canvas** behave identically through one shared reparenting rule, all **Card** coordinate writes reject non-finite coordinates consistently, and detaching linked **Schedule Entries** when deleting a **Card** uses one reusable **Card** display-title rule ready for **Itinerary** rendering as well.

**Blocked by:** 01: Modularize Vault internals with shared transaction helpers, busy timeout, and transactional migrations

Status: ready-for-agent

- [ ] `move_card` and `move_group` share one internal reparenting routine enforcing finite coordinates, target **Group** existence and same-**Trip** membership, ancestor-cycle rejection for **Groups**, source-**Group** sibling reindexing, unified mixed **Card**/**Group** `0..N` ordering inside target **Groups**, and root **Canvas** extraction with `sort_order = 0`.
- [ ] `create_card`, `update_card_position`, `create_card_from_image_bytes`, and `create_card_from_image_file` reject non-finite (`NaN` or infinite) `pos_x` or `pos_y` values with a validation error, matching **Group** and move operations.
- [ ] A single shared **Card** display-title helper resolves `non-blank title → non-blank source_url → "Untitled Card"` (treating whitespace-only values as blank) and powers `delete_card` detach mode.
- [ ] Public `VaultService` tests verify **Card** and **Group** reparenting parity (including cycle rejection and mixed sibling ordering), non-finite coordinate rejection across **Card** creation and position updates, and detached **Schedule Entry** title fallback for titled, URL-only, whitespace-titled, and photo-only **Cards**.
