# 01: Price multipliers (travelers / per-person and quantity)

**Status:** needs-triage

**Summary:** Extend the flat **Price** model with multipliers (e.g., a **Trip**-level traveler count with per-person vs. total pricing, and/or per-item quantities such as tickets or nights) so **Section** subtotals, day totals, and the overall **Schedule** total scale automatically when traveler counts or quantities change.

## Context

- Deferred during the initial budgeting design so v1 keeps every **Price** on a **Card** or **Schedule Entry** as a simple flat total (`min–max`).
- Builds on top of single-currency **Trip** budgeting and linked **Schedule Entry** **Price** inheritance/overrides.

## Open questions to resolve before implementation

- Should multipliers be modeled as a **Trip**-level traveler count (with a per-person vs. total toggle per item), an arbitrary per-item quantity, or both?
- When a **Card** is linked to multiple **Schedule Entries**, should each placement inherit the **Card**'s multiplier/mode with optional per-entry override?
- How should unit vs. multiplied amounts display on **Canvas** **Cards**, **Schedule Entries**, and exported **Itineraries** without cluttering compact cards?
- Should MCP tools expose multiplier fields and return both unit and effective totals?

## Comments

- Saved as a future feature ticket during budgeting design.
