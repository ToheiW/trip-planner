# UI Design Brief — Trip Categories & Tabbed Canvas / Schedule Board

## 1. Job, Audience, and Mode

- **Surface Mode:** **Operate** (precision, earned familiarity, scanability, restrained accents; the interface disappears into planning work).
- **Audience & Scene:** A traveler organizing travel ideas and rough day plans on a macOS desktop app (often side-by-side with an AI assistant via MCP), switching fluidly between gathering/comparing places and arranging Day 1 / Day 2 / Day 3 chronologically.
- **Visual Authority:** Preserve Trip Planner's incumbent **Warm Editorial Travel Studio** visual world (`src/app.css`): warm paper canvas (`--surface-canvas: #f4f2ec`), warm linen chrome (`--surface-sidebar: #f7f5f0`, `--surface-toolbar: #f9f7f2`), crisp elevated cards (`--surface-elevated: #ffffff`), warm charcoal ink (`--ink-primary: #1c1917`, `--ink-secondary: #524d47`, `--ink-muted: #6b655e`), stone hairline borders, and **Atlas Teal** (`--accent: #0f766e`) reserved strictly for primary actions, active states, and focus rings.

## 2. Structural & Interaction Thesis

Replace the narrow single-day right-hand **Schedule** drawer with two calm, peer workspace tabs — **`Canvas`** and **`Schedule`** — over the same underlying **Trip** data, unified by Trip-scoped **Categories** (`Places to Go`, `Places to Eat`, `Places to Stay`, plus custom user-defined categories).

- **Top Trip Header (`h-14`):** Calm 3-zone bar: left Trip title & date metadata (plus sidebar expand button when collapsed), center segmented tab control (`Canvas` | `Schedule` with subtle tabular entry count on `Schedule`), right Trip actions (`Edit Trip`, `Delete Trip`). The active tab sits as a crisp elevated white pill with `--shadow-xs` inside a recessed `--surface-hover` track (`role="tablist"` / `role="tab"`, ArrowLeft/ArrowRight navigation, `⌘.` toggles between tabs).
- **Category Visual System (Distinct from `Groups`):**
  - Reuse the 7 cohesive pastel hues (`sky`, `mint`, `lavender`, `peach`, `rose`, `lemon`, `sand`) with default mappings: `Places to Go` → `sky`, `Places to Eat` → `peach`, `Places to Stay` → `lavender`.
  - **Category Pill:** Compact rounded-full badge (`h-5 px-2 text-[11px] font-medium`) with a `6px` tinted dot and hue-matched high-contrast ink (≥ 4.5:1; never neutral gray on pastel tint). Never use one-sided accent bars on rounded boxes.
- **`Canvas` Tab Enhancements:**
  - **Card Category Control:** Assigned **Categories** render as a clickable pill directly on the **Card**; clicking opens an inline category picker popover (escaped cleanly above overflow) to reassign or clear (`None`). Uncategorized **Cards** keep a quiet `+ Category` trigger on hover/focus/select and inside the inline edit form.
  - **Toolbar Category Filter & Manager:** Right of the primary creation buttons (`+ Add Card`, `+ Add Group`, `Import Images`), show compact **Category** filter chips (`All`, each Trip **Category** with colored dot + tabular count, `Uncategorized` when present) plus a `Categories` button opening an inline **Category Manager Popover** (add with name + 7-color swatches, inline rename/recolor, non-destructive delete).
  - **Spotlight Filtering:** Filtering by a **Category** dims non-matching **Cards** (`opacity-25`, 150ms `--ease-out-expo`) in place without hiding them or reflowing auto-layout **Groups**.
- **`Schedule` Tab — Full-Width Multi-Day Visual Board:**
  - **Sub-header Toolbar (`min-h-11`, `--surface-toolbar`):** Left `Cards` tray toggle (showing open state + unscheduled count), center compact trip summary (`N entries · M days`, tabular numerals — reserving natural space for future trip budget & distance rollups), right `Export Itinerary` button with its inline HTML / PDF + backup-ideas popover.
  - **Collapsible Left-Hand `Cards` Tray (`w-[296px]`, `--surface-sidebar`):**
    - Sticky tray header with search input (`Filter cards…`), `Unscheduled` toggle pill, and scrollable **Category** filter chips (`All`, Trip **Categories**, `Uncategorized`).
    - Compact draggable **Card** rows (`--surface-elevated` card surface, optional 48×48 thumbnail respecting `imageFit`, title, **Category** pill, scheduled day badge e.g. `Day 1, 3`, and a quick `+` click-to-schedule popover button for non-drag/keyboard use).
    - Actionable empty states: empty Trip links straight back to `Canvas`; empty filtered tray offers `Reset filters`.
  - **Horizontal Multi-Day Column Board (`flex-1 overflow-x-auto`, `--surface-canvas`):**
    - Side-by-side vertical Day columns (`w-[316px] shrink-0`, recessed `--surface-panel` track with hairline `--border-subtle`) so white **Schedule Entry** cards sit cleanly at one elevation level with zero nested card-in-card clutter.
    - **Day Column Header:** Draggable for day reordering (plus accessible move left/right controls on hover/focus), displays `Day N`, optional formatted date (`May 12`), tabular entry count, and compact `+ Section` and `+ Note` triggers. Structurally leaves clean header room for future daily budget/distance totals.
    - **Progressive `Sections`:** When a day only has its default `All-Day` **Section**, omit the redundant `All-Day` subheader so rough planning reads as a clean vertical stack of **Cards** (with the full column body acting as the drop zone). Once custom **Sections** (`Morning`, `Afternoon`, `Evening`, or user-named) are added, show crisp section dividers with rename/reorder/delete and per-section drop targets.
    - **Visual `Schedule Entry` Cards:**
      - *Linked **Card** entries:* crisp elevated white tile with optional photo header (`h-28`, respecting `imageFit`), title, colored **Category** pill, warm note callout if entry notes exist, expandable linked-card note preview, clickable source domain, and hover/focus actions (`Show on Canvas`, `Edit`, `Move`, `Remove`). Vertical gaps between consecutive entries naturally form the future slot for leg-by-leg distance connectors.
      - *Standalone entries:* lighter compact text tile (no empty image box) with title, optional notes, and hover/focus actions (`Edit`, `Move`, `Remove`).
    - **Trailing `+ Add Day` Column:** Subtle dashed column target (`w-[200px] shrink-0 self-start`) at the right edge of the board to append a day in one click.
  - **Bidirectional Navigation:** Clicking a **Card**'s day badge on `Canvas` switches to `Schedule` and scrolls/highlights that entry with a brief Atlas Teal focus ring; clicking `Show on Canvas` on `Schedule` switches to `Canvas` and pans/selects that **Card**.

## 3. Craft Floor & Accessibility Guardrails

- **No eyebrows/kickers** above headings; **no emoji** standing in for icons (use authored 1.5–1.75px stroke SVGs); **no modals** for lightweight inline tasks (use popovers/inline editors that escape `overflow: hidden` ancestors via fixed/anchored positioning or clean z-index stacking).
- **Complete interactive states:** every button, chip, drop target, input, and popover handles default, hover, focus-visible, active, disabled, loading, empty, and error states.
- **Motion restraint:** 150–200ms `var(--ease-out-expo)` for state feedback (tab switch, spotlight dim, drop target highlight, highlight pulse); respect `prefers-reduced-motion: reduce`.
- **Keyboard & a11y:** proper ARIA `tablist`/`tab`/`tabpanel`, Escape dismisses popovers and inline forms, drag interactions always have click/keyboard equivalents (`+` quick-add in tray, Move menu on entries, keyboard day reorder).
