# 05: End-to-end budgeting integration tests and full build verification

**What to build:** Add end-to-end multi-day budgeting workflow coverage across **Trip** settings, **Canvas**, **`Schedule`**, and **Itinerary** export, verify all Rust, TypeScript, Svelte, and Vitest checks pass cleanly after integrating all feature slices, and polish any rough edges discovered during cross-slice verification.

**Blocked by:** 02: Trip currency & budget settings and Canvas Card pricing UI, 03: Schedule board entry pricing, standalone categories, subtotals, totals, and budget breakdown, 04: MCP server budgeting parity and Itinerary HTML/PDF budget export

**Status:** resolved

- [x] End-to-end frontend integration tests cover a complete budgeting journey: creating a **Trip** (default `CNY` and switching currency + setting a **Budget**), pricing **Cards** on **Canvas** (range, exact, `Free`, and unpriced), scheduling a reusable **Card** across multiple days, overriding one day's **Price** and resetting it, adding a categorized standalone **Schedule Entry**, verifying **Section** subtotals, day totals, overall **Schedule** total, **Budget** status transitions (`within` → `straddling` → `over`), per-**Category** breakdown, detaching a deleted **Card** while preserving its **Price**/**Category**, and exporting with `includeBudget`.
- [x] Full workspace Rust test suite (`cargo test --workspace`) passes with zero warnings or regressions across `trip-planner-core`, `trip-planner-mcp`, and `src-tauri`.
- [x] Full frontend checks (`npm test`, `npm run check` / `svelte-check`, and `npm run build`) pass cleanly with zero TypeScript, Svelte, or bundle errors.
- [x] All ticket statuses under `.scratch/trip-budgeting/issues/` and `.scratch/trip-budgeting/spec.md` are updated to `resolved` with commit/verification notes.

## Verification

- Added full multi-day budgeting E2E test in `src/EndToEndIntegration.test.ts` and extended `createStatefulVaultHarness` for multi-trip budgeting, `updateCardPrice`, `deleteCard(..., "detach_entries")` preservation, and `includeBudget` export tracking.
- `cargo check --workspace --all-targets`: passed (0 warnings).
- `cargo test --workspace`: 120 passed, 0 failed across `trip_planner_lib` (1), `trip_planner_core` (77), and `trip_planner_mcp` (42).
- `npm test`: 11 test files, 122 passed, 0 failed.
- `npm run check`: `svelte-check` found 0 errors and 0 warnings.
- `npm run build`: `vite build` succeeded cleanly.
