# Trip-Scoped Categories and Tabbed Canvas/Schedule Board

Model **Categories** as Trip-scoped, user-defined, single-assignment metadata on **Cards** (independent of **Groups**), and replace the collapsible right-hand **Schedule** drawer with two peer top-level tabs: **`Canvas`** and a full-width multi-day **`Schedule`** board.

## Considered Options

- **Separate per-category `Canvas` tabs (`Places to Go`, `Places to Eat`, `Places to Stay`, `Schedule`)**: Gives each place type an isolated canvas, but prevents side-by-side spatial comparison across categories (such as comparing a hotel against nearby sights and restaurants for distance and budget) and splits a **Trip**'s single **Canvas** model.
- **Derive place types from starter `Groups` or a hard-coded `Go`/`Eat`/`Stay` enum**: Simpler initially, but regrouping **Cards** by neighborhood breaks Group-derived types, and a fixed enum unnecessarily restricts trips whose relative-distance or budgeting workflow spans custom categories.
- **Multiple free-form `Tags` per `Card`**: Flexible for arbitrary labeling, but causes double-counting in future budget-by-category rollups when a **Card** carries more than one tag.
- **Keep both the right-hand `Schedule` drawer and the full-width `Schedule` tab**: Preserves direct spatial canvas-to-drawer dragging, at the cost of maintaining two separate **Schedule** editors as future distance and budgeting features land.

## Consequences

New **Trips** keep a clean blank **Canvas** while both new and migrated existing **Trips** start with `Places to Go`, `Places to Eat`, and `Places to Stay` pre-seeded in their customizable **Category** picker (non-destructive deletion resets affected **Cards** to uncategorized). **Groups** remain purely spatial, any selected **Card** can serve as a future relative-distance anchor, single-assignment **Categories** guarantee non-overlapping future budget buckets, and the horizontal Day 1 / Day 2 / Day 3 **Schedule** board provides natural slots for future daily budget headers and leg-by-leg distance connectors while pairing with a collapsible **Cards** tray and inline `Add to Day…` popovers on **Canvas** **Cards**.
