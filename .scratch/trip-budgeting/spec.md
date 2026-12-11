# Trip Budgeting & Flexible Price Ranges

Status: resolved

## Problem Statement

A traveler using Trip Planner collects sights, restaurants, hotels, and logistics across a **Canvas** and arranges them into a multi-day **Schedule**. Today, the app has no way to track expected spending:

- Travel prices fluctuate constantly—hotels vary by date, activities go on sale, and meals are estimates—so forcing a single rigid number fails early planning.
- Travelers cannot compare **Card** prices visually on the **Canvas** or see how choices add up across **Sections**, days, **Categories**, and the overall **Schedule**.
- Without an optional **Trip** **Budget** cap and partial-total awareness for unpriced items, travelers have to maintain a separate spreadsheet that drifts out of sync with their **Schedule** and exported **Itinerary**.

## Solution

Add flexible min–max **Price** tracking, automatic **Schedule** rollups, and optional **Trip** **Budget** tracking across the **Vault**, Tauri app, **Itinerary** export, and `trip-planner-mcp`:

- **Single Currency & Optional `Budget` per `Trip`**: Every **Trip** carries one configurable currency (defaulting to `CNY` / Chinese RMB `¥`, editable from a curated travel list or custom 3-letter ISO code; changing currency relabels display without converting numbers) and an optional single spending cap (**Budget**).
- **Flexible Min–Max `Prices` with Inheritance & Overrides**: Both **Cards** and standalone **Schedule Entries** can hold an optional finite non-negative min–max **Price** (`0 <= min <= max`, up to 2 decimal places; `min == max` displays as an exact amount, `0–0` displays as `Free`, and unset stays distinct from `Free`). Each linked **Schedule Entry** counts once per placement, inheriting its **Card**'s **Price** by default while supporting an optional per-entry override (clearable back to inherit).
- **Optional `Category` on Standalone `Schedule Entries`**: Standalone **Schedule Entries** can pick a **Trip** **Category** (while linked **Schedule Entries** continue inheriting their **Card**'s **Category**) so logistics items roll up cleanly into the per-**Category** breakdown.
- **Hierarchical Rollups in `Schedule` Mode**: Automatically compute and display **Section** subtotals, day totals, an overall **Schedule** total, a per-**Category** breakdown (including `Uncategorized`), and **Budget** health status (**within**, **straddling**, or **over**), omitting empty subtotals and marking partial sums with an unpriced count.
- **`Canvas` Display, Opt-in `Itinerary` Export & MCP Parity**: Display **Prices** directly on **Canvas** **Cards** (and the **Schedule** **Cards** tray), add an opt-in `Include prices & budget` toggle on HTML/PDF **Itinerary** export (default `false`), and bring `trip-planner-mcp` to full read/write/rollup parity.

Visual design, typography, spacing, and interaction details are documented in the companion design brief (`design-brief.md` in this feature folder). Core architectural trade-offs are recorded in ADR-0006 (`docs/adr/0006-trip-budgeting-and-price-ranges.md`).

## User Stories

### Trip Currency & Budget Cap

1. As a traveler creating a new **Trip**, I want its currency to default to Chinese RMB (`CNY`, formatted as `¥`), so that I can start entering prices immediately without extra setup.
2. As a traveler creating or editing a **Trip**, I want to pick a different currency from common travel currencies (`CNY`, `USD`, `EUR`, `GBP`, `JPY`, `HKD`, `TWD`, `KRW`, `SGD`, `AUD`, `CAD`, `THB`, `MYR`, `CHF`) or enter a custom 3-letter ISO code, so that international trips match the currency I plan in.
3. As a traveler opening an existing **Trip** after upgrading, I want the migration to default its currency to `CNY` and leave its **Budget** unset without altering any existing **Cards** or **Schedule Entries**, so that existing **Trips** upgrade cleanly.
4. As a traveler changing a **Trip**'s currency after entering **Prices** or a **Budget**, I want existing numbers to stay intact (relabeling/reformatting only, with a clear note that numbers are not converted and zero 100x scaling drift even when switching between `CNY` and `JPY`), so that correcting a trip's currency never corrupts my numbers.
5. As a traveler, I want to set, edit, or clear an optional spending cap (**Budget**) on my **Trip** either in **Trip** settings or inline from the **Schedule** header, so that I can track whether my plan fits my spending goal.
6. As a traveler who hasn't set a **Budget**, I want **Budget** UI to stay quiet and unobtrusive while still letting me see all **Price** rollups, so that budgeting never gets in the way when I just want estimates.

### Flexible Min–Max Prices & Ownership

7. As a traveler, I want to enter a min–max **Price** range (e.g., `¥480–¥650`) on a **Card**, so that I can capture variable or sale-prone pricing without pretending it is fixed.
8. As a traveler, I want to enter a single exact **Price** (e.g., `¥480` for a booked ticket or flash sale) and see it displayed as `¥480` rather than `¥480–¥480`, so that fixed prices read cleanly.
9. As a traveler, I want to mark an item explicitly as `Free` (`0–0`) and keep that distinct from an unpriced item (`none`), so that free parks or museums count as zero rather than "missing price".
10. As a traveler, I want to enter up to 2 decimal places (e.g., `¥12.50`) while whole amounts display without trailing `.00` (`¥500`), so that small prices stay accurate without visual clutter.
11. As a traveler, I want invalid **Prices** (negative amounts, `max < min`, or malformed numbers) rejected with a clear validation message, so that rollups always stay finite and accurate.
12. As a traveler, I want to set a **Price** on standalone **Schedule Entries** (such as taxis, trains, or street food), so that quick logistics count toward my totals without requiring a **Canvas** **Card**.
13. As a traveler scheduling a reusable **Card** (such as a hotel across Day 1, Day 2, and Day 3), I want each linked **Schedule Entry** to inherit the **Card**'s **Price** by default and count once per placement, so that updating the **Card**'s **Price** automatically updates every inheriting day.
14. As a traveler with a linked **Schedule Entry** whose specific day or slot differs (e.g., a pricier Saturday night, a confirmed sale rate, or `Free` on Day 2 of a multi-day pass), I want to set a per-entry **Price** override and optionally clear it later to resume inheriting the **Card**'s **Price**.
15. As a traveler adding or editing a standalone **Schedule Entry**, I want to assign an optional **Trip** **Category** (while linked **Schedule Entries** continue inheriting their **Card**'s **Category**), so that standalone transport or meals roll up into the right **Category** bucket.
16. As a traveler deleting a **Category**, I want affected **Cards** and standalone **Schedule Entries** to be non-destructively reset to uncategorized rather than blocked or deleted, so that tidying **Categories** never loses items or **Prices**.
17. As a traveler deleting a scheduled **Card** with `DetachEntries`, I want the resulting standalone **Schedule Entry** to retain the **Card**'s **Category** and effective **Price** (preserving any entry-level override if one existed), so that detaching a **Card** never silently wipes out my totals.

### Canvas Mode & Schedule Cards Tray

18. As a traveler on the **`Canvas`** tab, I want priced **Cards** to display their formatted **Price** (`¥480–¥650`, `¥480`, or `Free`) directly on the **Card** face, so that I can visually compare options side-by-side.
19. As a traveler on the **`Canvas`** tab, I want unpriced **Cards** to stay clean and show a subtle `+ Price` trigger on hover/focus/select, and I want clicking the **Price** pill (or `+ Price`) to open a quick inline min/max popover alongside full **Card** edit form support, so that updating prices takes seconds.
20. As a traveler on the **`Schedule`** tab browsing the collapsible **`Cards` tray**, I want priced **Cards** in the tray to show their **Price** pill alongside their **Category**, so that I know what a **Card** costs before dragging it onto a day.

### Schedule Mode — Subtotals, Totals, Budget Status & Category Breakdown

21. As a traveler on the **`Schedule`** tab, I want each **Schedule Entry** to show its effective **Price** (with a subtle indicator when a linked entry overrides its **Card**'s **Price**) and allow inline editing/overriding/resetting without leaving the board.
22. As a traveler on the **`Schedule`** tab with custom **Sections**, I want each **Section** header to show the **Section**'s min–max subtotal (omitted when no entries in the **Section** are priced), so that I can see how Morning, Afternoon, or Evening adds up.
23. As a traveler on the **`Schedule`** tab, I want each Day column header to show the day's total min–max **Price** (omitted when no entries in the day are priced), so that I can balance expensive and inexpensive days side-by-side.
24. As a traveler on the **`Schedule`** tab, I want the **Schedule** header to show the overall **Schedule** total across all days, so that I always know the trip's current min–max total.
25. As a traveler with a mix of priced and unpriced entries in a **Section**, day, **Category**, or **Schedule**, I want a subtle unpriced count shown alongside the partial sum (e.g., `· 2 unpriced`), so that I never mistake a partial total for a complete one.
26. As a traveler who set a **Trip** **Budget**, I want clear visual feedback in the **Schedule** header distinguishing **within budget** (`totalMax <= budget`, showing remaining headroom), **straddling budget** (`totalMin <= budget < totalMax`, showing potential overage), and **over budget** (`totalMin > budget`, showing overage range).
27. As a traveler on the **`Schedule`** tab, I want an expandable per-**Category** breakdown showing each **Category**'s subtotal (plus `Uncategorized` when present) and unpriced count, so that I can see whether accommodation, food, or activities drive the trip cost.

### Itinerary Export, MCP Parity & Live Sync

28. As a traveler exporting an HTML or PDF **Itinerary**, I want an opt-in `Include prices & budget` toggle (defaulting to `false`, matching `Include unscheduled backup ideas`), so that I can share price-free itineraries by default or include full prices, **Section** subtotals, day totals, overall **Schedule** total, **Budget** summary, and per-**Category** breakdown when desired.
29. As an AI assistant using `trip-planner-mcp`, I want to read and write **Trip** `currency` and optional `budget`, set/clear min–max **Prices** on **Cards** and **Schedule Entries** (standalone or linked overrides), assign optional **Categories** to standalone **Schedule Entries**, and pass `include_budget` to `export_itinerary`.
30. As an AI assistant calling `get_trip` via `trip-planner-mcp`, I want the semantic response to include computed **Section** subtotals, day totals, per-**Category** breakdown, overall **Schedule** total (including unpriced counts), and **Budget** status, so that I can accurately analyze and optimize a traveler's budget without reimplementing rollup math.
31. As a traveler working side-by-side with an AI assistant while Trip Planner is open, I want external SQLite commits that update **Prices**, **Currency**, or **Budget** to live-refresh both **`Canvas`** and **`Schedule`** tabs automatically without disrupting active price/budget inline edits.

## Implementation Decisions

### Schema & Minor-Unit Storage (ADR-0006)

- **SQLite Migration (`0006_budgeting.sql`)**:
  - Alter `trips` to add `currency TEXT NOT NULL DEFAULT 'CNY'` and `budget_minor INTEGER` (nullable, non-negative check).
  - Alter `cards` to add nullable `price_min_minor INTEGER` and `price_max_minor INTEGER` (paired nullability and `0 <= price_min_minor <= price_max_minor` check).
  - Alter `schedule_entries` to add nullable `price_min_minor INTEGER`, `price_max_minor INTEGER` (same paired bounds check), and `category_id TEXT REFERENCES categories(id) ON DELETE SET NULL`, plus an index on `schedule_entries(category_id)`.
- **Uniform Fixed-Scale Integer Minor Units**:
  - Store all monetary amounts (`budget_minor`, `price_min_minor`, `price_max_minor`) as signed 64-bit integers representing hundredths of the major currency unit (`100 = 1.00`, `1250 = 12.50`, `48000 = 480.00`).
  - Keeping a fixed scale across all currencies avoids floating-point drift and guarantees lossless relabeling when switching a **Trip** between `CNY` and zero-decimal currencies like `JPY` or `KRW`.
  - Enforce a sensible upper bound (e.g., `<= 100_000_000_000` minor units / 1 billion major units per item or budget) so rollup sums never overflow `i64` or JavaScript safe integers (`Number.MAX_SAFE_INTEGER`).

### Core `VaultService` & Rollup Engine

- **Validation & Normalization Rules**:
  - Normalize `currency` by trimming and uppercasing; validate exactly 3 ASCII letters (`A-Z`). Default to `"CNY"` when omitted on `create_trip`.
  - Validate paired **Price** bounds: either both `min` and `max` are `None`, or both are `Some` with `0 <= min <= max`.
  - Validate `category_id` on **Schedule Entries**: only permitted when `card_id` is `None` (standalone); reject setting `category_id` on linked **Schedule Entries**; validate that `category_id` belongs to the same **Trip** as the entry's **Section**/**Schedule**.
- **Effective Values & Mutation Consistency**:
  - Effective **Price** of a **Schedule Entry**: if entry has its own `(price_min_minor, price_max_minor)`, use it (flagged as override when `card_id.is_some()`); otherwise if linked, inherit `linked_card`'s **Price**; otherwise `None`.
  - Effective **Category** of a **Schedule Entry**: if linked, inherit `linked_card.category_id`; otherwise use `entry.category_id`.
  - `delete_category`: inside the delete transaction, clear `category_id = NULL` on both `cards` and `schedule_entries` referencing the deleted category (and account for cleared entries or preserve clean return contracts).
  - `delete_card` with `DeleteCardMode::DetachEntries`: when converting linked entries to standalone, preserve `card.category_id` on `schedule_entries.category_id`, and if the entry does not already have an entry-level **Price** override, copy `card.price_min_minor` / `card.price_max_minor` onto the detached entry.
- **Shared Pure Rollup Semantics (Rust & TypeScript)**:
  - Define a pure rollup computation in Rust core (used by `itinerary` export and `trip-planner-mcp`) and a matching pure TypeScript domain module (used by the reactive Svelte UI) with identical semantics:
    - Each rollup bucket (`Section`, Day, `Category`, overall `Schedule`) tracks: `min_minor`, `max_minor`, `priced_count`, `unpriced_count`.
    - When `priced_count == 0`, the bucket has no monetary total (omitted in UI/export). When `priced_count > 0`, `min_minor` and `max_minor` are exact sums of priced entries (`0..=0` when all priced entries are `Free`).
    - **Category** breakdown groups every scheduled entry (linked and standalone) by its effective **Category** in the **Trip**'s **Category** sort order, followed by an `Uncategorized` bucket if any uncategorized scheduled entries exist. Only **Categories** that have at least one scheduled entry (priced or unpriced) appear in the breakdown.
    - **Budget** status when `budget_minor` is set: `Within` if `total_max <= budget`, `Straddling` if `total_min <= budget < total_max`, `Over` if `total_min > budget` (with remaining/overage min–max deltas).
- **CRUD Input Contracts**:
  - `CreateTripInput`, `UpdateTripInput`, `PatchTripInput`: add optional `currency` and optional/nullable `budget_minor` (using double-option `Option<Option<i64>>` on patch/update contracts where needed so omitted preserves and `null` clears).
  - `CreateCardInput`, `UpdateCardInput`, `UpdateCardFieldsInput`, `BatchCardInput`, plus dedicated `UpdateCardPriceInput` (`update_card_price`): support setting or clearing `(price_min_minor, price_max_minor)`.
  - `CreateStandaloneEntryInput`, `CreateLinkedEntryInput`, `UpdateScheduleEntryInput`, `PatchScheduleEntryInput`, `BatchScheduleEntryInput`: support optional/nullable `(price_min_minor, price_max_minor)` and (for standalone entries) optional/nullable `category_id`.
  - `ExportItineraryInput` / `export_itinerary_html` / `export_itinerary_html_to_file`: accept `include_budget: bool` (defaulting to `false`).

### Frontend Platform, State & UI Architecture

- **Frontend Domain Budget Module**:
  - Curated travel currency registry (`CNY` default first, `USD`, `EUR`, `GBP`, `JPY`, `HKD`, `TWD`, `KRW`, `SGD`, `AUD`, `CAD`, `THB`, `MYR`, `CHF`) with disambiguated symbol lookup (`CNY` → `¥`, `JPY` → `JP¥`, unknown 3-letter code → `<CODE> `).
  - Strict decimal parser (`"480"` → `48000`, `"12.5"` → `1250`, `"12.50"` → `1250`, rejects negatives, >2 decimals, non-finite inputs) and tabular display formatter (`Free`, single amount, en-dash range, omitting `.00`).
  - Pure rollup functions (`computeScheduleBudget`, `computeDayBudget`, `computeSectionBudget`, `resolveEffectiveEntryPrice`, `resolveEffectiveEntryCategory`, `evaluateBudgetStatus`).
- **Tauri Commands, Adapter & `VaultState`**:
  - Mirror all updated/added commands in Tauri command handlers, `VaultPersistence`, live Tauri adapter, and deterministic `stubServices`.
  - Expose reactive derived rollups on `VaultState` (or via pure domain selectors driven by `vault.activeTrip`, `vault.cards`, `vault.categories`, `vault.scheduleDays`) plus mutation helpers (`updateCardPrice`, updated `updateTrip` / `createTrip` / `createStandaloneEntry` / `updateScheduleEntry`).
  - Register inline price/budget popovers with `VaultState.setInlineEditing(...)` so external `vault-changed` refreshes defer cleanly while typing.
- **UI Components**:
  - Implement all visual and interactive surfaces described in `design-brief.md` across the Trip modal, `CardItem`, `ScheduleCardsTray`, and `ScheduleBoard`.

### Itinerary Export & MCP Server

- **HTML / PDF `Itinerary` Export**:
  - When `include_budget` is `false`, exported HTML stays unchanged from today.
  - When `include_budget` is `true`, render:
    - A print-safe **Budget Summary** card under the trip header showing the overall **Schedule** total (and unpriced count if any), **Budget** cap comparison status (when set), and a compact per-**Category** breakdown list.
    - Day total pill in each day header (when the day has priced entries).
    - Right-aligned **Section** subtotal in each **Section** header (when the **Section** has priced entries).
    - Compact **Price** pill on each priced **Schedule Entry** (and on unscheduled backup **Cards** when `include_backup_ideas` is also `true`).
- **`trip-planner-mcp` Parity**:
  - Update Trip tool schemas (`list_trips`, `get_trip`, `create_trip`, `update_trip`) with `currency` and `budget` (accepting major-unit numbers or explicit minor units? Use clean decimal major-unit numbers in MCP JSON schemas—e.g. `budget: 5000`, `priceMin: 480`, `priceMax: 650`—validated and converted cleanly to integer minor units, while also returning clear formatted display strings and exact numeric bounds in responses so AI assistants never make 100x minor-unit mistakes!).
  - Update Canvas tool schemas (`create_cards`, `create_group`, `update_card`) with optional `priceMin` / `priceMax` (convenience: supplying `priceMin` alone sets exact `priceMin == priceMax`; supplying explicit `null` clears).
  - Update Schedule tool schemas (`add_schedule_entries`, `update_schedule_entry`, `export_itinerary`) with `priceMin` / `priceMax`, standalone `categoryId`, and `includeBudget`.
  - Enrich `get_trip` semantic response with `currency`, `budget`, per-card `price`, per-entry effective `price` + `isPriceOverride` + resolved `categoryId`/`categoryName`, per-section `subtotal`, per-day `total`, and top-level `budgetSummary` (overall total, unpriced count, budget status, per-category breakdown).
  - Update `SERVER_INSTRUCTIONS` and MCP documentation (`docs/mcp.md`).

## Testing Decisions

A good test verifies observable external behavior and invariants through the highest practical seam rather than asserting internal CSS classes or private helper structure:

- **Rust Core & Migration Seam (`VaultService` integration tests)**:
  - v5-to-v6 migration test verifying existing **Trips** default to `CNY` with `budget_minor = NULL` and existing **Cards** / **Schedule Entries** remain intact.
  - Validation tests for currency codes, negative prices, `max < min`, paired nullability, cross-trip standalone entry `category_id`, and rejecting `category_id` on linked entries.
  - Behavior tests for linked **Price** inheritance, per-entry override & reset, `delete_category` clearing both **Cards** and standalone entries, `DeleteCardMode::DetachEntries` preserving **Category** and effective **Price** (respecting overrides), and exact rollup calculations (including `Free` vs unpriced and `Within`/`Straddling`/`Over` budget states).
- **Itinerary Export Seam (`itinerary.rs` tests)**:
  - Verify `include_budget = false` omits all budget/price markup (regression safety), and `include_budget = true` renders formatted prices, **Section** subtotals, day totals, overall total, unpriced counts, **Budget** status, and per-**Category** breakdown (plus backup card prices when `include_backup_ideas = true`).
- **MCP Protocol Seam (`trip-planner-mcp` integration tests)**:
  - Test full lifecycle via MCP tool calls: setting **Trip** currency & **Budget**, creating/updating priced **Cards** and standalone/overridden **Schedule Entries**, verifying `get_trip` returns exact section/day/category/overall rollups and budget status, and verifying `export_itinerary` honors `include_budget`.
- **Frontend Domain & State Seam (Vitest)**:
  - Pure unit tests for currency formatting (`CNY` vs `JPY` vs custom ISO), decimal parsing/validation, `Free` vs exact vs range formatting, and rollup calculations matching Rust semantics.
  - `VaultState` tests with `stubServices` verifying mutations, live `vault-changed` reloads, and inline-edit deferral.
- **Frontend UI & E2E Seam (Vitest + Testing Library)**:
  - Component/view tests covering Trip modal currency/budget + currency-change warning, `CardItem` price pill / quick popover / inline form, `ScheduleCardsTray` price pills, `ScheduleBoard` entry price editing / linked override & reset / standalone categories / Section subtotals / Day totals / Schedule total + Budget status + Category breakdown popover / Export `Include prices & budget` toggle.
  - End-to-end integration test (`EndToEndIntegration.test.ts`) walking a full multi-day trip workflow from creating a Trip with currency & budget through Canvas card pricing, scheduling, overriding a day's price, verifying all rollups, and exporting.

## Out of Scope

- Multi-currency conversion or live/manual exchange rates within a single **Trip**.
- Per-person / traveler-count multipliers or item quantity fields (deferred to future work).
- Separate "booked / paid / actual" payment tracking or split-expense ledger (deferred to future work).
- Per-day or per-**Category** **Budget** caps (only a single optional **Trip**-level **Budget** cap is included).
- Open-ended price bounds such as `¥50+`.

## Further Notes

- Note on MCP numeric units: exposing major-unit decimal numbers (e.g. `480`, `12.5`) on the MCP JSON boundary while storing integer 1/100 minor units in SQLite prevents LLM tool callers from accidentally off-by-100x errors (passing `500` intending `¥500` instead of `¥5.00`).
- Follow-up ideas already parked in `.scratch/price-multipliers/` and `.scratch/booking-confirmations/` can cleanly build on this foundation later without breaking the schema.
