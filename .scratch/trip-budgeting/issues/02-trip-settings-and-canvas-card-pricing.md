# 02: Trip currency & budget settings and Canvas Card pricing UI

**What to build:** Let travelers configure a **Trip**'s currency and optional **Budget** cap in the Trip create/edit dialog, and view and edit min–max **Prices** directly on **Canvas** **Cards** (following the companion `design-brief.md` in `.scratch/trip-budgeting/design-brief.md`).

**Blocked by:** 01: Trip budgeting core schema, rollups, Tauri IPC, and VaultState foundation

**Status:** resolved

- [x] The **Trip** create/edit modal includes a **Currency** selector (curated travel currencies with `CNY` first as default, plus a `Custom ISO…` 3-letter code input) and an optional **Budget** input prefixed with the active currency symbol (`No limit` placeholder, clearable to unset).
- [x] Changing a **Trip**'s currency while editing a **Trip** that already has priced items or a **Budget** shows a clear inline notice that numbers are relabeled only and not converted, and saving updates displayed symbols across the app without altering stored numeric values.
- [x] On the **`Canvas`** tab, priced **Cards** display a crisp neutral tabular-numerals **Price** pill (`¥480–¥650`, `¥480`, or `Free`) alongside the **Category** pill without competing visually with pastel **Category** colors.
- [x] Unpriced **Cards** remain visually uncluttered on the **Canvas** and reveal a quiet `+ Price` button on hover, focus, or selection alongside `+ Category`.
- [x] Clicking a **Card**'s **Price** pill or `+ Price` opens a portaled, keyboard-accessible quick **Price** popover (`Min` and optional `Max` inputs where entering only `Min` saves an exact **Price**, plus one-click `Free`, `Clear`, `Cancel`, and `Save`, Escape restores focus, and inline validation errors for negative/`max < min`/invalid decimal inputs).
- [x] The full inline **Card** edit form also supports editing and clearing `Min` / `Max` **Price**, and active price popovers/editors defer external `vault-changed` reloads cleanly so typing is never wiped.
- [x] Frontend Vitest + Testing Library tests cover Trip modal currency/budget flows (including custom ISO and relabel warning) and **Canvas** **Card** price display, quick popover, validation, and edit form persistence.

## Verification

- Implemented and reviewed; verified under full workspace checks (`cargo check --workspace --all-targets`, `cargo test --workspace` — 120 Rust tests passed, `npm test` — 122 frontend tests passed, `npm run check` — 0 errors/0 warnings, `npm run build` — clean).
