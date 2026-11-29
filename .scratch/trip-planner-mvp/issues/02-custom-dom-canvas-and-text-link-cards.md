# 02: Custom Svelte DOM Canvas & Text/Link Cards

**What to build:** Build the infinite dot-grid **Canvas** directly in Svelte using GPU-accelerated CSS transforms and Pointer Events (per ADR-0002), complete with macOS trackpad two-finger panning, pinch-to-zoom, a clean top toolbar, per-**Trip** persisted camera pan/zoom, and loose **Cards** supporting text and clickable links. Users can spawn blank, plain-text, or URL **Cards** (via toolbar or `Cmd+V`), drag them freely on the **Canvas**, edit `title`, `notes`, and `source_url` via on-demand inline/popover editing, open URLs in their default macOS browser, and delete **Cards**.

**Blocked by:** 01: App Shell, Vault Initialization & Trip CRUD

**Status:** ready-for-agent

- [ ] The **Canvas** renders an infinite zoom-tracked dot-grid background with smooth two-finger panning, trackpad pinch-to-zoom (`wheel` with `ctrlKey`), and top-toolbar controls for adding a blank **Card**, zooming in/out, fitting all content to view, and deleting the selected item.
- [ ] Each **Trip** persists its last **Canvas** pan and zoom position and restores it when switching back (defaulting to fit-all on first open).
- [ ] Pressing `Cmd+V` on an empty **Canvas** (when no text input is focused) with a URL spawns a link **Card** with `source_url` populated and a readable domain-derived default title; pressing `Cmd+V` with plain text spawns a text-note **Card**.
- [ ] Every **Card** supports optional `title`, `notes`, and `source_url`, renders cleanly in read mode on the **Canvas**, and opens on-demand inline/popover editing on double-click or clicking its edit control.
- [ ] Clicking a **Card**'s source URL opens it in the user's default macOS browser via the platform adapter.
- [ ] Users can select, drag freely to reposition (persisted to SQLite), and delete **Cards** from the **Canvas** via the toolbar or Delete/Backspace key.
- [ ] Rust **Vault** Service integration tests verify **Card** CRUD, position updates, and per-**Trip** camera persistence.
- [ ] Svelte App integration tests verify **Canvas** pan/zoom, `Cmd+V` routing (respecting focused inputs vs. empty **Canvas**), **Card** drag/edit/delete, and URL launch calls through the platform adapter.
