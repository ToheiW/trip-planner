<script lang="ts">
  import { onMount } from "svelte";
  import type { Card, Group, Trip } from "../domain/types";
  import type { PlatformAdapter } from "../platform/adapter";
  import { isEditableTarget, parseClipboardContent } from "../canvas/clipboard";
  import {
    GROUP_COLORS,
    computeDropTargetIndex,
    findDropTargetGroupId,
    isGroupDescendant,
  } from "../canvas/groups";
  import CardNode from "./CardNode.svelte";
  import GroupNode from "./GroupNode.svelte";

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
  let groups = $state<Group[]>([]);
  let selectedCardId = $state<string | null>(null);
  let selectedGroupId = $state<string | null>(null);

  let editingCardId = $state<string | null>(null);
  let editTitle = $state("");
  let editNotes = $state("");
  let editSourceUrl = $state("");

  let editingGroupId = $state<string | null>(null);
  let editGroupTitle = $state("");
  let editGroupColor = $state("sky");

  let dropTargetGroupId = $state<string | null>(null);
  let dropRejectedGroupId = $state<string | null>(null);

  let panX = $state(0);
  let panY = $state(0);
  let zoom = $state(1);

  let viewportEl = $state<HTMLElement | null>(null);
  let loadedTripId = $state<string | null>(null);

  type DragState =
    | {
        kind: "card";
        cardId: string;
        startClientX: number;
        startClientY: number;
        origPosX: number;
        origPosY: number;
        origGroupId: string | null;
        moved: boolean;
      }
    | {
        kind: "group";
        groupId: string;
        startClientX: number;
        startClientY: number;
        origPosX: number;
        origPosY: number;
        origParentGroupId: string | null;
        moved: boolean;
      }
    | {
        kind: "wrapWidth";
        groupId: string;
        startClientX: number;
        origWidth: number;
        moved: boolean;
      };

  let dragState = $state<DragState | null>(null);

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

  let rootCards = $derived(cards.filter((c) => c.groupId === null));
  let rootGroups = $derived(groups.filter((g) => g.parentGroupId === null));
  let hasSelection = $derived(selectedCardId !== null || selectedGroupId !== null);

  $effect(() => {
    const currentTripId = trip.id;
    if (loadedTripId === currentTripId) return;
    flushPendingCameraSave();
    loadedTripId = currentTripId;
    selectedCardId = null;
    selectedGroupId = null;
    editingCardId = null;
    editingGroupId = null;

    if (trip.cameraInitialized) {
      panX = trip.cameraX;
      panY = trip.cameraY;
      zoom = trip.cameraZoom;
    } else {
      panX = 0;
      panY = 0;
      zoom = 1;
    }

    Promise.all([adapter.listCards(currentTripId), adapter.listGroups(currentTripId)])
      .then(([loadedCards, loadedGroups]) => {
        if (loadedTripId !== currentTripId) return;
        cards = loadedCards;
        groups = loadedGroups;
        if (
          !trip.cameraInitialized &&
          (loadedCards.some((c) => c.groupId === null) ||
            loadedGroups.some((g) => g.parentGroupId === null))
        ) {
          applyFitAll(loadedCards, loadedGroups, false);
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

  function clientToWorld(clientX: number, clientY: number): { x: number; y: number } {
    const rect = viewportEl?.getBoundingClientRect();
    const localX = rect ? clientX - rect.left : clientX;
    const localY = rect ? clientY - rect.top : clientY;
    return {
      x: Math.round(((localX - panX) / zoom) * 100) / 100,
      y: Math.round(((localY - panY) / zoom) * 100) / 100,
    };
  }

  async function refreshCanvasItems(targetTripId: string = trip.id) {
    const [loadedCards, loadedGroups] = await Promise.all([
      adapter.listCards(targetTripId),
      adapter.listGroups(targetTripId),
    ]);
    if (loadedTripId === targetTripId) {
      cards = loadedCards;
      groups = loadedGroups;
    }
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

  function applyFitAll(
    targetCards: Card[] = cards,
    targetGroups: Group[] = groups,
    shouldPersist = true
  ) {
    const looseCards = targetCards.filter((c) => c.groupId === null);
    const topGroups = targetGroups.filter((g) => g.parentGroupId === null);

    if (looseCards.length === 0 && topGroups.length === 0) {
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

    for (const c of looseCards) {
      minX = Math.min(minX, c.posX);
      minY = Math.min(minY, c.posY);
      maxX = Math.max(maxX, c.posX + c.width);
      maxY = Math.max(maxY, c.posY + 140);
    }
    for (const g of topGroups) {
      minX = Math.min(minX, g.posX);
      minY = Math.min(minY, g.posY);
      maxX = Math.max(maxX, g.posX + (g.wrapWidth ?? 420));
      maxY = Math.max(maxY, g.posY + 240);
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
      selectedGroupId = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleAddGroup() {
    const center = getViewportCenterWorld();
    const offset = (groups.length % 5) * 24;
    const color = GROUP_COLORS[groups.length % GROUP_COLORS.length].key;
    try {
      const created = await adapter.createGroup({
        tripId: trip.id,
        parentGroupId: null,
        title: "New Group",
        color,
        posX: center.x + offset,
        posY: center.y + offset,
        wrapWidth: null,
      });
      groups = [...groups, created];
      selectedGroupId = created.id;
      selectedCardId = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  function startEditingCard(card: Card) {
    selectedCardId = card.id;
    selectedGroupId = null;
    editingGroupId = null;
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

  function startEditingGroup(group: Group) {
    selectedGroupId = group.id;
    selectedCardId = null;
    editingCardId = null;
    editingGroupId = group.id;
    editGroupTitle = group.title;
    editGroupColor = group.color;
  }

  function cancelEditingGroup() {
    editingGroupId = null;
  }

  async function saveEditingGroup(event: SubmitEvent) {
    event.preventDefault();
    if (!editingGroupId) return;
    try {
      const updated = await adapter.updateGroup({
        id: editingGroupId,
        title: editGroupTitle,
        color: editGroupColor,
      });
      groups = groups.map((g) => (g.id === updated.id ? updated : g));
      editingGroupId = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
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
      selectedGroupId = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleDeleteSelected() {
    if (selectedCardId) {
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
      return;
    }

    if (selectedGroupId) {
      const idToDelete = selectedGroupId;
      try {
        await adapter.deleteGroup(idToDelete);
        selectedGroupId = null;
        if (editingGroupId === idToDelete) {
          editingGroupId = null;
        }
        await refreshCanvasItems(trip.id);
      } catch (err) {
        onError(err instanceof Error ? err.message : String(err));
      }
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
    selectedGroupId = null;
    editingCardId = null;
    editingGroupId = null;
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
    selectedGroupId = null;
    dragState = {
      kind: "card",
      cardId: card.id,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origPosX: card.posX,
      origPosY: card.posY,
      origGroupId: card.groupId,
      moved: false,
    };
  }

  function handleGroupPointerDown(event: PointerEvent, group: Group) {
    if (event.button !== 0 || editingGroupId === group.id) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest("button, a, input, textarea, select, [role='separator']")) return;

    event.stopPropagation();
    selectedGroupId = group.id;
    selectedCardId = null;
    dragState = {
      kind: "group",
      groupId: group.id,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origPosX: group.posX,
      origPosY: group.posY,
      origParentGroupId: group.parentGroupId,
      moved: false,
    };
  }

  function handleWrapWidthPointerDown(event: PointerEvent, group: Group) {
    if (event.button !== 0) return;
    event.stopPropagation();
    const el = document.querySelector<HTMLElement>(`[data-group-id="${group.id}"]`);
    const measuredWidth = el?.getBoundingClientRect().width ?? 0;
    const origWidth = group.wrapWidth ?? (measuredWidth > 0 ? measuredWidth : 480);

    selectedGroupId = group.id;
    selectedCardId = null;
    dragState = {
      kind: "wrapWidth",
      groupId: group.id,
      startClientX: event.clientX,
      origWidth,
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
      if ((event.key === "Delete" || event.key === "Backspace") && hasSelection) {
        event.preventDefault();
        void handleDeleteSelected();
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

      if (dragState.kind === "wrapWidth") {
        const dx = (event.clientX - dragState.startClientX) / zoom;
        if (!dragState.moved && Math.abs(dx) < 1) return;
        dragState.moved = true;
        const activeGroupId = dragState.groupId;
        const nextWidth = Math.max(280, Math.min(1400, Math.round(dragState.origWidth + dx)));
        groups = groups.map((g) =>
          g.id === activeGroupId ? { ...g, wrapWidth: nextWidth } : g
        );
        return;
      }

      const dx = (event.clientX - dragState.startClientX) / zoom;
      const dy = (event.clientY - dragState.startClientY) / zoom;
      if (!dragState.moved && Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
      dragState.moved = true;

      if (dragState.kind === "card") {
        dropTargetGroupId = findDropTargetGroupId(event.clientX, event.clientY);
        dropRejectedGroupId = null;

        if (dragState.origGroupId === null) {
          const activeCardId = dragState.cardId;
          const nextX = Math.round((dragState.origPosX + dx) * 100) / 100;
          const nextY = Math.round((dragState.origPosY + dy) * 100) / 100;
          cards = cards.map((c) =>
            c.id === activeCardId ? { ...c, posX: nextX, posY: nextY } : c
          );
        }
        return;
      }

      // Group drag
      const activeGroupId = dragState.groupId;
      const targetGid = findDropTargetGroupId(
        event.clientX,
        event.clientY,
        activeGroupId
      );
      if (targetGid && isGroupDescendant(groups, activeGroupId, targetGid)) {
        dropRejectedGroupId = targetGid;
        dropTargetGroupId = null;
      } else {
        dropRejectedGroupId = null;
        dropTargetGroupId = targetGid;
      }

      if (dragState.origParentGroupId === null) {
        const nextX = Math.round((dragState.origPosX + dx) * 100) / 100;
        const nextY = Math.round((dragState.origPosY + dy) * 100) / 100;
        groups = groups.map((g) =>
          g.id === activeGroupId ? { ...g, posX: nextX, posY: nextY } : g
        );
      }
    };

    const handlePointerUp = (event: PointerEvent) => {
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
      const hoveredTargetGroupId = dropTargetGroupId;
      const hoveredRejectedGroupId = dropRejectedGroupId;
      dragState = null;
      dropTargetGroupId = null;
      dropRejectedGroupId = null;

      if (!finished.moved) return;

      if (finished.kind === "wrapWidth") {
        const resizedGroup = groups.find((g) => g.id === finished.groupId);
        if (resizedGroup) {
          void adapter
            .updateGroupWrapWidth({
              id: resizedGroup.id,
              wrapWidth: resizedGroup.wrapWidth,
            })
            .catch((err) => {
              onError(err instanceof Error ? err.message : String(err));
            });
        }
        return;
      }

      if (finished.kind === "card") {
        if (hoveredTargetGroupId) {
          const targetIndex = computeDropTargetIndex(
            hoveredTargetGroupId,
            event.clientX,
            event.clientY,
            finished.cardId
          );
          void adapter
            .moveCard({
              cardId: finished.cardId,
              targetGroupId: hoveredTargetGroupId,
              targetIndex,
            })
            .then(() => refreshCanvasItems(trip.id))
            .catch((err) => {
              onError(err instanceof Error ? err.message : String(err));
            });
        } else if (finished.origGroupId !== null) {
          const world = clientToWorld(event.clientX, event.clientY);
          void adapter
            .moveCard({
              cardId: finished.cardId,
              targetGroupId: null,
              posX: world.x,
              posY: world.y,
            })
            .then(() => refreshCanvasItems(trip.id))
            .catch((err) => {
              onError(err instanceof Error ? err.message : String(err));
            });
        } else {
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
        return;
      }

      // Group pointerup
      if (hoveredRejectedGroupId) {
        onError("Cannot move a group into itself or its descendants");
        groups = groups.map((g) =>
          g.id === finished.groupId
            ? { ...g, posX: finished.origPosX, posY: finished.origPosY }
            : g
        );
        return;
      }

      if (hoveredTargetGroupId) {
        const targetIndex = computeDropTargetIndex(
          hoveredTargetGroupId,
          event.clientX,
          event.clientY,
          finished.groupId
        );
        void adapter
          .moveGroup({
            groupId: finished.groupId,
            targetParentGroupId: hoveredTargetGroupId,
            targetIndex,
          })
          .then(() => refreshCanvasItems(trip.id))
          .catch((err) => {
            onError(err instanceof Error ? err.message : String(err));
          });
      } else if (finished.origParentGroupId !== null) {
        const world = clientToWorld(event.clientX, event.clientY);
        void adapter
          .moveGroup({
            groupId: finished.groupId,
            targetParentGroupId: null,
            posX: world.x,
            posY: world.y,
          })
          .then(() => refreshCanvasItems(trip.id))
          .catch((err) => {
            onError(err instanceof Error ? err.message : String(err));
          });
      } else {
        const movedGroup = groups.find((g) => g.id === finished.groupId);
        if (movedGroup) {
          void adapter
            .updateGroupPosition({
              id: movedGroup.id,
              posX: movedGroup.posX,
              posY: movedGroup.posY,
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
      <button
        type="button"
        onclick={handleAddGroup}
        class="px-3 py-1.5 text-xs font-medium rounded-lg border border-slate-300 bg-white text-slate-700 hover:bg-slate-50 transition"
      >
        + Add Group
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
        disabled={!hasSelection}
        onclick={handleDeleteSelected}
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
      {#each rootGroups as group (group.id)}
        <GroupNode
          {group}
          allGroups={groups}
          allCards={cards}
          {selectedGroupId}
          {selectedCardId}
          {editingGroupId}
          {editingCardId}
          {dropTargetGroupId}
          {dropRejectedGroupId}
          {editGroupTitle}
          {editGroupColor}
          editCardTitle={editTitle}
          editCardNotes={editNotes}
          editCardSourceUrl={editSourceUrl}
          onEditGroupTitleChange={(v) => (editGroupTitle = v)}
          onEditGroupColorChange={(v) => (editGroupColor = v)}
          onEditCardTitleChange={(v) => (editTitle = v)}
          onEditCardNotesChange={(v) => (editNotes = v)}
          onEditCardSourceUrlChange={(v) => (editSourceUrl = v)}
          onGroupPointerDown={handleGroupPointerDown}
          onWrapWidthPointerDown={handleWrapWidthPointerDown}
          onStartEditGroup={startEditingGroup}
          onSaveEditGroup={saveEditingGroup}
          onCancelEditGroup={cancelEditingGroup}
          onCardPointerDown={handleCardPointerDown}
          onStartEditCard={startEditingCard}
          onSaveEditCard={saveEditingCard}
          onCancelEditCard={cancelEditingCard}
          onOpenUrl={(url) => void adapter.openExternalUrl(url)}
        />
      {/each}

      {#each rootCards as card (card.id)}
        <CardNode
          {card}
          nested={false}
          selected={selectedCardId === card.id}
          editing={editingCardId === card.id}
          {editTitle}
          {editNotes}
          {editSourceUrl}
          onEditTitleChange={(v) => (editTitle = v)}
          onEditNotesChange={(v) => (editNotes = v)}
          onEditSourceUrlChange={(v) => (editSourceUrl = v)}
          onPointerDown={handleCardPointerDown}
          onStartEdit={startEditingCard}
          onSaveEdit={saveEditingCard}
          onCancelEdit={cancelEditingCard}
          onOpenUrl={(url) => void adapter.openExternalUrl(url)}
        />
      {/each}
    </div>
  </section>
</div>
