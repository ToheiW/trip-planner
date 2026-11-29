# 05: Slim Canvas view with extracted Toolbar, modals, deduplicated helpers, and canonical naming

**What to build:** The **Canvas** view component becomes a thin ~200–250 line declarative surface restoring ADR-0002's interaction footprint, with the **Canvas** Toolbar and **Canvas** modal dialogs extracted into focused presentational sub-components, duplicated **Vault** helpers removed, and avoided "viewport" terminology replaced with canonical **Canvas**/surface naming.

**Blocked by:** 04: Implement mutually exclusive Canvas gesture state machine with rollback and interruption safety

Status: ready-for-agent

- [ ] The **Canvas** Toolbar and **Canvas** modals (image lightbox and scheduled-**Card** delete confirmation) are extracted into small presentational sub-components consuming `CanvasController` / **Canvas** context.
- [ ] Duplicated state/persistence helpers in the **Canvas** view (root **Card**/**Group** filtering, linked-**Schedule Entry** lookup, and duplicate image file import/extension checks) are removed in favor of delegating directly to active **Trip** state.
- [ ] Legacy "viewport" handler and identifier names in the **Canvas** module are renamed to canonical **Canvas**/surface terminology matching the domain glossary, and the **Canvas** view component is reduced to a clean declarative surface (~200–250 lines).
- [ ] Full frontend test suite, headless `CanvasController` suite, Svelte type check, production Vite build, and full Rust **Vault** and **Itinerary** test suite all pass with zero warnings or regressions.
