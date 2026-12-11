<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { CANVAS_BOUNDS } from "../canvas/bounds";
  import { CanvasController } from "../canvas/CanvasController.svelte";
  import { setCanvasContext } from "../canvas/canvasContext";
  import { createDomCanvasGeometry } from "../canvas/geometry";
  import type { Card, Group, RoutePairQuery } from "../domain/types";
  import { useVault } from "../state/vaultContext";
  import CanvasLightbox from "./CanvasLightbox.svelte";
  import CanvasToolbar from "./CanvasToolbar.svelte";
  import CardItem from "./CardItem.svelte";
  import DeleteScheduledCardModal from "./DeleteScheduledCardModal.svelte";
  import GroupContainer from "./GroupContainer.svelte";

  const vault = useVault();
  let canvasSurfaceEl = $state<HTMLElement | null>(null);
  const geometry = createDomCanvasGeometry(() => canvasSurfaceEl);
  const controller = new CanvasController(vault, geometry);

  setCanvasContext(controller);

  let fileDragDepth = $state(0);

  let isEmptyCanvas = $derived(
    vault.rootCards.length === 0 && vault.rootGroups.length === 0,
  );

  let dotStep = $derived(
    controller.zoom < 0.45 ? 40 * controller.zoom : 20 * controller.zoom,
  );

  let dotRadius = $derived(controller.zoom >= 1.5 ? 1.25 : 1);

  let isMac = $derived(
    typeof navigator !== "undefined" &&
      /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent),
  );

  let pasteShortcut = $derived(isMac ? "⌘V" : "Ctrl+V");
  let zoomInShortcut = $derived(isMac ? "⌘+" : "Ctrl+");
  let zoomOutShortcut = $derived(isMac ? "⌘−" : "Ctrl−");

  function hasDraggedFiles(event: DragEvent): boolean {
    return Array.from(event.dataTransfer?.types ?? []).includes("Files");
  }

  function resolveCardWorldRect(
    card: Card,
    groupMap: ReadonlyMap<string, Group>,
  ): { minX: number; minY: number; maxX: number; maxY: number } {
    const approxHeight = card.imagePath ? card.imageHeight + 120 : 140;
    if (!card.groupId) {
      return {
        minX: card.posX,
        minY: card.posY,
        maxX: card.posX + card.width,
        maxY: card.posY + approxHeight,
      };
    }
    let current = groupMap.get(card.groupId) ?? null;
    const visited = new Set<string>();
    while (current?.parentGroupId && !visited.has(current.id)) {
      visited.add(current.id);
      const parent = groupMap.get(current.parentGroupId) ?? null;
      if (!parent) break;
      current = parent;
    }
    const baseX = current?.posX ?? card.posX;
    const baseY = current?.posY ?? card.posY;
    const baseWidth = current?.wrapWidth ?? Math.max(card.width, 320);
    return {
      minX: baseX,
      minY: baseY,
      maxX: baseX + baseWidth,
      maxY: baseY + approxHeight + 80,
    };
  }

  $effect(() => {
    const selectedCardId = controller.selectedCardId;
    const gestureKind = controller.gestureKind;
    const travelMode = vault.defaultTravelMode;
    const cards = vault.cards;
    const groups = vault.groups;
    const panX = controller.panX;
    const panY = controller.panY;
    const zoom = controller.zoom;

    if (!selectedCardId || gestureKind !== "idle") {
      untrack(() => vault.clearCanvasRouteQueue());
      return;
    }
    const anchor = cards.find((candidate) => candidate.id === selectedCardId);
    if (!anchor?.location) {
      untrack(() => vault.clearCanvasRouteQueue());
      return;
    }

    const targets = cards.filter(
      (candidate) => candidate.id !== anchor.id && Boolean(candidate.location),
    );
    if (targets.length === 0) {
      untrack(() => vault.clearCanvasRouteQueue());
      return;
    }

    const surfaceRect = canvasSurfaceEl?.getBoundingClientRect();
    const hasViewportRect =
      surfaceRect !== undefined &&
      surfaceRect.width > 0 &&
      surfaceRect.height > 0;

    const visibleQueries: RoutePairQuery[] = [];
    const offscreenQueries: RoutePairQuery[] = [];

    if (hasViewportRect && zoom > 0) {
      const viewMinX = -panX / zoom;
      const viewMinY = -panY / zoom;
      const viewMaxX = (surfaceRect.width - panX) / zoom;
      const viewMaxY = (surfaceRect.height - panY) / zoom;
      const groupMap = new Map(groups.map((group) => [group.id, group]));

      for (const target of targets) {
        const rect = resolveCardWorldRect(target, groupMap);
        const isVisible =
          rect.maxX >= viewMinX &&
          rect.minX <= viewMaxX &&
          rect.maxY >= viewMinY &&
          rect.minY <= viewMaxY;
        const query: RoutePairQuery = {
          originLat: anchor.location.latitude,
          originLng: anchor.location.longitude,
          destLat: target.location!.latitude,
          destLng: target.location!.longitude,
          travelMode,
        };
        if (isVisible) {
          visibleQueries.push(query);
        } else {
          offscreenQueries.push(query);
        }
      }
    } else {
      for (const target of targets) {
        visibleQueries.push({
          originLat: anchor.location.latitude,
          originLng: anchor.location.longitude,
          destLat: target.location!.latitude,
          destLng: target.location!.longitude,
          travelMode,
        });
      }
    }

    const orderedQueries = [...visibleQueries, ...offscreenQueries];
    untrack(() => {
      void vault.hydrateCachedRoutes(orderedQueries);
      vault.replaceCanvasRouteQueue(orderedQueries, { debounceMs: 200 });
    });
  });

  $effect(() => {
    const focusCardId = vault.pendingCanvasFocusCardId;
    const loadedTripId = vault.loadedTripId;
    const activeTripId = vault.activeTripId;
    if (!focusCardId || !activeTripId || loadedTripId !== activeTripId) return;

    let cancelled = false;
    void tick().then(() => {
      if (cancelled) return;
      untrack(() => {
        if (vault.pendingCanvasFocusCardId !== focusCardId) return;
        controller.focusCard(focusCardId);
        vault.clearPendingCanvasFocusCard();
      });
    });

    return () => {
      cancelled = true;
    };
  });

  onMount(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      controller.handleKeyDown(event);
    };

    const handleKeyUp = (event: KeyboardEvent) => {
      controller.handleKeyUp(event);
    };

    const handlePointerMove = (event: PointerEvent) => {
      controller.handlePointerMove(event);
    };

    const handlePointerUp = (event: PointerEvent) => {
      void controller.handlePointerUp(event);
    };

    const handlePointerCancel = () => {
      controller.handlePointerCancel();
    };

    const handleWindowBlur = () => {
      fileDragDepth = 0;
      controller.handleWindowBlur();
    };

    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("keyup", handleKeyUp);
    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    window.addEventListener("pointercancel", handlePointerCancel);
    window.addEventListener("blur", handleWindowBlur);
    const unlistenDrop = vault.onNativeFileDrop((paths, position) => {
      fileDragDepth = 0;
      void controller.importNativeDroppedFiles(paths, position);
    });

    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("keyup", handleKeyUp);
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
      window.removeEventListener("pointercancel", handlePointerCancel);
      window.removeEventListener("blur", handleWindowBlur);
      unlistenDrop();
      vault.clearCanvasRouteQueue();
      controller.dispose();
    };
  });
</script>

<div class="flex-1 flex flex-col min-h-0 relative @container">
  <CanvasToolbar />

  <section
    bind:this={canvasSurfaceEl}
    data-testid="canvas-surface"
    aria-label="Canvas"
    onwheel={(e) => controller.handleCanvasWheel(e)}
    onpointerdown={(e) => controller.handleCanvasPointerDown(e)}
    ondragenter={(e) => {
      if (hasDraggedFiles(e)) {
        e.preventDefault();
        fileDragDepth += 1;
      }
    }}
    ondragleave={() => {
      if (fileDragDepth > 0) fileDragDepth -= 1;
    }}
    ondragover={(e) => {
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
    }}
    ondrop={(e) => {
      fileDragDepth = 0;
      void controller.handleCanvasDrop(e);
    }}
    class="flex-1 relative overflow-hidden touch-none bg-[var(--surface-canvas,#f4f2ec)] select-none {controller.isPanning
      ? 'cursor-grabbing **:cursor-grabbing!'
      : controller.spacePanActive
        ? 'cursor-grab **:cursor-grab!'
        : ''}"
    style="background-image: radial-gradient(var(--canvas-dot, #d4d0c8) {dotRadius}px, transparent {dotRadius}px); background-size: {dotStep}px {dotStep}px; background-position: {controller.panX}px {controller.panY}px;"
  >
    <div
      data-testid="canvas-world"
      class="absolute top-0 left-0 will-change-transform"
      style="transform: translate3d({controller.panX}px, {controller.panY}px, 0) scale({controller.zoom}); transform-origin: 0 0;"
    >
      {#each vault.rootGroups as group (group.id)}
        <GroupContainer {group} />
      {/each}

      {#each vault.rootCards as card (card.id)}
        <CardItem {card} nested={false} />
      {/each}
    </div>
  </section>

  {#if isEmptyCanvas}
    <div
      class="absolute inset-0 top-11 pointer-events-none flex items-center justify-center p-6 z-10"
    >
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        onpointerdown={(e) => e.stopPropagation()}
        ondragenter={(e) => {
          if (hasDraggedFiles(e)) {
            e.preventDefault();
            fileDragDepth += 1;
          }
        }}
        ondragover={(e) => {
          e.preventDefault();
          if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
        }}
        ondrop={(e) => {
          fileDragDepth = 0;
          void controller.handleCanvasDrop(e);
        }}
        class="{fileDragDepth > 0 ? 'pointer-events-none' : 'pointer-events-auto'} w-full max-w-sm rounded-2xl border border-[var(--border-subtle,#e5e2dc)] bg-[var(--surface-floating,rgba(255,255,255,0.94))] backdrop-blur-md shadow-[var(--shadow-md,0_8px_28px_rgba(28,25,23,0.06))] px-6 py-6 flex flex-col items-center text-center"
      >
        <div
          class="w-11 h-11 rounded-xl bg-[var(--accent-soft,rgba(15,118,110,0.09))] border border-[var(--accent-border,rgba(15,118,110,0.22))] text-[var(--accent-primary,#0f766e)] flex items-center justify-center"
          aria-hidden="true"
        >
          <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
            class="w-5 h-5"
          >
            <circle cx="12" cy="12" r="8.5" />
            <polygon points="15.2 8.8 13.6 13.6 8.8 15.2 10.4 10.4 15.2 8.8" />
          </svg>
        </div>

        <h2 class="mt-3.5 text-sm font-semibold text-[var(--text-primary,#1c1917)]">
          Your trip canvas is open
        </h2>
        <p class="mt-1.5 text-xs leading-relaxed text-[var(--text-secondary,#57534e)] max-w-xs">
          Collect places, links, and photos freely, then organize them into your day-by-day Schedule.
        </p>

        <div class="mt-4 flex items-center justify-center gap-2">
          <button
            type="button"
            onclick={() => void controller.addBlankCard()}
            class="h-8 px-3.5 rounded-lg text-xs font-medium inline-flex items-center justify-center gap-1.5 whitespace-nowrap bg-[var(--accent-primary,#0f766e)] text-white hover:bg-[var(--accent-primary-hover,#115e59)] shadow-[var(--shadow-xs,0_1px_2px_rgba(28,25,23,0.08))] transition-[background-color,border-color,color,transform] duration-150 motion-safe:active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              class="w-3.5 h-3.5 shrink-0"
            >
              <path d="M8 3.5v9M3.5 8h9" />
            </svg>
            <span>Create first card</span>
          </button>

          <button
            type="button"
            onclick={() => void controller.importImages()}
            class="h-8 px-3.5 rounded-lg text-xs font-medium inline-flex items-center justify-center gap-1.5 whitespace-nowrap border border-[var(--border-control,#d6d2c9)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)] transition-[background-color,border-color,color,transform] duration-150 motion-safe:active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              class="w-3.5 h-3.5 shrink-0 text-[var(--text-secondary,#57534e)]"
            >
              <rect x="2.25" y="2.75" width="11.5" height="10.5" rx="2" />
              <circle cx="5.75" cy="6" r="1" fill="currentColor" stroke="none" />
              <path d="M3.25 11.75l3-3 2 2 1.75-1.75 2.75 2.75" />
            </svg>
            <span>Choose photos</span>
          </button>
        </div>

        <p
          class="mt-4 pt-3.5 border-t border-[var(--border-subtle,#e5e2dc)] w-full text-[11px] text-[var(--text-muted,#78716c)] flex items-center justify-center gap-1 flex-wrap"
        >
          <span>Tip: Paste links, notes, or images with</span>
          <kbd
            class="px-1.5 py-0.5 rounded border border-[var(--border-control,#d6d2c9)] bg-[var(--surface-canvas,#f4f2ec)] font-sans text-[10px] font-medium text-[var(--text-secondary,#57534e)]"
          >
            {pasteShortcut}
          </kbd>
          <span>or drop image files anywhere here.</span>
        </p>
      </div>
    </div>
  {/if}

  {#if fileDragDepth > 0}
    <div
      class="absolute inset-x-3 top-14 bottom-3 z-30 pointer-events-none rounded-2xl border-2 border-dashed border-[var(--accent-primary,#0f766e)] bg-[var(--accent-soft,rgba(15,118,110,0.08))] flex items-center justify-center"
    >
      <div
        class="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-[var(--surface-floating,rgba(255,255,255,0.96))] border border-[var(--accent-border,rgba(15,118,110,0.28))] shadow-[var(--shadow-md,0_8px_24px_rgba(28,25,23,0.1))] text-xs font-medium text-[var(--text-primary,#1c1917)]"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-4 h-4 text-[var(--accent-primary,#0f766e)] shrink-0"
        >
          <rect x="2.25" y="2.75" width="11.5" height="10.5" rx="2" />
          <path d="M8 5.75v4.5M5.75 8h4.5" />
        </svg>
        <span>Drop images to add to canvas</span>
      </div>
    </div>
  {/if}

  <div class="absolute bottom-3.5 left-3.5 z-20 pointer-events-none select-none">
    {#if controller.isPanning || controller.spacePanActive}
      <div
        class="inline-flex items-center gap-1.5 bg-[var(--text-primary,#1c1917)] text-white text-[11px] font-medium px-2.5 py-1.5 rounded-lg shadow-sm"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-3.5 h-3.5 shrink-0"
        >
          <path d="M8 2.25v11.5M2.25 8h11.5M6.25 4L8 2.25 9.75 4M6.25 12L8 13.75 9.75 12M4 6.25L2.25 8 4 9.75M12 6.25L13.75 8 12 9.75" />
        </svg>
        <span>Pan mode · drag to move</span>
      </div>
    {:else if !isEmptyCanvas}
      <div
        class="hidden @[480px]:inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-[var(--border-subtle,#e5e2dc)] bg-[var(--surface-floating,rgba(255,255,255,0.88))] backdrop-blur-sm text-[11px] text-[var(--text-muted,#78716c)]"
      >
        <span>Space + drag to pan</span>
        <span aria-hidden="true">·</span>
        <span>{pasteShortcut} to paste</span>
      </div>
    {/if}
  </div>

  <div class="absolute bottom-3.5 right-3.5 z-20 flex items-center gap-1.5">
    <div
      role="group"
      aria-label="Canvas Zoom Controls"
      class="inline-flex items-center rounded-xl border border-[var(--border-subtle,#e5e2dc)] bg-[var(--surface-floating,rgba(255,255,255,0.94))] backdrop-blur-md shadow-[var(--shadow-sm,0_2px_10px_rgba(28,25,23,0.06))] p-1"
    >
      <button
        type="button"
        aria-label="Zoom Out"
        title="Zoom out ({zoomOutShortcut} / pinch)"
        disabled={controller.zoom <= CANVAS_BOUNDS.zoom.min}
        onclick={() => controller.zoomOut()}
        class="w-7 h-7 rounded-lg inline-flex items-center justify-center text-[var(--text-secondary,#57534e)] hover:text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)] disabled:opacity-35 disabled:pointer-events-none transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-3.5 h-3.5 shrink-0"
        >
          <path d="M3.5 8h9" />
        </svg>
      </button>

      <span
        class="w-11 text-center text-xs font-medium text-[var(--text-secondary,#57534e)] tabular-nums select-none"
        data-testid="zoom-indicator"
      >
        {Math.round(controller.zoom * 100)}%
      </span>

      <button
        type="button"
        aria-label="Zoom In"
        title="Zoom in ({zoomInShortcut} / pinch)"
        disabled={controller.zoom >= CANVAS_BOUNDS.zoom.max}
        onclick={() => controller.zoomIn()}
        class="w-7 h-7 rounded-lg inline-flex items-center justify-center text-[var(--text-secondary,#57534e)] hover:text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)] disabled:opacity-35 disabled:pointer-events-none transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-3.5 h-3.5 shrink-0"
        >
          <path d="M8 3.5v9M3.5 8h9" />
        </svg>
      </button>

      <div class="w-px h-4 bg-[var(--border-subtle,#e5e2dc)] mx-1"></div>

      <button
        type="button"
        title="Fit all items in view"
        onclick={() => controller.fitAll()}
        class="h-7 px-2.5 rounded-lg text-xs font-medium inline-flex items-center justify-center gap-1.5 whitespace-nowrap shrink-0 text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)] transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-3.5 h-3.5 shrink-0 text-[var(--text-secondary,#57534e)]"
        >
          <path d="M2.75 6V3.5a.75.75 0 0 1 .75-.75H6M10 2.75h2.5a.75.75 0 0 1 .75.75V6M13.25 10v2.5a.75.75 0 0 1-.75.75H10M6 13.25H3.5a.75.75 0 0 1-.75-.75V10" />
        </svg>
        <span>Fit All</span>
      </button>
    </div>
  </div>

  <CanvasLightbox />
</div>

<DeleteScheduledCardModal />
