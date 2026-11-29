# 04: Nested Auto-Layout Groups

**What to build:** Add labeled, color-coded pastel **Groups** on the **Canvas** supporting arbitrary nesting depth (for example, *Siquijor* containing *Stay*, *Restaurants*, and *Places*, with **Cards** remaining leaf items). Top-level **Groups** float freely on the **Canvas** with an optional right-edge wrap-width handle, while every **Group** automatically lays out its direct child **Cards** and sub-**Groups** in a tidy, padded wrapping flow and auto-sizes/reflows around its contents (including manually resized **Cards**). Deleting a **Group** safely promotes its direct children up one level.

**Blocked by:** 02: Custom Svelte DOM Canvas & Text/Link Cards

**Status:** ready-for-agent

- [ ] Users can create a **Group** from the top toolbar, edit its label and pastel color, and freely drag top-level **Groups** anywhere on the **Canvas**.
- [ ] Users can nest **Groups** inside other **Groups** to any depth, while **Cards** remain leaf items that cannot contain other **Cards** or **Groups**.
- [ ] Inside any **Group**, direct child **Cards** and sub-**Groups** automatically lay out in a tidy, padded wrapping flow and parent **Groups** auto-size and reflow smoothly as children are added, removed, reordered, or manually resized.
- [ ] Top-level **Groups** provide an optional right-edge horizontal handle to adjust wrap width (persisted to SQLite) while height continues to auto-fit.
- [ ] Users can drag **Cards** and sub-**Groups** to reorder them within a **Group**, move them into another **Group**, or drag them out onto the root **Canvas**; attempting to drop a **Group** into itself or any of its descendants is rejected.
- [ ] Deleting a **Group** atomically promotes its direct child **Groups** and **Cards** up one level (to its parent **Group**, or to non-overlapping positions on the root **Canvas** if top-level) without deleting any **Cards**.
- [ ] Rust **Vault** Service integration tests verify nested **Group** CRUD, cycle rejection on reparenting, child ordering, wrap-width persistence, and atomic promote-on-delete for both nested and top-level **Groups**.
- [ ] Svelte App integration tests verify creating/renaming/recoloring **Groups**, drag-in/drag-out reparenting, cycle rejection, auto-layout reflow, wrap-width adjustment, and safe promote-on-delete.
