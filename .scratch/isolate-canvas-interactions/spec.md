# Isolate Canvas Camera and Pointer Gestures in One Deep Module

Status: ready-for-agent

## Problem Statement

A traveler spends most of their planning time on a **Trip**'s **Canvas**—panning across ideas, zooming into **Cards**, dragging **Cards** into **Groups**, and resizing **Cards** and **Groups** to compare options visually. Today, all of that interaction logic is tangled inside a 1,000+ line **Canvas** component alongside toolbar markup, modal dialogs, duplicated persistence helpers, and raw DOM queries, creating several concrete reliability and usability problems:

- Pointer interactions are tracked across three independent nullable flags (dragging, panning, and resizing) with two separate preview handles, making overlapping gestures possible, leaving active gestures stuck if interrupted by window blur, pointer cancellation, or `Escape`, and allowing a new gesture to race with an in-flight save.
- Camera persistence only remembers the target **Trip** ID rather than a snapshot of the camera coordinates and zoom level, depends on fragile statement ordering during **Trip** switches, and never flushes or cancels its pending debounce timer when the **Canvas** unmounts.
- Opening or switching to a **Trip** whose camera has never been initialized triggers the auto-fit check before the **Trip**'s **Cards** and **Groups** finish loading, leaving the **Canvas** un-fitted instead of framing the traveler's content.
- Resizing an auto-width **Group** while zoomed in or out measures its on-screen pixel width without dividing by the current zoom level, causing the **Group** width to snap abruptly on the first pointer movement.
- Panning on macOS requires hunting for empty **Canvas** background or using two-finger trackpad scroll; holding `Space` to pan over a crowded **Canvas**, middle-mouse panning, and `Cmd`+scroll zooming with an external mouse are not supported.
- **Card** size limits, **Group** wrap-width limits, and zoom limits are duplicated across multiple frontend modules and the Rust **Vault** backend—with **Group** wrap-width limits already out of sync between frontend dragging and backend validation.
- Testing **Canvas** camera math, gestures, hit-testing, and error rollback requires mounting the entire application shell and stubbing browser layout rects because pure interaction logic is tightly coupled to raw DOM queries.

## Solution

Extract **Canvas** camera management, snapshot-safe debounced persistence, a mutually exclusive pointer gesture state machine with interruption and error rollback, and **Canvas**-local UI state into one deep **Canvas** controller module behind the existing **Canvas** context, backed by a small injected geometry/hit-test adapter and a single cross-language source of truth for **Canvas** size and zoom bounds.

For travelers, panning and zooming feel native on macOS (empty-**Canvas** drag, two-finger scroll, pinch and `Cmd`+scroll cursor-anchored zoom, `Space`+drag pan, and middle-mouse pan), newly opened uninitialized **Trips** frame their **Cards** and **Groups** reliably, zoomed **Group** resizing tracks smoothly without jumping, interrupted or failed drags and resizes always roll back cleanly, and switching **Trips** never corrupts or drops camera saves. For maintainers, the **Canvas** view shrinks to a thin declarative surface (~200–250 lines) with small presentational Toolbar and modal sub-components, bounds live in one place for both TypeScript and Rust, pure **Group** helpers contain zero DOM queries, and every camera and gesture behavior can be tested directly without mounting the full app.

## User Stories

### Camera Navigation & macOS Controls

1. As a traveler on macOS, I want two-finger trackpad scrolling over the **Canvas** to pan smoothly in any direction, so that exploring a large **Trip** feels natural.
2. As a traveler on macOS, I want trackpad pinch-to-zoom over the **Canvas** to zoom smoothly anchored at my pointer position, so that the **Card** or **Group** under my cursor stays in place.
3. As a traveler using an external mouse on macOS, I want holding `Cmd` while scrolling the mouse wheel over the **Canvas** to zoom anchored at my pointer position, so that zooming works intuitively without a trackpad.
4. As a traveler, I want left-clicking and dragging on empty **Canvas** background to pan the **Canvas** and clear selection and inline editors, so that I can reposition my view quickly.
5. As a traveler with a crowded **Canvas**, I want to hold `Space` and left-drag anywhere over **Cards** or **Groups** (with a grab cursor) to pan without moving items, so that I never have to hunt for empty background space.
6. As a traveler typing inside an input, textarea, select, or content-editable field, I want holding or pressing `Space` never to activate **Canvas** pan mode, so that text editing is never interrupted.
7. As a traveler using a three-button mouse, I want middle-clicking and dragging anywhere on the **Canvas** to pan the **Canvas**, so that panning works effortlessly alongside left-click item manipulation.
8. As a traveler, I want Zoom In, Zoom Out, and Fit All toolbar controls to clamp zoom within consistent minimum and maximum limits and save the resulting camera position immediately, so that toolbar navigation is predictable.
9. As a traveler, I want newly created or pasted **Cards** and **Groups** to appear centered in my current **Canvas** view regardless of current pan and zoom, so that new items never spawn off-screen.

### Camera Persistence & Trip Switching

10. As a traveler, I want panning and zooming to persist my **Trip**'s camera position via a debounced save that captures the exact **Trip** ID, pan coordinates, and zoom level at the moment of change, so that switching **Trips** mid-debounce can never save one **Trip**'s camera onto another **Trip**.
11. As a traveler, I want switching away from a **Trip** or closing/unmounting the **Canvas** while a debounced camera save is pending to flush that exact camera snapshot immediately and cancel the pending timer, so that recent navigation is never lost and no stale timer fires after unmount.
12. As a traveler opening or switching to a **Trip** whose camera has never been saved yet, I want the **Canvas** to wait until that **Trip**'s **Cards** and **Groups** finish loading and then automatically frame them with Fit All, so that existing content is immediately visible instead of sitting off-screen.
13. As a traveler opening a **Trip** that already has a saved camera, I want the **Canvas** to restore my saved pan and zoom accurately once the **Trip** loads, so that I resume exactly where I left off.
14. As a traveler, I want a failed background camera save to surface an error message without snapping my live **Canvas** pan or zoom backward while I am scrolling, so that transient persistence errors do not fight my navigation.

### Exclusive Pointer Gestures, Rollback & Interruption Safety

15. As a traveler, I want dragging a **Card**, dragging a **Group**, resizing a **Card**, resizing a **Group**'s wrap width, and panning the **Canvas** to be mutually exclusive interactions, so that two pointer gestures can never overlap or corrupt each other.
16. As a traveler, I want a new pointer gesture to be ignored while a previous drag or resize save is still committing to the **Vault**, so that rapid clicks cannot cause concurrent preview sessions to race or overwrite each other.
17. As a traveler, I want dragging a root **Card** or **Group** to preview its movement in world coordinates and persist its new position on release, so that repositioning feels immediate and accurate at any zoom level.
18. As a traveler, I want dragging a **Card** or **Group** over a valid target **Group** to highlight that target **Group** and insert the item at the pointer's child index on release, so that organizing items into nested **Groups** feels clear and responsive.
19. As a traveler, I want dragging a **Group** over itself or one of its descendant **Groups** to highlight the target as rejected, show an error message on release, and roll back the **Group** to its original position, so that circular nesting is prevented without leaving the **Canvas** out of sync.
20. As a traveler, I want dragging a nested **Card** or **Group** out onto empty **Canvas** space to extract it to the root **Canvas** at the dropped world coordinates, so that ungrouping is effortless.
21. As a traveler, I want dragging an image **Card** to suppress the stray click event that follows pointer release, so that finishing a drag never accidentally opens the full-screen image lightbox.
22. As a traveler, I want pressing `Escape` during an active drag, resize, or pan to cancel the gesture immediately and restore the **Card** or **Group** to its pre-gesture position or size, so that I can abort an accidental move cleanly.
23. As a traveler, I want pressing `Escape` while no gesture is active to close open **Canvas** overlays cleanly (lightbox, then scheduled-**Card** delete confirmation, then schedule popover, then inline **Card** or **Group** editor), so that keyboard dismissal behaves consistently.
24. As a traveler, I want pointer cancellation (`pointercancel`), window focus loss (`blur`), switching **Trips**, or unmounting the **Canvas** during an active drag, resize, or pan to cancel and roll back the gesture cleanly and exit `Space`-pan mode, so that an interrupted gesture never gets stuck.
25. As a traveler, I want a failed **Vault** save after moving, reparenting, or resizing a **Card** or **Group** to roll the item back to its exact pre-gesture state, display the error message, and leave the **Canvas** ready for further interaction, so that displayed state always matches persisted **Vault** state.

### Zoom-Accurate Resizing & Single-Source Bounds

26. As a traveler resizing a **Card**, I want its width and image height to stay clamped within consistent minimum and maximum bounds both during live preview and after saving to the **Vault**, so that the **Card** never snaps unexpectedly upon save.
27. As a traveler resizing an auto-width top-level **Group** while zoomed in or out on the **Canvas**, I want the resize to start from the **Group**'s true world width rather than its scaled screen width, so that the **Group** never jumps abruptly when I begin dragging its right edge.
28. As a traveler resizing a **Group**'s wrap width, I want the minimum and maximum wrap-width limits to match across **Group** layout, live resize preview, and **Vault** validation, so that a width allowed by the resize handle is never rejected by the **Vault**.
29. As a traveler, I want the **Vault** to continue rejecting invalid non-positive or non-finite camera zoom values and out-of-range **Group** wrap widths with clear validation errors while clamping positive finite zoom and **Card** dimensions to the shared bounds, so that invalid geometry can never corrupt saved **Trips**.

### Maintainability, Terminology & Testability

30. As a maintainer, I want all **Canvas** camera, gesture, selection, editing, popover, lightbox, and delete-confirmation state consolidated in one deep **Canvas** controller module behind the existing **Canvas** context, so that the **Canvas** view component stays a thin ~200–250 line declarative surface restoring ADR-0002's interaction footprint.
31. As a maintainer, I want the **Canvas** Toolbar and **Canvas** modal dialogs (image lightbox and scheduled-**Card** delete confirmation) extracted into small presentational sub-components and duplicated **Vault** helpers removed, so that each component has one clear responsibility.
32. As a maintainer, I want pure **Group** helper functions completely free of raw DOM queries, with DOM bounding-box measurement and hit-testing isolated behind a small injected geometry adapter, so that **Canvas** interactions can be tested directly without mounting the application or mocking browser layout.
33. As a maintainer, I want **Canvas** zoom, **Card** dimension, and **Group** wrap-width bounds defined once in a single shared configuration file consumed by both TypeScript and Rust, so that frontend previews and backend persistence can never drift apart.
34. As a maintainer, I want **Canvas** interaction naming to use the canonical glossary term **Canvas** (and surface) instead of the avoided term "viewport", so that code matches the project's domain language.

## Implementation Decisions

### Single Deep Canvas Controller Module

- Introduce one Svelte-runes **Canvas** controller class providing the existing **Canvas** context contract to **Canvas**, **Card**, **Group**, and extracted presentational sub-components.
- The controller owns all **Canvas**-local ephemeral state:
  - Camera coordinates and zoom (`panX`, `panY`, `zoom`), world/client coordinate conversion, center placement calculation, Fit All framing, and snapshot-safe debounced camera persistence.
  - The mutually exclusive pointer gesture state machine and `Space`-pan modifier state.
  - Drop-target highlight and rejected-drop-target state for drag feedback.
  - Selection (`selectedCardId`, `selectedGroupId`), inline editor state (`editingCardId`, `editingGroupId`), schedule popover target (`schedulePopoverCardId`), image lightbox target (`lightboxCardId`), scheduled-**Card** delete confirmation target (`pendingDeleteCard`), and post-drag image click suppression.
- All durable **Trip**, **Card**, **Group**, and **Schedule** mutations and `PreviewSession` rollback continue to be delegated to the existing active **Trip** state (`VaultState`).
- Rename avoided "viewport" handler and helper names to **Canvas** / surface terminology (`handleCanvasWheel`, `handleCanvasPointerDown`, `handleCanvasDrop`, etc.) to conform with the domain glossary.

### Exclusive Pointer Gesture State Machine

- Replace the three independent nullable gesture variables and two separate preview references with one discriminated union state machine:
  - `idle`
  - `pan` (origin client position, origin pan coordinates, moved flag)
  - `dragCard` (card ID, origin client/world position, original **Group** ID, moved flag, active preview session)
  - `dragGroup` (group ID, origin client/world position, original parent **Group** ID, moved flag, active preview session)
  - `resizeCard` (card ID, origin client position, original width/image height, moved flag, active preview session)
  - `resizeGroupWrapWidth` (group ID, origin client X, original world width, moved flag, active preview session)
  - `committing` (an in-flight async **Vault** save is awaiting resolution)
- Transitions into any active pointer gesture are accepted only when the current state is `idle`, preventing overlapping gestures and blocking concurrent `PreviewSession` races while `committing`.
- Pan entry triggers:
  - Left-click drag on empty **Canvas** surface (also clears selection and inline editors).
  - Holding `Space` (tracked via `keydown`/`keyup` while ignoring editable targets) + left-click drag anywhere on the **Canvas** surface (including over **Cards** and **Groups**), exposing a reactive `spacePanActive` flag for grab/grabbing cursor styling.
  - Middle-mouse button drag (`button === 1`) anywhere on the **Canvas** surface.
  - Two-finger trackpad scroll (`wheel` without `ctrlKey`/`metaKey`) updates pan immediately and schedules a debounced camera snapshot save.
- Zoom entry triggers:
  - Trackpad pinch (`wheel` with `ctrlKey`) and macOS `Cmd`+scroll (`wheel` with `metaKey`) zoom anchored at the cursor position and schedule a debounced camera snapshot save.
  - Toolbar Zoom In, Zoom Out, and Fit All update zoom/pan and persist immediately.
- Interruption and cancellation:
  - Pressing `Escape` while in an active gesture cancels the gesture, calls `preview.cancel()` (restoring pre-gesture state), clears drop highlights, and returns to `idle`. When `idle`, `Escape` dismisses overlays in priority order: lightbox, then delete-**Card** confirmation, then schedule popover, then inline **Card**/**Group** editor.
  - `pointercancel`, window `blur`, **Trip** change, and controller `dispose()` cancel any active gesture, restore any active preview, clear drop highlights, and reset `spacePanActive`.
  - If a **Trip** switches or the controller disposes while in `committing`, stale completion is ignored cleanly and the machine resets to `idle`.
- Commit and rollback:
  - On `pointerup`, if the gesture moved past the threshold, transition to `committing` and await `preview.commit(...)`. On success, return to `idle`. On error, `PreviewSession` restores the pre-gesture baseline, the controller reports the error via `vault.reportError`, and the machine returns to `idle`.
  - For a `dragGroup` released on a rejected self/descendant target, report the cycle error, call `preview.cancel()`, and return to `idle`.

### Snapshot-Safe Camera Lifecycle & Async Auto-Fit

- Debounced camera saves store an immutable snapshot `{ tripId, cameraX, cameraY, cameraZoom }` alongside the timer handle. When the timer fires or when flushed early, that exact snapshot is sent to `vault.updateTripCamera` rather than reading live mutable `panX`/`panY`/`zoom`.
- Switching `activeTripId` or calling `dispose()` on unmount flushes any pending camera snapshot immediately and clears the timer so no stale timer can fire after unmount or overwrite another **Trip**.
- Initial camera synchronization for a newly selected **Trip** runs once `vault.loadedTripId === activeTrip.id` (after the **Trip** snapshot's **Cards** and **Groups** have arrived):
  - If `cameraInitialized` is true, restore saved `cameraX`, `cameraY`, and `cameraZoom`.
  - If `cameraInitialized` is false and the **Trip** has root **Cards** or root **Groups**, run Fit All without persisting (matching existing non-dirty auto-fit semantics); otherwise reset to `(0, 0, 1)`.
- Failed camera persistence reports the error via `vault.reportError` without snapping live `panX`/`panY`/`zoom` back during active scrolling.

### Injected DOM Geometry Adapter & Pure Group Helpers

- Define a small **Canvas** geometry/hit-test interface injected into the **Canvas** controller:
  - `measureSurface()` returning the surface bounding rect (falling back to default `900 × 600` when zero-sized/unmeasured).
  - `measureGroupWidth(groupId)` returning the **Group** element's rendered screen width (or null if unavailable).
  - `findDropTargetGroup(clientX, clientY, excludeGroupId?)` returning the deepest containing **Group** ID.
  - `computeDropTargetIndex(groupId, clientX, clientY, draggedItemId)` returning the insertion index among direct children.
- Move the browser DOM implementation of these four queries into a dedicated thin DOM geometry adapter wired by the **Canvas** view component, leaving the **Group** helpers module 100% pure (colors and descendant checks only) and deleting the unused legacy child-ordering helper.
- When starting a `resizeGroupWrapWidth` gesture on an auto-width **Group** (`wrapWidth === null`), compute its starting world width as `measuredScreenWidth / zoom` (falling back to default if unmeasured) clamped to the shared **Group** wrap-width bounds, fixing the zoom-scaling jump bug.

### Single Cross-Language Source of Truth for Canvas Bounds

- Store canonical **Canvas** bounds in one shared JSON configuration file at the repository root:
  - `zoom`: `0.2` to `3.0`
  - `cardWidth`: `180` to `640`
  - `cardImageHeight`: `100` to `600`
  - `groupWrapWidth`: `280` to `1400`
- Frontend: expose typed constants and clamp helpers from one shared **Canvas** bounds module importing the JSON directly, consumed by the **Canvas** controller, `VaultState` (`PreviewSession` clamping), and **Group** container styling (driving top-level auto-width minimum width from `groupWrapWidth.min`).
- Rust **Vault** backend: embed the exact same JSON file at compile time (`include_str!` parsed via `serde_json` into a cached static) and enforce it consistently:
  - **Card** size updates clamp `width` to `cardWidth` and `image_height` to `cardImageHeight`.
  - **Group** creation and wrap-width updates reject `wrap_width` outside `groupWrapWidth` (`280..1400`) or non-finite with a validation error.
  - **Trip** camera updates continue rejecting non-finite or `<= 0` zoom with a validation error, and clamp positive finite zoom to `zoom` (`0.2..3.0`).

### Declarative Canvas View & Presentational Sub-Components

- Shrink the **Canvas** view component to a thin declarative surface (~200–250 lines) that instantiates the **Canvas** controller with `VaultState` and the DOM geometry adapter, binds window/surface/drop listeners and lifecycle cleanup (`dispose()`), provides **Canvas** context, and renders root **Groups** and **Cards**.
- Extract the **Canvas** Toolbar and **Canvas** modal dialogs (Image Lightbox and Delete Scheduled **Card** confirmation) into small focused presentational sub-components consuming the **Canvas** controller/context.
- Remove duplicated logic in the **Canvas** view by delegating directly to `VaultState`: use `vault.rootCards`, `vault.rootGroups`, `vault.cardScheduleMap.has(...)`, and `vault.importImageFiles(...)` instead of maintaining parallel copies and duplicated extension sets.

## Testing Decisions

### What Makes a Good Test

- Good tests assert observable behavior through high-level public seams—resulting camera coordinates, persisted **Vault** calls, rolled-back **Card**/**Group** state, error messages, overlay/selection state, and backend validation outcomes—rather than asserting private fields or internal helper call counts.
- Tests remain stable across internal refactors and fail only when a user-visible camera, gesture, rollback, or bounds invariant breaks.

### Modules & Seams Tested

- **Primary Frontend Seam (`CanvasController` with `VaultState` + `createWorkflowScenario` + fake geometry adapter)**:
  - Mirrors the existing headless `VaultState` unit test seam without mounting the full app or stubbing jsdom DOM layout.
  - Covers:
    - Camera coordinate conversion, center placement, two-finger scroll pan, cursor-anchored pinch (`ctrlKey`) and `Cmd`+scroll (`metaKey`) zoom, toolbar Zoom In/Out and Fit All.
    - Snapshot-safe debounced camera flush on **Trip** switch and `dispose()`, async uninitialized-**Trip** auto-Fit-All once `loadedTripId` resolves, and non-snapping error reporting when `updateTripCamera` fails.
    - Mutually exclusive gesture transitions (`idle`, `pan` via background / `Space`+drag / middle-mouse, `dragCard`, `dragGroup` with cycle rejection, `resizeCard`, `resizeGroupWrapWidth` with zoom-scaled world-width calculation, and `committing` ignoring overlapping pointer starts).
    - `Space`-pan suppression inside editable targets, post-drag image click suppression, `Escape` gesture cancellation and idle overlay dismissal priority, and clean cancellation/rollback on `pointercancel`, window `blur`, **Trip** switch, and `dispose()`.
    - Rollback to pre-gesture baseline and error reporting when a drag, reparent, **Card** resize, or **Group** wrap-width commit rejects in the **Vault**.
    - Shared bounds clamping driven from the shared bounds configuration.
  - Pure helper modules (bounds, pure **Group** helpers, DOM geometry adapter) are exercised through the controller and existing UI tests rather than adding separate low-level seams.
- **Backend Bounds Seam (existing `VaultService` tests against temporary SQLite Vaults)**:
  - Verifies that Rust enforces the exact same shared bounds file: **Card** size clamping (`180..640`, `100..600`), **Group** `wrap_width` validation (`280..1400`, rejecting values below min and above max), and **Trip** camera zoom clamping (`0.2..3.0`, continuing to reject `<= 0` and non-finite values).
- **Upper Regression Seam (existing, unchanged)**:
  - Existing **Canvas**, **Group**, App workflow, and `VaultState` test suites, `svelte-check`, production Vite build, and full Rust `cargo test` run untouched to verify DOM wiring, extracted presentational sub-components, and end-to-end user workflows.

### Prior Art

- Existing headless `VaultState` tests establish the `createWorkflowScenario` + stub-service controller testing pattern without mounting Svelte components.
- Existing **Canvas** and **Group** component tests verify end-to-end DOM interactions through `data-testid="canvas-surface"` and `data-testid="canvas-world"`.
- Existing Rust **Vault** unit tests verify `update_card_size`, `update_group_wrap_width`, and `update_trip_camera` validation and persistence against temporary SQLite **Vaults**.

## Out of Scope

- Unifying cross-pane **Card**-to-**Schedule** drag hit-testing or refactoring **Itinerary** export orchestration and print temp-file cleanup (covered separately by architecture review point 5).
- Adding multi-select, marquee rubber-band selection, undo/redo history stacks, or new keyboard shortcuts beyond `Space`-pan and `Escape` dismissal.
- Changing the SQLite schema, adding new migrations, or modifying the 37 **Vault** Tauri command signatures or serialized wire shapes.
- Replacing the custom Svelte DOM **Canvas** architecture (ADR-0002 remains in full effect).

## Further Notes

- **ADR Alignment**: Directly restores ADR-0002's stated ~300–400 line **Canvas** interaction engine footprint while preserving CSS `translate3d`/`scale` transforms, native DOM auto-layout **Groups**, and SQLite-backed Svelte state. No new ADR is needed because this fulfills ADR-0002 rather than making a new hard-to-reverse architectural trade-off.
- **Domain Glossary**: Strictly adheres to the root glossary (**Vault**, **Trip**, **Canvas**, **Group**, **Card**, **Schedule**, **Section**, **Schedule Entry**, **Itinerary**), eliminating legacy "viewport" handler naming without polluting the glossary with internal implementation terms.
