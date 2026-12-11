# UI Design Brief — Trip Budgeting & Flexible Price Ranges

## 1. Job, Audience, and Mode

- **Surface Mode:** **Operate** (earned familiarity, scanability, tabular precision, and restraint; pricing and rollups support planning decisions without turning a visual travel canvas into a noisy spreadsheet).
- **Audience & Scene:** A traveler comparing ideas on the **Canvas** and shaping multi-day plans on the **Schedule** board (often alongside an AI assistant via MCP), where prices fluctuate and go on sale so estimates start as min–max ranges and narrow over time.
- **Visual Authority:** Strictly preserve Trip Planner's incumbent **Warm Editorial Travel Studio** visual world (`src/app.css`): warm paper canvas (`--surface-canvas: #f4f2ec`), warm linen chrome (`--surface-sidebar: #f7f5f0`, `--surface-toolbar: #f9f7f2`), crisp elevated cards (`--surface-elevated: #ffffff`), warm charcoal ink (`--ink-primary: #1c1917`, `--ink-secondary: #524d47`, `--ink-muted: #6b655e`), stone hairline borders (`--border-subtle`, `--border-default`), **Atlas Teal** (`--accent: #0f766e`) strictly for primary actions / focus / active states, and existing semantic tokens (`--success-*`, `--warning-*`, `--danger-*`) strictly for **Budget** health status.

## 2. Structural & Interaction Thesis

Layer flexible min–max **Prices**, hierarchical **Schedule** rollups (**Section** subtotal → day total → overall **Schedule** total + per-**Category** breakdown), and an optional **Trip** **Budget** directly into the existing **Canvas** and **Schedule** anatomy with zero extra chrome when unused.

### Numeric & Currency Formatting Grammar

- **Tabular Numerals Everywhere:** Every **Price**, subtotal, day total, overall total, **Budget** figure, and unpriced count uses `tabular-nums` so columns align and values never jump when edited.
- **Compact Range Syntax:**
  - `min == max == 0` → `Free`
  - `min == max > 0` → single amount (`¥480`, `$25`, `¥12.50`)
  - `min < max` → en-dash range (`¥480–¥650`, `¥0–¥200`)
  - Omit `.00` on whole amounts (`¥500`, not `¥500.00`); keep two decimals when fractional (`¥12.50`).
  - Default currency is **`CNY`** rendered as `¥`; disambiguate `JPY` as `JP¥` (and show `HK$`, `NT$`, `S$`, `A$`, `C$`, `$`, `€`, `£`, `₩`, `฿`, `CHF`, `RM`, or `<CODE> ` for custom ISO codes).
- **Unpriced Distinction:** Never show `¥0` for unpriced items or empty rollups. Omit **Section** and day totals when nothing inside them is priced; append a quiet muted count (`· 1 unpriced`) whenever a total mixes priced and unpriced entries.

### Surface-by-Surface Layout & Interactions

1. **Trip Create / Edit Modal (`App.svelte`)**
   - Below the existing `Start Date` / `Days` 2-column row, add a matching 2-column row:
     - **Currency:** Select dropdown with curated travel currencies (`CNY` first as default, followed by `USD`, `EUR`, `GBP`, `JPY`, `HKD`, `TWD`, `KRW`, `SGD`, `AUD`, `CAD`, `THB`, `MYR`, `CHF`) plus `Custom ISO…` which reveals a crisp 3-letter uppercase text input.
     - **Budget (optional):** Numeric input with a subtle leading currency symbol prefix (`¥`), placeholder `No limit`, helper text `Optional spending cap`.
   - When editing an existing **Trip** and changing `Currency` while any **Card**, **Schedule Entry**, or **Budget** already has an amount, show an inline `--warning-soft` note: *"Changing currency updates display labels only — existing numbers are not converted."*

2. **`Canvas` Mode — `CardItem`**
   - **Price Pill on Card Face:** When a **Card** has a **Price**, render a crisp neutral pill (`h-5 px-2 rounded-full border text-[11px] font-medium tabular-nums`) in the metadata cluster alongside the **Category** pill. Use neutral warm linen styling (`bg-[var(--surface-hover)] border-[var(--border-default)] text-[var(--ink-primary)]`, or quiet muted `text-[var(--ink-secondary)]` for `Free`) so colorful pastel **Category** pills keep visual ownership of color.
   - **Quiet Unpriced State:** Unpriced **Cards** render no empty price placeholder on the card face; reveal a quiet `+ Price` button on hover/focus/select alongside `+ Category` in the footer strip (`chromeRevealClass`).
   - **Quick Price Popover (Portaled):** Clicking the **Price** pill or `+ Price` opens a compact anchored popover (`position: fixed`, escaped cleanly via `use:portal` above canvas pan/zoom and clipping ancestors, Escape dismisses and restores focus):
     - Side-by-side `Min` and `Max (optional)` inputs with currency symbol prefix. Typing only `Min` saves an exact **Price** (`min == max`).
     - Quick-action strip: one-click `Free` preset, `Clear` (when priced), `Cancel`, and primary `Save`.
     - Inline `role="alert"` error if negative, non-numeric, more than 2 decimal places, or `Max < Min`.
   - **Inline Card Edit Form:** Include the same compact `Min` / `Max` **Price** row inside the full **Card** edit form.

3. **`Schedule Cards Tray` (`ScheduleCardsTray.svelte`)**
   - Render each priced **Card**'s **Price** pill (`tabular-nums`, matching `CardItem`'s compact neutral pill) right next to its **Category** pill so costs are immediately legible while filtering or dragging **Cards** onto days.

4. **`Schedule` Mode (`ScheduleBoard.svelte`)**
   - **Schedule Entry Tiles (Linked & Standalone):**
     - Render each entry's effective **Price** as a clickable pill (`tabular-nums`) next to its **Category** pill (or title row on standalone entries); unpriced entries reveal a subtle `+ Price` trigger on hover/focus.
     - **Linked Entry Override Cue:** When a linked **Schedule Entry** has an entry-level **Price** override, distinguish the pill subtly with a warm accent hairline (`bg-[var(--accent-soft)]/60 border-[var(--accent-border)] text-[var(--accent-ink)]`) and a small authored edit/custom indicator + `title` tooltip explaining the inherited **Card** **Price**.
     - **Inline Entry Editor:** Both the inline `Edit` entry form and standalone `+ Note` add-entry form include compact `Min` / `Max` **Price** fields (plus a one-click `Reset to Card price` button when editing an overridden linked entry, and an optional **Category** `<select>` when adding/editing standalone entries). Standalone entries with a **Category** display the same pastel **Category** pill as linked entries.
   - **Section Subtotals:**
     - In subdivided days (where **Section** headers are visible), display the **Section** subtotal right-aligned in the **Section** header (`text-[11px] font-medium tabular-nums text-[var(--ink-secondary)]`), accompanied by a quiet `· N unpriced` tag when partial. Omit completely when the **Section** has zero priced entries.
   - **Day Column Totals:**
     - In each Day column header, when at least one entry in the day is priced, render a calm secondary budget strip directly beneath the day title/date row (inside the header, no nested card box): day total in `text-xs font-semibold tabular-nums text-[var(--ink-primary)]` plus muted `· N unpriced` if partial. Omit the strip entirely when no entries in the day are priced.
   - **Schedule Sub-header Toolbar — Overall Total, Budget Health & Category Breakdown:**
     - Enhance the center summary zone (`data-testid="schedule-summary"`) so it balances `N entries · M days` with a single calm interactive **Budget & Total** control:
       - Displays the overall **Schedule** total (`¥3,450–¥4,600`, or `Free`, plus muted `· N unpriced` when partial).
       - When a **Budget** is set, shows a compact semantic status pill + slim fill bar (`h-1.5 w-16 rounded-full`):
         - **Within** (`totalMax <= budget`): `--success-soft` / `--success-border` / `--success-text` (`¥400–¥1,550 left`).
         - **Straddling** (`totalMin <= budget < totalMax`): `--warning-soft` / `--warning-border` / `--warning-ink` (`up to ¥600 over`).
         - **Over** (`totalMin > budget`): `--danger-soft` / `--danger-border` / `--danger-ink` (`¥450–¥1,600 over`).
       - When no **Budget** is set, shows a quiet `Set budget` button beside the overall total.
     - **Anchored Budget & Category Breakdown Popover (`role="dialog"`):** Clicking the overall total, **Budget** pill, or `Set budget` opens a clean anchored popover (`w-[340px]`, `--surface-elevated`, `--shadow-popover`, Escape dismisses) containing:
       - Top section: inline **Trip Budget** form (numeric input prefixed with currency symbol, `Save`, `Clear`, plus current currency badge and helper hint to switch currency in `Edit Trip`), and full **Budget** comparison summary (overall total vs. **Budget** cap and exact delta).
       - Bottom section: **By Category** breakdown rows (each **Category** with scheduled entries — colored 6px dot, **Category** name, tabular `[min–max]` total, muted unpriced count if any; plus `Uncategorized` when present), sorted cleanly with a hairline footer confirming the overall **Schedule** total.
   - **Export Itinerary Popover:**
     - Add an opt-in checkbox `Include prices & budget` (default unchecked, directly under `Include unscheduled backup ideas`) so exported HTML/PDF **Itineraries** only include costs when explicitly requested.

## 3. Craft Floor & Accessibility Guardrails

- **No eyebrows/kickers** above headings; **no emoji** standing in for icons (authored 1.5–1.75px stroke SVGs only); **no one-sided accent bars** on rounded boxes; **no blocking modals** for price or budget editing (inline forms and anchored/portaled popovers only).
- **Complete interactive states:** every price pill, quick popover, numeric input, budget status pill, and breakdown row handles default, hover, focus-visible, active, disabled, saving, empty, and validation-error states.
- **Live-refresh safety:** register active price/budget popover & inline edit states with `VaultState.setInlineEditing(...)` so external MCP SQLite updates never wipe in-progress numeric typing.
- **Motion restraint:** 150ms `var(--ease-out-expo)` transitions on popover/hover/bar states; honor `prefers-reduced-motion: reduce`.
- **Keyboard & a11y:** proper `aria-label` on price pills (reading full accessible text such as `Price: ¥480 to ¥650` or `Override price: ¥950`), `aria-expanded` / `aria-haspopup="dialog"` on popovers, Escape dismisses and restores trigger focus, `role="alert"` on validation errors.
