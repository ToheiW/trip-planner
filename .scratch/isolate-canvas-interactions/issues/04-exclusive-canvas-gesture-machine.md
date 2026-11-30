# 04: Implement mutually exclusive Canvas gesture state machine with rollback and interruption safety

**What to build:** All **Canvas** pointer interactions—background pan, `Space`+drag pan, middle-mouse pan, **Card** drag/reparent, **Group** drag/reparent with cycle rejection, **Card** resize, and zoom-accurate **Group** wrap-width resize—run through one mutually exclusive gesture state machine inside `CanvasController` so overlapping gestures and concurrent preview races are impossible and interruptions or **Vault** save errors always roll back cleanly.

**Blocked by:** 03: Extract CanvasController camera lifecycle, macOS wheel zoom, and snapshot-safe saves

Status: resolved

- [x] `CanvasController` replaces overlapping pointer flags with a single discriminated-union gesture state machine (`idle | pan | dragCard | dragGroup | resizeCard | resizeGroupWrapWidth | committing`) that ignores new mutating pointer starts unless `idle` (preventing concurrent preview/commit races).
- [x] Travelers on macOS can pan via empty-**Canvas** left-drag, holding `Space` + left-drag anywhere over **Cards**/**Groups** (with grab cursor feedback and ignored inside editable inputs), or middle-mouse drag, while **Card**-to-**Schedule** cross-pane drag in active **Trip** state remains untouched.
- [x] Starting a **Group** wrap-width resize on an auto-width **Group** converts the measured screen width to world pixels by dividing by the current zoom level before clamping to the shared wrap-width bounds, preventing sudden width jumps while zoomed.
- [x] Pressing `Escape` cancels and rolls back any active drag, resize, or pan (and when `idle`, dismisses overlays in order: lightbox, scheduled-**Card** delete confirmation, schedule popover, then inline **Card**/**Group** editor); `pointercancel`, window `blur`, **Trip** switch, and `dispose()` also cancel and roll back active gestures cleanly and exit `Space`-pan mode.
- [x] Failed **Vault** saves during drag, reparent, **Card** resize, or **Group** wrap-width commit roll the item back to its exact pre-gesture baseline via `PreviewSession`, report the error, and return the gesture machine to `idle`; rejected **Group** cycle drops also roll back and report the cycle error; completed image **Card** drags suppress the stray click that would otherwise open the lightbox.
- [x] Headless `CanvasController` unit tests (with fake geometry, no app mount) verify every gesture transition, `committing` race blocking, `Space`+drag and middle-mouse pan, editable-target suppression, zoom-scaled wrap-width measurement, `Escape`/`pointercancel`/`blur`/**Trip**-switch/`dispose()` cancellation, and **Vault** commit rollback, while all existing frontend suites pass.

## Answer

Implemented the mutually exclusive discriminated-union gesture state machine in `src/lib/canvas/CanvasController.svelte.ts` with `Space`+drag and middle-mouse panning (including over Card sub-elements with descendant grab/grabbing cursor override), zoom-accurate auto-width Group resizing, `committing` race blocking, Vault error and interruption rollback, scoped post-drag/post-pan image lightbox click suppression, and comprehensive headless tests.

## Comments

Implemented in `0d2db93`, merged into `feat/isolate-canvas-interactions` at `cfcfd6d`, with `CardItem.svelte` `Space`/middle-mouse pan passthrough, descendant grab cursor overrides, and image-click suppression scoping fixed in code review (`6279c68`, merged at `0c13378`).
