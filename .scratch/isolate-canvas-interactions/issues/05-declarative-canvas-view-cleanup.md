# 05: Slim Canvas view with extracted Toolbar, modals, deduplicated helpers, and canonical naming

**What to build:** The **Canvas** view component becomes a thin ~200–250 line declarative surface restoring ADR-0002's interaction footprint, with the **Canvas** Toolbar and **Canvas** modal dialogs extracted into focused presentational sub-components, duplicated **Vault** helpers removed, and avoided "viewport" terminology replaced with canonical **Canvas**/surface naming.

**Blocked by:** 04: Implement mutually exclusive Canvas gesture state machine with rollback and interruption safety

Status: resolved

- [x] The **Canvas** Toolbar and **Canvas** modals (image lightbox and scheduled-**Card** delete confirmation) are extracted into small presentational sub-components consuming `CanvasController` / **Canvas** context.
- [x] Duplicated state/persistence helpers in the **Canvas** view (root **Card**/**Group** filtering, linked-**Schedule Entry** lookup, and duplicate image file import/extension checks) are removed in favor of delegating directly to active **Trip** state.
- [x] Legacy "viewport" handler and identifier names in the **Canvas** module are renamed to canonical **Canvas**/surface terminology matching the domain glossary, and the **Canvas** view component is reduced to a clean declarative surface (~200–250 lines).
- [x] Full frontend test suite, headless `CanvasController` suite, Svelte type check, production Vite build, and full Rust **Vault** and **Itinerary** test suite all pass with zero warnings or regressions.

## Answer

Extracted `CanvasToolbar.svelte`, `CanvasLightbox.svelte`, and `DeleteScheduledCardModal.svelte`, consolidated dropped-image import and `IMAGE_EXTENSIONS` into `VaultState.svelte.ts`, removed duplicated helpers and legacy `"viewport"` identifiers, and slimmed `src/lib/components/Canvas.svelte` to 104 lines with all frontend and Rust suites passing.

## Comments

Implemented in `fc788dd`, merged into `feat/isolate-canvas-interactions` at `8e95ed7`, and verified after code review fixes (`0c13378`).
