# 03: Schedule board entry pricing, standalone categories, subtotals, totals, and budget breakdown

**What to build:** Bring **Prices**, **Section** subtotals, day totals, overall **Schedule** total, **Budget** health status, per-**Category** breakdown, standalone **Schedule Entry** **Categories**, **Schedule Cards Tray** pricing, and the opt-in `Include prices & budget` export toggle to **`Schedule`** mode (following `.scratch/trip-budgeting/design-brief.md`).

**Blocked by:** 01: Trip budgeting core schema, rollups, Tauri IPC, and VaultState foundation

**Status:** resolved

- [x] In the collapsible **`Cards` tray**, priced **Cards** display their formatted **Price** pill (`tabular-nums`) alongside their **Category** pill.
- [x] On the **`Schedule`** board, both linked and standalone **Schedule Entries** display their effective **Price** pill (or a hover/focus `+ Price` trigger when unpriced); linked entries with an entry-level override show a distinct subtle override cue and tooltip, and inline editing lets travelers set, override, clear, or one-click `Reset to Card price` without leaving the board.
- [x] Adding or editing a standalone **Schedule Entry** allows choosing an optional **Trip** **Category**, and categorized standalone entries render the same pastel **Category** pill as linked entries.
- [x] In subdivided days, each **Section** header shows its right-aligned **Section** subtotal (omitted when the **Section** has no priced entries, reserving `Free` for explicitly zero-priced entries, and showing a subtle `· N unpriced` indicator when partial).
- [x] Each Day column header shows the day's total min–max **Price** (omitted when the day has no priced entries, and showing `· N unpriced` when partial).
- [x] The **Schedule** sub-header toolbar displays the overall **Schedule** total (with unpriced count when partial) plus either a semantic **Budget** status pill (`within` / `straddling` / `over` with remaining or overage amounts and slim fill indicator) when a **Budget** is set, or a quiet `Set budget` button when unset.
- [x] Clicking the overall total, **Budget** status pill, or `Set budget` opens a non-modal anchored popover (`role="dialog"`, Escape dismisses, live-refresh deferred while open) containing inline **Trip Budget** editing (`Save` / `Clear`) and the full per-**Category** breakdown (each **Category** with scheduled entries plus `Uncategorized` when present, tabular subtotals, and unpriced counts).
- [x] The `Export Itinerary` popover includes an opt-in `Include prices & budget` checkbox (default unchecked) wired to `exportItinerary` (`includeBudget`).
- [x] Frontend Vitest + Testing Library tests verify tray prices, entry pricing/overrides/resets, standalone entry categories, **Section** subtotals, day totals, overall total, unpriced indicators, **Budget** status transitions (`within`/`straddling`/`over`), per-**Category** breakdown, and the export toggle.

## Verification

- Implemented and reviewed; verified under full workspace checks (`cargo check --workspace --all-targets`, `cargo test --workspace` — 120 Rust tests passed, `npm test` — 122 frontend tests passed, `npm run check` — 0 errors/0 warnings, `npm run build` — clean).
