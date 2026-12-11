# 02: Canvas Category pills, inline manager, and spotlight filtering

**What to build:** Deliver the full **`Canvas`** **Category** user experience following the companion `design-brief.md`: a shared accessible 7-color **Category** pill style system distinct from pastel **Groups**, editable **Category** pills and inline category selection on **Canvas** **Cards**, a **Category** filter strip on the **Canvas** toolbar that dims non-matching **Cards** in place (spotlight mode without collapsing or reflowing **Groups**), and an inline `Categories` manager popover on the toolbar for creating, renaming, recoloring, and deleting **Categories**.

**Blocked by:** 01 (Trip Categories persistence, migration, Tauri commands, and VaultState foundation)

**Status:** resolved

- [x] A shared **Category** palette module maps the 7 pastel keys (`sky`, `mint`, `lavender`, `peach`, `rose`, `lemon`, `sand`) to high-contrast (≥4.5:1) rounded-full pills with a colored dot and hue-tinted ink, visually distinct from **Group** frames.
- [x] Every **Card** on the **Canvas** with a **Category** displays its colored **Category** pill; clicking the pill (or a quiet `+ Category` trigger on hover/focus/select for uncategorized **Cards**) opens an inline picker popover to assign, change, or clear (`None`) the **Category**, and the **Card** inline edit form also lets users set or clear the **Category**.
- [x] The **Canvas** toolbar renders **Category** filter chips (`All`, each Trip **Category** with colored dot and count, and `Uncategorized` when uncategorized **Cards** exist); activating a filter smoothly dims non-matching **Cards** in place (spotlight mode) without hiding them or causing auto-layout **Groups** to shrink or jump, and clicking the active chip or `All` clears the filter.
- [x] A `Categories` button on the **Canvas** toolbar opens a non-modal inline manager popover (escaping clipped containers and dismissible via Escape / outside click) supporting creating new **Categories** (name + 7-swatch color picker), inline renaming/recoloring, and non-destructive deletion, while registering inline-edit activity so external MCP reloads defer cleanly.
- [x] Clicking a **Card**'s scheduled day badge on the **Canvas** invokes tab-aware jump-to-schedule navigation (so it lands directly on the **`Schedule`** tab and highlights the entry once Ticket 03 wires the shell).
- [x] Automated Vitest component tests verify **Category** pills, inline assignment/clearing, spotlight dimming with **Groups** intact, and inline **Category** CRUD on the **Canvas**.

## Comments

- Resolved on `feat/trip-categories-and-schedule-tabs` (`ecebfd3`; follow-up polish & code-review fixes in `6f62bad`, `6e4a710`).
