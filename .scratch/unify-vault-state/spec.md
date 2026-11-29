# Unify Active Trip State Behind Context Seams

Status: ready-for-agent

## Problem Statement

While planning a **Trip**, a traveler expects their **Canvas** and **Schedule** to behave as two synchronized views of the same **Trip**. Today, state for the active **Trip** is split across multiple frontend modules: the App shell owns the **Trip** list and **Schedule**, while the **Canvas** independently loads and mutates **Cards** and **Groups** and drills dozens of properties and callbacks recursively through nested **Groups** down to every **Card**.

This split causes visible defects and fragility for travelers:

- Pasting an image or URL from the clipboard onto a selected **Card** that is already linked in the **Schedule** updates the **Card** on the **Canvas** but leaves its linked **Schedule Entries** displaying stale details because cross-pane synchronization depends on every caller remembering to trigger a manual refresh.
- Dragging or resizing a **Card** or **Group** updates coordinates live on screen, but if saving to the **Vault** fails, the item stays stranded at the unsaved position or size instead of rolling back to its persisted state.
- Editing a **Card** or **Group** or opening the "Add to **Schedule**" popover hoists transient form drafts into the **Canvas** root and threads change callbacks through every nested **Group**, while each **Card** repeatedly scans every day, **Section**, and **Schedule Entry** on render to compute its day badge.
- Rapidly switching between **Trips** risks out-of-order responses or orphaned state between **Canvas** and **Schedule** because both load independently.

## Solution

Introduce a single deep frontend state module—**VaultState**—that owns the **Vault**'s **Trip** list alongside the active **Trip**'s **Cards**, **Groups**, **Schedule**, derived lookups, **Schedule** panel chrome, and cross-pane drag state, exposed to the UI tree through a root Svelte context seam. Pair it with a **Canvas**-scoped interaction context (**CanvasInteraction**) that holds selection, the single-active inline editor/popover mutex, drop-target feedback, pointer-down hooks, and lightbox triggers, while keeping transient form drafts local inside each **Card** and **Group**.

For travelers, every **Card** mutation—including clipboard image and URL pasting—keeps linked **Schedule Entries** automatically in sync, failed drags or resizes roll back cleanly to saved **Vault** geometry, destructive **Trip** trims and scheduled **Card** deletions are structurally guarded against accidental bypass, and **Trip** switching loads **Canvas** and **Schedule** coherently as one unit. For maintainers, all persistence calls funnel through one deep module, the App shell sheds its ten **Schedule** relay handlers, and recursive **Group** and **Card** prop drilling collapses to one or two props.

## User Stories

### Vault & Trip Lifecycle

1. As a traveler, I want the app to load my **Vault** path, **Trip** list, and initial active **Trip**'s **Canvas** and **Schedule** together on startup, so that both panes appear coherent without staggered or mismatched state.
2. As a traveler, I want to create a new **Trip** and immediately have it become active with its empty **Canvas** and default **Schedule** ready, so that I can start planning without extra clicks.
3. As a traveler, I want to switch between **Trips** in the sidebar and immediately see the newly selected **Trip**'s **Canvas** and **Schedule** without stale **Cards**, **Groups**, or **Schedule** days from the previous **Trip** flashing or overwriting the current one if an older load finishes late, so that rapid switching always lands on the exact **Trip** I picked.
4. As a traveler, I want shortening a **Trip**'s duration when trimmed days contain **Schedule Entries** to always trigger a confirmation prompt reporting how many days and **Schedule Entries** are affected before any data changes, so that I can never lose scheduled plans by accident.
5. As a traveler, I want confirming a **Trip** trim (either moving affected **Schedule Entries** to the last day's All-Day **Section** or deleting them) to update both the **Trip** metadata and the **Schedule** atomically in view, so that my **Schedule** and **Card** day badges reflect the choice immediately.
6. As a traveler, I want editing a **Trip**'s title, start date, or non-destructive duration to update the header, sidebar, **Schedule** day labels, and **Card** badges immediately, so that date changes stay synchronized across the app.
7. As a traveler, I want deleting the active **Trip** to switch cleanly to the next remaining **Trip** (or to the empty **Vault** welcome state when no **Trips** remain) and clear any lingering **Schedule** highlights or drag state, so that deleted **Trip** data never leaks into another **Trip**.
8. As a traveler, I want saving a **Trip**'s **Canvas** camera position and zoom—including flushing a pending camera save for the outgoing **Trip** when switching **Trips**—to update the stored **Trip** metadata cleanly, so that returning to a **Trip** always restores my exact view.

### Automatic Card-to-Schedule Synchronization

9. As a traveler, I want editing a scheduled **Card**'s title, notes, or source URL to automatically refresh its linked **Schedule Entries** in the **Schedule**, so that changes on the **Canvas** appear immediately in my daily plan.
10. As a traveler, I want pasting an image from my clipboard onto a selected scheduled **Card** to automatically refresh its linked **Schedule Entries**, so that newly attached photos appear in the **Schedule** right away instead of staying stale.
11. As a traveler, I want pasting a URL from my clipboard onto a selected scheduled **Card** to automatically refresh its linked **Schedule Entries**, so that updated titles and source links stay accurate in the **Schedule**.
12. As a traveler, I want attaching or replacing an image on a scheduled **Card** via the file picker to automatically refresh its linked **Schedule Entries**, so that the **Schedule** reflects the new image immediately.
13. As a traveler, I want toggling a scheduled **Card**'s image fit mode (Fill vs. Fit) to automatically keep linked **Schedule Entries** in sync, so that visual preferences never diverge.
14. As a traveler, I want editing or pasting onto an unscheduled **Card** not to perform unnecessary **Schedule** reloads, so that routine **Canvas** brainstorming stays fast.
15. As a traveler, I want deleting a **Card** that has linked **Schedule Entries** to require an explicit deletion mode (detach entries as standalone or remove linked entries) before removing the **Card**, so that I cannot silently orphan or destroy planned **Schedule Entries**.
16. As a traveler, I want confirming deletion of a scheduled **Card** to remove the **Card** from the **Canvas** and automatically refresh the **Schedule** according to the chosen mode, so that both panes agree immediately.

### Canvas Cards, Groups, and Media Ingestion

17. As a traveler, I want to add a blank **Card** or a new **Group** to the active **Trip**'s **Canvas** and see it appear immediately at the requested coordinates, so that capturing new ideas feels instantaneous.
18. As a traveler, I want pressing `Cmd+V` on the **Canvas** to inspect clipboard images first, then URLs, then plain text—attaching to the selected **Card** when applicable or creating a new **Card** at the **Canvas** center otherwise—so that inspiration capture works consistently through one unified workflow.
19. As a traveler, I want importing image files via the toolbar picker, native drag-and-drop, or browser drop to filter for supported image extensions and stagger multiple newly created **Cards** neatly, so that batch imports remain readable on the **Canvas**.
20. As a traveler, I want editing a **Group**'s title or color to update the **Group** in place without disturbing its child **Cards** or nested **Groups**, so that organizing categories stays fluid.
21. As a traveler, I want deleting a **Group** to refresh both **Cards** and **Groups** together from the **Vault**, so that promoted child **Cards** and sub-**Groups** appear at their updated root positions immediately.
22. As a traveler, I want moving a **Card** or **Group** into another **Group**, reordering within a **Group**, or extracting back to the root **Canvas** to refresh **Cards** and **Groups** coherently, so that sibling ordering and nesting always match the **Vault**.
23. As a traveler, I want every **Card** to display its day badge and every **Group** to render its ordered children from precomputed O(1) lookups rather than rescanning the full **Trip** on every render, so that large **Trips** remain responsive.

### Live 60fps Drag/Resize Previews & Rollback

24. As a traveler, I want dragging a root **Card**, dragging a root **Group**, resizing a **Card**, or adjusting a **Group**'s wrap width to animate smoothly at 60fps directly from the single reactive **Canvas** state, so that visual manipulation feels responsive with no lag or flicker.
25. As a traveler, I want live preview coordinates and dimensions to stay within valid bounds (Card width, Card image height, Group wrap width) during interaction, so that items never collapse or expand to invalid sizes.
26. As a traveler, I want releasing a drag or resize to persist the updated geometry or **Group** reparenting to the **Vault**, so that my layout survives restarts.
27. As a traveler, I want a failed save during a drag, resize, wrap-width adjustment, or **Group** reparenting to automatically roll the item back to its exact pre-drag position or dimensions and report the error in the banner, so that my **Canvas** never silently drifts out of sync with my **Vault**.
28. As a traveler, I want dropping a **Group** onto itself or one of its descendants to cancel the preview, snap the **Group** back to its original position, and display a clear error message, so that circular nesting is prevented cleanly.
29. As a traveler, I want switching **Trips** while a drag or resize preview is active to cancel and discard the preview cleanly, so that half-finished gestures never leak into another **Trip**.

### Schedule Panel, Navigation, Cross-Pane Drag, and Itinerary

30. As a traveler, I want to open, close, and toggle the **Schedule** panel and switch between days seamlessly, so that I can compare my **Canvas** and daily plan side by side.
31. As a traveler, I want clicking a **Card**'s day badge on the **Canvas** to open the **Schedule** panel, switch to that day, and temporarily highlight the linked **Schedule Entry** for two seconds (resetting the timer cleanly if I click another badge), so that I can jump straight to where a **Card** is planned.
32. As a traveler, I want to create, rename, reorder, and delete custom **Sections**, reorder whole days, and create, edit, move, and delete standalone or linked **Schedule Entries** with immediate **Schedule** and **Card**-badge updates, so that day-by-day planning stays accurate.
33. As a traveler, I want to drag a **Card**'s schedule grip onto a **Schedule** **Section** (hovering over day tabs to switch days along the way) and drop it to create exactly one linked **Schedule Entry** without risking duplicate entries from overlapping pointer listeners, so that scheduling feels reliable.
34. As a traveler, I want to generate an offline HTML **Itinerary** (with a clean slugged default filename derived from the active **Trip** title) or a print-ready PDF **Itinerary** with optional unscheduled **Cards**, so that I can share or take my plan offline.

### Inline Editing, Local Drafts, and Canvas Interaction Mutex

35. As a traveler, I want double-clicking or clicking Edit on a **Card** or **Group** to open its inline edit form pre-filled with its current values while automatically closing any other open editor or "Add to **Schedule**" popover, so that only one inline editing surface is active on the **Canvas** at a time.
36. As a traveler, I want clicking inside an open **Card** or **Group** edit form never to accidentally dismiss edit mode or trigger a drag, so that typing notes and pasting links inside an inline form works reliably.
37. As a traveler, I want canceling an inline edit or "Add to **Schedule**" popover to discard my unsaved draft without affecting the saved **Card** or **Group**, so that accidental edits are easy to abandon.
38. As a traveler, I want clicking a **Card**'s image to open the lightbox while suppressing any accidental trailing click immediately after dragging that **Card**, so that moving an image **Card** does not unexpectedly open the lightbox.

### Error Handling & Developer Testability

39. As a traveler, I want validation or persistence errors inside a modal or inline form (such as creating/editing a **Trip**, adding a **Section**, or generating an **Itinerary**) to appear inside that form without also duplicating into the global top banner, so that error feedback stays focused where I am looking.
40. As a traveler, I want errors from direct non-form actions (such as clipboard paste, file import, drag/resize save failure, or deleting an item) to appear in the global error banner and be clearable, so that failures never happen silently.
41. As a maintainer, I want **VaultState** to run purely in-process with Svelte 5 reactive state and derived fields (no DOM globals and no reactive effects inside the state module), so that I can test cross-pane sync, preview rollback, safety gates, and **Trip**-switch races directly in Vitest without mounting the UI.
42. As a maintainer, I want recursive **Group** containers to accept only their **Group**, **Card** views to accept only their **Card** and nesting flag, and the **Schedule** panel and **Canvas** to accept zero domain props, so that future UI changes no longer require threading props across four files.

## Implementation Decisions

### Root State Module: VaultState

- Build a single deep reactive state module (**VaultState**) implemented with Svelte 5 state and derived runes as a class accepting the existing **PlatformAdapter** through its constructor, with no reactive side effects and no DOM references inside the module.
- Provide **VaultState** at the root App shell via a Symbol-keyed Svelte context seam (`setVaultContext` / `useVault`) so the App shell, **Canvas**, **Group** container, **Card**, and **Schedule** panel read reactive state and invoke mutations directly. Calling `useVault` outside the root provider throws an explicit error.
- **VaultState** owns both **Vault**-level state (vault path, **Trip** list, active **Trip** identifier, derived active **Trip**, initial loading flag, loaded **Trip** identifier, global error banner message) and active-**Trip** state (**Cards**, **Groups**, derived root **Cards** and root **Groups**, derived O(1) parent-to-sorted-children **Group** lookup, **Schedule** days, derived active day and default first **Section** identifier, derived O(1) **Card**-to-**Schedule** summary map, **Schedule** open state, active day identifier, highlighted **Schedule Entry** identifier with its two-second timeout, and cross-pane **Schedule** drag state).
- Expose OS and **Itinerary** conveniences through **VaultState** (`resolveImageSrc`, `openExternalUrl`, `onNativeFileDrop` always returning a safe unsubscribe function, `saveItineraryHtml` deriving the default slugged filename from the active **Trip** title, and `printItineraryPdf`) so **Canvas**, **Group**, **Card**, and **Schedule** modules never import **PlatformAdapter** directly.
- Expose a lifecycle pair: an explicit async `load` called on App shell mount (fetching vault path, **Trips**, and the first **Trip**'s **Cards**, **Groups**, and **Schedule** in parallel) and a synchronous `dispose` called on teardown to cancel the highlight timer, discard active previews, and invalidate in-flight requests.

### Trip Switching, Race Protection, and Automatic Cross-Pane Sync

- Selecting a **Trip** updates the active **Trip** identifier synchronously, clears stale **Cards**, **Groups**, **Schedule** days, active preview sessions, cross-pane drag state, and highlight timers, increments a monotonic request sequence counter, and loads **Cards**, **Groups**, and **Schedule** days in parallel. Any response from a superseded sequence counter is discarded.
- **VaultState** derives an O(1) `cardScheduleMap` from `scheduleDays` (mapping each linked **Card** identifier to its formatted day badge, day indices, entry count, first day identifier, and first **Schedule Entry** identifier) and an O(1) ordered **Group** children index from `cards` and `groups` (replacing per-**Card** full-**Schedule** scans and per-**Group** filtering/sorting).
- Every **Card** content, image, clipboard-paste (when updating a selected **Card**), fit-toggle, or deletion mutation checks `cardScheduleMap` internally (captured before deletion when deleting) and awaits a **Schedule** reload whenever the affected **Card** has at least one linked **Schedule Entry**. Unscheduled **Card** mutations skip the **Schedule** reload. This fixes the clipboard-paste staleness bug structurally across all callers.
- Compound **Canvas** workflows move into **VaultState**: clipboard paste routing (image bytes before parsed URL before plain text; attach/update selected **Card** vs. create new **Card**), image file/blob batch import (supported extension filtering and staggered offsets), image picker attachment for a **Card**, and image-fit toggling.

### Scoped Preview Sessions for 60fps Drag and Resize

- Replace ad-hoc in-place array mutations during drag/resize with a scoped **PreviewSession** handle created by `beginCardPreview(cardId)` or `beginGroupPreview(groupId)` on **VaultState**.
- A **PreviewSession** captures the entity's pre-gesture baseline snapshot once, applies synchronous 60fps `preview(patch)` mutations directly into reactive `cards` or `groups` (clamping **Card** width to 180–640, **Card** image height to 100–600, **Group** wrap width to 280–1400, and rounding coordinates to two decimal places), and supports `cancel()` or `commit(target)` covering position updates, **Card** resize, **Group** wrap-width resize, and **Group** reparenting moves.
- On `cancel()`, on any persistence rejection during `commit(...)`, on **Trip** switch, or on `dispose()`, the **PreviewSession** restores the baseline snapshot into `cards`/`groups` before marking itself inactive (and re-throwing on commit failure). Calling methods on an already-settled session is a safe no-op.
- Structural **Canvas** mutations (`moveCard`, `moveGroup`, `deleteGroup`) reload both `cards` and `groups` together on success so server-reindexed sort orders and promoted children stay consistent.

### Structural Safety Gates

- Updating a **Trip** validates non-empty title and day count >= 1, and when shortening removes days containing **Schedule Entries** without an explicit trim mode, does not invoke persistence and instead returns a typed confirmation-required result carrying the trimmed day count and affected **Schedule Entry** count. Passing an explicit trim mode performs the update and reloads **Schedule**.
- Deleting a **Card** checks `cardScheduleMap` internally; if the **Card** has linked **Schedule Entries** and no deletion mode was provided, it does not invoke persistence and returns a typed confirmation-required result carrying the linked entry count. Passing an explicit deletion mode deletes the **Card** and refreshes **Schedule**.
- These typed results remove manual trim-entry counting from the App shell and manual linked-entry scanning from the **Canvas**, making unguarded destructive calls structurally impossible.

### Error Handling Contract and Cross-Pane Drag Idempotency

- Every async mutation and load method on **VaultState** strictly rejects on failure and never auto-writes to the global `errorMessage`. Inline forms and modals (Trip create/edit, Section creation, Itinerary generation) catch errors locally and display them inline using a shared error formatter helper.
- Non-form actions (initial load, drag/resize commit, clipboard paste, file drop, quick moves, deletes) route rejections explicitly to a bound `vault.reportError` method that updates `errorMessage`, paired with `clearError()`.
- Committing a cross-pane **Card**-to-**Schedule** drag clears `scheduleDrag` synchronously before awaiting linked **Schedule Entry** creation, ensuring idempotency if both a **Section** pointer-up handler and the window pointer-up handler fire for the same drop.
- Global window pointer listeners for cross-pane **Card**-to-**Schedule** drag remain in the App shell view (keeping DOM `elementsFromPoint` queries out of **VaultState**) and delegate all state transitions to **VaultState**.

### Canvas-Scoped Interaction Seam and Local Drafts

- Introduce a second Symbol-keyed Svelte context seam (**CanvasInteraction**, via `setCanvasContext` / `useCanvas`) provided by the **Canvas** module and consumed by **Group** container and **Card** modules.
- **CanvasInteraction** exposes reactive queries (`isCardSelected`, `isGroupSelected`, `isEditingCard`, `isEditingGroup`, `isSchedulePopoverOpen`, `getGroupDropHighlight` returning target/rejected/null mutually exclusively), single-active-overlay mutex commands (`editCard`, `editGroup`, `openSchedulePopover`, `closeOverlay`), lightbox controls (`openLightbox` with internal post-drag click suppression, `closeLightbox`), and the four pointer-down hooks (Card drag, Card resize, Group drag, Group wrap-width).
- Opening a **Card** or **Group** inline editor also selects that item and closes any other open editor or popover. Pointer-down hooks stop event propagation for primary-button clicks before checking active edit mode or interactive child elements so clicking inside an inline form never dismisses it. Switching **Trips** clears selection, active overlay, drop feedback, and lightbox state.
- Transient input drafts (Card title, notes, source URL; Group title, color; Schedule popover Section ID and note) live as local state inside the **Card** and **Group** modules, initialized when opening the editor or popover and submitted directly to **VaultState** on save.
- Resulting module prop surfaces: **Canvas** takes zero props, **Schedule** panel takes zero props, **Group** container takes one prop (`group`), and **Card** takes two props (`card`, optional `nested`). The App shell removes its ten **Schedule** relay handlers.

## Testing Decisions

### What Makes a Good Test

- Tests assert only on observable behavior through public seams and interfaces—never on private internal state, internal helper calls, or Svelte context implementation details.
- Tests survive internal refactors inside **VaultState** or view modules because they verify user-visible outcomes (rendered UI state, persisted **Vault** state, returned results, rejections, and reactive state transitions).

### Modules Tested and Seams Used

- **Single dependency seam**: All frontend tests continue crossing only the existing **PlatformAdapter** seam using `InMemoryPlatformAdapter`. Zero new mock ports, custom scheduler adapters, or mock context providers are introduced.
- **Root UI integration tests (highest seam)**: All existing UI integration tests mounting the root App shell against `InMemoryPlatformAdapter` remain green without modifying test assertions, verifying end-to-end Svelte context wiring across App shell, **Canvas**, **Group** containers, **Card** views, and **Schedule** panel, local form drafts, confirmation modals, and cross-pane interactions.
- **Direct headless `VaultState` tests**: Add focused Vitest behavioral tests constructing `VaultState` directly with `InMemoryPlatformAdapter` (no DOM mount, using Vitest fake timers for the two-second highlight expiry) covering:
  - Automatic **Card**-to-**Schedule** synchronization on **Card** edit, clipboard image paste onto a selected linked **Card**, clipboard URL paste onto a selected linked **Card**, file-picker image attach, image-fit toggle, and **Card** delete (plus confirming no wasted reload on unscheduled **Cards**).
  - `PreviewSession` 60fps geometry updates, clamping, cancellation, and automatic rollback to baseline values when persistence rejects (for position, resize, wrap-width, and reparenting moves).
  - Typed safety-gate results for shortening a **Trip** with scheduled days (`needs_trim_confirmation`) and deleting a linked **Card** without a mode (`needs_delete_mode`), plus successful follow-through when a mode is supplied.
  - Out-of-order **Trip** switching race cancellation so slower earlier loads never overwrite the active **Trip**'s **Canvas** or **Schedule**.
  - Derived O(1) `cardScheduleMap` badge/placement summaries and `childrenOfGroup` ordering.
  - Strict reject-without-banner error contract (failed mutations reject while leaving `errorMessage` null until `reportError` is explicitly invoked).
  - Idempotent cross-pane **Schedule** drag drop and two-second highlight timer reset/disposal.
- **No isolated tests on `CanvasInteraction`, **Card**, or **Group** modules**: Their behavior is covered through the root App shell integration tests so tests never fabricate fake Svelte contexts.

### Prior Art

- Existing Vitest + `@testing-library/svelte` integration tests for the App shell, **Canvas** & **Cards**, and nested **Groups** using `InMemoryPlatformAdapter` establish the fixture builders (`makeTrip`, `makeCard`) and end-to-end testing style.
- Existing pure Vitest tests for **Schedule** formatting establish the direct non-DOM test pattern.

## Out of Scope

- Changing, splitting, or narrowing the 44-method **PlatformAdapter** interface or modifying `TauriPlatformAdapter` or `InMemoryPlatformAdapter` (deferred to the follow-up **Vault** persistence seam & fake retirement effort).
- Any Rust backend, Tauri command, **Itinerary** renderer, or SQLite schema/migration changes.
- Extracting the **Canvas** pan/zoom camera engine and full pointer gesture state machine out of the **Canvas** view into a standalone `CanvasController` (this spec establishes the `CanvasInteraction` seam that controller will later plug behind).
- Replacing the dual-path cross-pane **Card**-to-**Schedule** DOM hit-testing or fixing the sticky-hover `elementsFromPoint` behavior in the App shell listener (deferred to the cross-pane drag & **Itinerary** cleanup effort).
- Extracting the **Itinerary** dialog out of the **Schedule** panel or cleaning up temporary print HTML files in Rust.
- Multi-select on the **Canvas**, undo/redo history or middleware hooks, and custom rollback policies.

## Further Notes

- **ADR Alignment**: Directly fulfills **ADR-0002**'s stated consequence of maintaining a single Svelte state source of truth backed by SQLite, while staying 100% compatible with **ADR-0001**'s single-**Vault** SQLite architecture.
- **Sequencing Leverage**: Consolidating every frontend persistence call inside **VaultState** creates a single frontend caller ahead of narrowing the **PlatformAdapter** seam and refactoring Rust **Vault** internals, dramatically reducing the blast radius of those next efforts.
- **Domain Glossary**: All concepts map cleanly to existing terms in `GLOSSARY.md` (**Vault**, **Trip**, **Canvas**, **Group**, **Card**, **Schedule**, **Section**, **Schedule Entry**, **Itinerary**); no glossary additions or edits are required.
