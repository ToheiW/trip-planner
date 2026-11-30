# 03: Extract CanvasController camera lifecycle, macOS wheel zoom, and snapshot-safe saves

**What to build:** All **Canvas** camera state, coordinate math, macOS wheel pan and cursor-anchored pinch/`Cmd`-scroll zoom, snapshot-safe debounced camera saves, reliable async auto-Fit-All for uninitialized **Trips**, and **Canvas**-local UI state live inside one deep `CanvasController` module behind the existing **Canvas** context and can be tested directly without mounting the application.

**Blocked by:** 01: Share Canvas zoom, Card size, and Group wrap-width bounds across frontend and Vault; 02: Isolate Canvas DOM geometry adapter and make Group helpers pure

Status: resolved

- [x] A deep `CanvasController` module (accepting active **Trip** state and the injected **Canvas** geometry adapter) owns camera state (`panX`, `panY`, `zoom`), world/client coordinate conversion, center placement, toolbar Zoom In/Out and Fit All, and **Canvas**-local UI state (selection, inline editor targets, schedule popover, image lightbox, scheduled-**Card** delete confirmation, and post-drag image click suppression).
- [x] Trackpad two-finger scroll pans the **Canvas**, while both trackpad pinch (`ctrlKey`) and macOS `Cmd`+scroll (`metaKey`) zoom smoothly anchored at the pointer position and clamp zoom via the shared bounds.
- [x] Debounced camera persistence captures an immutable `{ tripId, cameraX, cameraY, cameraZoom }` snapshot, flushes that exact snapshot immediately on **Trip** switch or controller `dispose()`, cancels any pending timer so none can fire after unmount, and reports failed camera saves without snapping live pan/zoom backward.
- [x] Opening or switching to a **Trip** synchronizes the camera once the **Trip** snapshot finishes loading (`loadedTripId` matches the active **Trip**), restoring saved camera coordinates for initialized **Trips** and automatically framing root **Cards**/**Groups** with non-persisted Fit All for uninitialized **Trips**.
- [x] Headless `CanvasController` tests (using active **Trip** state, stub services, and a fake geometry adapter without mounting the app) verify camera math, pinch and `Cmd`+scroll cursor-anchored zoom, snapshot-safe debounced flush on **Trip** switch and `dispose()`, async uninitialized-**Trip** auto-Fit-All, and non-snapping error reporting, while all existing frontend suites pass.

## Answer

Added `src/lib/canvas/CanvasController.svelte.ts` and headless tests in `src/lib/canvas/CanvasController.test.ts` owning Canvas camera state, coordinate transforms, macOS trackpad pan and cursor-anchored pinch/`Cmd`+scroll zoom, snapshot-safe debounced persistence with Trip-switch/`dispose()` flush and async-switch safety guards, `loadedTripId`-gated auto-Fit-All, and Canvas UI state.

## Comments

Implemented in `02d929f`, merged into `feat/isolate-canvas-interactions` at `39e279f`, with async Trip-switch camera-write guards added in code review fixes (`6279c68`, merged at `0c13378`).
