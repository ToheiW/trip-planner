<script lang="ts">
  import { onMount } from "svelte";
  import type { Card, Trip } from "../domain/types";
  import type { PlatformAdapter } from "../platform/adapter";
  import { isEditableTarget, parseClipboardContent } from "../canvas/clipboard";

  let {
    trip,
    adapter,
    onTripUpdated,
    onError,
  }: {
    trip: Trip;
    adapter: PlatformAdapter;
    onTripUpdated: (updated: Trip) => void;
    onError: (message: string) => void;
  } = $props();

  let cards = $state<Card[]>([]);
  let selectedCardId = $state<string | null>(null);
  let editingCardId = $state<string | null>(null);
  let editTitle = $state("");
  let editNotes = $state("");
  let editSourceUrl = $state("");
  let panX = $state(0);
  let panY = $state(0);
  let zoom = $state(1);

  let viewportEl = $state<HTMLElement | null>(null);
  let loadedTripId = $state<string | null>(null);

  let dragState = $state<{
    cardId: string;
    startClientX: number;
    startClientY: number;
    origPosX: number;
    origPosY: number;
    moved: boolean;
  } | null>(null);

  let panDragState = $state<{
    startClientX: number;
    startClientY: number;
    origPanX: number;
    origPanY: number;
    moved: boolean;
  } | null>(null);

  let cameraSaveTimer: ReturnType<typeof setTimeout> | null = null;
  let pendingCameraTripId: string | null = null;

  const MIN_ZOOM = 0.2;
  const MAX_ZOOM = 3.0;

  $effect(() => {
    const currentTripId = trip.id;
    if (loadedTripId === currentTripId) return;
    flushPendingCameraSave();
    loadedTripId = currentTripId;
    selectedCardId = null;
    editingCardId = null;

    if (trip.cameraInitialized) {
      panX = trip.cameraX;
      panY = trip.cameraY;
      zoom = trip.cameraZoom;
    } else {
      panX = 0;
      panY = 0;
      zoom = 1;
    }

    adapter
      .listCards(currentTripId)
      .then((loadedCards) => {
        if (loadedTripId !== currentTripId) return;
        cards = loadedCards;
        if (!trip.cameraInitialized && loadedCards.length > 0) {
          applyFitAll(loadedCards, false);
        }
      })
      .catch((err) => {
        onError(err instanceof Error ? err.message : String(err));
      });
  });

  function clampZoom(value: number): number {
    return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, Math.round(value * 100) / 100));
  }

  function getViewportSize(): { width: number; height: number } {
    const rect = viewportEl?.getBoundingClientRect();
    return {
      width: rect && rect.width > 0 ? rect.width : 900,
      height: rect && rect.height > 0 ? rect.height : 600,
    };
  }

  function getViewportCenterWorld(): { x: number; y: number } {
    const { width, height } = getViewportSize();
    return {
      x: Math.round((width / 2 - panX) / zoom - 120),
      y: Math.round((height / 2 - panY) / zoom - 60),
    };
  }

  async function persistCamera(targetTripId: string = trip.id) {
    if (cameraSaveTimer) {
      clearTimeout(cameraSaveTimer);
      cameraSaveTimer = null;
    }
    pendingCameraTripId = null;
    try {
      const updated = await adapter.updateTripCamera({
        tripId: targetTripId,
        cameraX: panX,
        cameraY: panY,
        cameraZoom: zoom,
      });
      onTripUpdated(updated);
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  function scheduleCameraPersist(targetTripId: string = trip.id) {
    pendingCameraTripId = targetTripId;
    if (cameraSaveTimer) {
      clearTimeout(cameraSaveTimer);
    }
    cameraSaveTimer = setTimeout(() => {
      cameraSaveTimer = null;
      if (pendingCameraTripId) {
        void persistCamera(pendingCameraTripId);
      }
    }, 80);
  }

  function flushPendingCameraSave() {
    if (cameraSaveTimer && pendingCameraTripId) {
      clearTimeout(cameraSaveTimer);
      cameraSaveTimer = null;
      const idToSave = pendingCameraTripId;
      pendingCameraTripId = null;
      void persistCamera(idToSave);
    }
  }

  function applyFitAll(targetCards: Card[] = cards, shouldPersist = true) {
    if (targetCards.length === 0) {
      panX = 0;
      panY = 0;
      zoom = 1;
      if (shouldPersist) void persistCamera();
      return;
    }

    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;

    for (const c of targetCards) {
      minX = Math.min(minX, c.posX);
      minY = Math.min(minY, c.posY);
      maxX = Math.max(maxX, c.posX + c.width);
      maxY = Math.max(maxY, c.posY + 140);
    }

    const { width: vw, height: vh } = getViewportSize();
    const padding = 64;
    const contentW = Math.max(1, maxX - minX);
    const contentH = Math.max(1, maxY - minY);
    const fitZoom = clampZoom(
      Math.min((vw - padding * 2) / contentW, (vh - padding * 2) / contentH, 1.2)
    );

    const centerX = (minX + maxX) / 2;
    const centerY = (minY + maxY) / 2;
    zoom = fitZoom;
    panX = Math.round(vw / 2 - centerX * fitZoom);
    panY = Math.round(vh / 2 - centerY * fitZoom);

    if (shouldPersist) void persistCamera();
  }

  async function handleAddBlankCard() {
    const center = getViewportCenterWorld();
    const offset = (cards.length % 5) * 20;
    try {
      const created = await adapter.createCard({
        tripId: trip.id,
        title: null,
        notes: null,
        sourceUrl: null,
        posX: center.x + offset,
        posY: center.y + offset,
      });
      cards = [...cards, created];
      selectedCardId = created.id;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  function startEditingCard(card: Card) {
    selectedCardId = card.id;
    editingCardId = card.id;
    editTitle = card.title ?? "";
    editNotes = card.notes ?? "";
    editSourceUrl = card.sourceUrl ?? "";
  }

  function cancelEditingCard() {
    editingCardId = null;
  }

  async function saveEditingCard(event: SubmitEvent) {
    event.preventDefault();
    if (!editingCardId) return;
    try {
      const updated = await adapter.updateCard({
        id: editingCardId,
        title: editTitle.trim() || null,
        notes: editNotes.trim() || null,
        sourceUrl: editSourceUrl.trim() || null,
      });
      cards = cards.map((c) => (c.id === updated.id ? updated : c));
      editingCardId = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  function formatDisplayUrl(url: string): string {
    try {
      const parsed = new URL(url);
      return parsed.hostname.replace(/^www\./i, "") + (parsed.pathname === "/" ? "" : parsed.pathname);
    } catch {
      return url;
    }
  }

  async function handlePasteFromClipboard() {
    try {
      const raw = await adapter.readClipboardText();
      const parsed = parseClipboardContent(raw);
      if (!parsed) return;

      const center = getViewportCenterWorld();
      const offset = (cards.length % 5) * 20;
      const created = await adapter.createCard(
        parsed.kind === "url"
          ? {
              tripId: trip.id,
              title: parsed.defaultTitle,
              notes: null,
              sourceUrl: parsed.url,
              posX: center.x + offset,
              posY: center.y + offset,
            }
          : {
              tripId: trip.id,
              title: null,
              notes: parsed.text,
              sourceUrl: null,
              posX: center.x + offset,
              posY: center.y + offset,
            }
      );
      cards = [...cards, created];
      selectedCardId = created.id;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleDeleteSelectedCard() {
    if (!selectedCardId) return;
    const idToDelete = selectedCardId;
    try {
      await adapter.deleteCard(idToDelete);
      cards = cards.filter((c) => c.id !== idToDelete);
      selectedCardId = null;
      if (editingCardId === idToDelete) {
        editingCardId = null;
      }
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  function handleViewportWheel(event: WheelEvent) {
    event.preventDefault();
    if (event.ctrlKey) {
      const rect = viewportEl?.getBoundingClientRect();
      const cursorX = rect ? event.clientX - rect.left : event.clientX;
      const cursorY = rect ? event.clientY - rect.top : event.clientY;
      const worldX = (cursorX - panX) / zoom;
      const worldY = (cursorY - panY) / zoom;
      const factor = Math.exp(-event.deltaY * 0.005);
      const nextZoom = clampZoom(zoom * factor);
      zoom = nextZoom;
      panX = Math.round(cursorX - worldX * nextZoom);
      panY = Math.round(cursorY - worldY * nextZoom);
    } else {
      panX = Math.round(panX - event.deltaX);
      panY = Math.round(panY - event.deltaY);
    }
    scheduleCameraPersist(trip.id);
  }

  function handleViewportPointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    selectedCardId = null;
    editingCardId = null;
    panDragState = {
      startClientX: event.clientX,
      startClientY: event.clientY,
      origPanX: panX,
      origPanY: panY,
      moved: false,
    };
  }

  function handleCardPointerDown(event: PointerEvent, card: Card) {
    if (event.button !== 0 || editingCardId === card.id) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest("button, a, input, textarea, select")) return;

    event.stopPropagation();
    selectedCardId = card.id;
    dragState = {
      cardId: card.id,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origPosX: card.posX,
      origPosY: card.posY,
      moved: false,
    };
  }

  onMount(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (
        isEditableTarget(document.activeElement) ||
        isEditableTarget(event.target)
      ) {
        return;
      }
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "v") {
        event.preventDefault();
        void handlePasteFromClipboard();
        return;
      }
      if ((event.key === "Delete" || event.key === "Backspace") && selectedCardId) {
        event.preventDefault();
        void handleDeleteSelectedCard();
      }
    };

    const handlePointerMove = (event: PointerEvent) => {
      if (panDragState) {
        const dx = event.clientX - panDragState.startClientX;
        const dy = event.clientY - panDragState.startClientY;
        if (!panDragState.moved && Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
        panDragState.moved = true;
        panX = Math.round(panDragState.origPanX + dx);
        panY = Math.round(panDragState.origPanY + dy);
        return;
      }
      if (!dragState) return;
      const dx = (event.clientX - dragState.startClientX) / zoom;
      const dy = (event.clientY - dragState.startClientY) / zoom;
      if (!dragState.moved && Math.abs(dx) < 1 && Math.abs(dy) < 1) return;

      dragState.moved = true;
      const nextX = Math.round((dragState.origPosX + dx) * 100) / 100;
      const nextY = Math.round((dragState.origPosY + dy) * 100) / 100;
      cards = cards.map((c) =>
        c.id === dragState!.cardId ? { ...c, posX: nextX, posY: nextY } : c
      );
    };

    const handlePointerUp = () => {
      if (panDragState) {
        const finishedPan = panDragState;
        panDragState = null;
        if (finishedPan.moved) {
          void persistCamera(trip.id);
        }
        return;
      }
      if (!dragState) return;
      const finished = dragState;
      dragState = null;
      if (finished.moved) {
        const movedCard = cards.find((c) => c.id === finished.cardId);
        if (movedCard) {
          void adapter
            .updateCardPosition({
              id: movedCard.id,
              posX: movedCard.posX,
              posY: movedCard.posY,
            })
            .catch((err) => {
              onError(err instanceof Error ? err.message : String(err));
            });
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
    };
  });
</script>

<div class="flex-1 flex flex-col min-h-0 relative">
  <div
    class="h-11 px-4 border-b border-slate-200 bg-white/95 backdrop-blur flex items-center justify-between gap-3 shrink-0 z-10"
    role="toolbar"
    aria-label="Canvas Toolbar"
  >
    <div class="flex items-center gap-2">
      <button
        type="button"
        onclick={handleAddBlankCard}
        class="px-3 py-1.5 text-xs font-medium rounded-lg bg-blue-600 text-white hover:bg-blue-700 transition"
      >
        + Add Card
      </button>
    </div>

    <div class="flex items-center gap-1.5">
      <button
        type="button"
        aria-label="Zoom Out"
        onclick={() => {
          zoom = clampZoom(zoom / 1.25);
          void persistCamera();
        }}
        class="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
      >
        −
      </button>
      <span
        class="w-12 text-center text-xs font-medium text-slate-600 tabular-nums"
        data-testid="zoom-indicator"
      >
        {Math.round(zoom * 100)}%
      </span>
      <button
        type="button"
        aria-label="Zoom In"
        onclick={() => {
          zoom = clampZoom(zoom * 1.25);
          void persistCamera();
        }}
        class="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
      >
        +
      </button>
      <button
        type="button"
        onclick={() => applyFitAll()}
        class="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
      >
        Fit All
      </button>
      <div class="w-px h-4 bg-slate-200 mx-1"></div>
      <button
        type="button"
        disabled={!selectedCardId}
        onclick={handleDeleteSelectedCard}
        class="px-2.5 py-1 text-xs font-medium rounded-md border border-red-200 text-red-600 bg-white hover:bg-red-50 disabled:opacity-40 disabled:pointer-events-none transition"
      >
        Delete
      </button>
    </div>
  </div>

  <section
    bind:this={viewportEl}
    data-testid="canvas-viewport"
    aria-label="Canvas"
    onwheel={handleViewportWheel}
    onpointerdown={handleViewportPointerDown}
    class="flex-1 relative overflow-hidden bg-slate-50 select-none"
    style="background-image: radial-gradient(#cbd5e1 1px, transparent 1px); background-size: {20 * zoom}px {20 * zoom}px; background-position: {panX}px {panY}px;"
  >
    <div
      data-testid="canvas-world"
      class="absolute top-0 left-0 will-change-transform"
      style="transform: translate3d({panX}px, {panY}px, 0) scale({zoom}); transform-origin: 0 0;"
    >
      {#each cards as card (card.id)}
        <article
          data-testid="canvas-card"
          onpointerdown={(e) => handleCardPointerDown(e, card)}
          ondblclick={(e) => {
            e.stopPropagation();
            startEditingCard(card);
          }}
          style="left: {card.posX}px; top: {card.posY}px; width: {card.width}px;"
          class="absolute rounded-xl bg-white border shadow-sm p-3 transition-shadow cursor-grab active:cursor-grabbing {selectedCardId === card.id
            ? 'border-blue-500 ring-2 ring-blue-500/20 shadow-md'
            : 'border-slate-200 hover:shadow'}"
        >
          {#if editingCardId === card.id}
            <form
              onsubmit={saveEditingCard}
              class="space-y-2"
            >
              <div>
                <label for="card-title-{card.id}" class="sr-only">Card Title</label>
                <input
                  id="card-title-{card.id}"
                  type="text"
                  bind:value={editTitle}
                  placeholder="Title"
                  class="w-full px-2 py-1 text-xs font-medium rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
                />
              </div>
              <div>
                <label for="card-notes-{card.id}" class="sr-only">Card Notes</label>
                <textarea
                  id="card-notes-{card.id}"
                  rows="3"
                  bind:value={editNotes}
                  placeholder="Notes"
                  class="w-full px-2 py-1 text-xs rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
                ></textarea>
              </div>
              <div>
                <label for="card-url-{card.id}" class="sr-only">Source URL</label>
                <input
                  id="card-url-{card.id}"
                  type="url"
                  bind:value={editSourceUrl}
                  placeholder="https://..."
                  class="w-full px-2 py-1 text-xs rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
                />
              </div>
              <div class="flex justify-end gap-1.5 pt-1">
                <button
                  type="button"
                  onclick={cancelEditingCard}
                  class="px-2 py-1 text-[11px] rounded border border-slate-300 text-slate-600 hover:bg-slate-50"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  class="px-2.5 py-1 text-[11px] font-medium rounded bg-blue-600 text-white hover:bg-blue-700"
                >
                  Save
                </button>
              </div>
            </form>
          {:else}
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0 flex-1">
                {#if card.title}
                  <h3 class="text-sm font-semibold text-slate-900 break-words">{card.title}</h3>
                {/if}
              </div>
              <button
                type="button"
                aria-label="Edit card"
                onclick={(e) => {
                  e.stopPropagation();
                  startEditingCard(card);
                }}
                class="shrink-0 px-1.5 py-0.5 text-[11px] font-medium rounded text-slate-500 hover:text-slate-800 hover:bg-slate-100 transition"
              >
                Edit
              </button>
            </div>
            {#if card.notes}
              <p class="text-xs text-slate-600 whitespace-pre-wrap break-words {card.title ? 'mt-1.5' : ''}">
                {card.notes}
              </p>
            {/if}
            {#if card.sourceUrl}
              <button
                type="button"
                onclick={(e) => {
                  e.stopPropagation();
                  if (card.sourceUrl) void adapter.openExternalUrl(card.sourceUrl);
                }}
                class="mt-2 inline-flex items-center gap-1 max-w-full text-[11px] font-medium text-blue-600 hover:text-blue-800 hover:underline truncate"
                title={card.sourceUrl}
              >
                {formatDisplayUrl(card.sourceUrl)}
              </button>
            {/if}
            {#if !card.title && !card.notes && !card.sourceUrl}
              <p class="text-xs italic text-slate-400 mt-1">Empty Card — double-click to edit</p>
            {/if}
          {/if}
        </article>
      {/each}
    </div>
  </section>
</div>
