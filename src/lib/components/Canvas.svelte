<script lang="ts">
  import { onMount } from "svelte";
  import type {
    Card,
    DeleteCardMode,
    Group,
  } from "../domain/types";
  import { isEditableTarget } from "../canvas/clipboard";
  import {
    GROUP_COLORS,
    computeDropTargetIndex,
    findDropTargetGroupId,
    isGroupDescendant,
  } from "../canvas/groups";
  import CardItem from "./CardItem.svelte";
  import GroupContainer from "./GroupContainer.svelte";
  import { useVault } from "../state/vaultContext";
  import { setCanvasContext } from "../canvas/canvasContext";
  import type { PreviewSession } from "../state/VaultState.svelte";

  const vault = useVault();
  let trip = $derived(vault.activeTrip!);
  let days = $derived(vault.scheduleDays);
  let cards = $derived(vault.cards);
  let groups = $derived(vault.groups);
  const onError = (message: string) => vault.reportError(message);
  const onBadgeClick = (dayId: string, entryId: string | null) => vault.showScheduleEntry(dayId, entryId);
  const onStartScheduleDrag = (card: Card, clientX: number, clientY: number) => vault.startScheduleDrag(card, clientX, clientY);
  let selectedCardId = $state<string | null>(null);
  let selectedGroupId = $state<string | null>(null);

  let editingCardId = $state<string | null>(null);
  let editingGroupId = $state<string | null>(null);

  let dropTargetGroupId = $state<string | null>(null);
  let dropRejectedGroupId = $state<string | null>(null);

  let schedulePopoverCardId = $state<string | null>(null);
  let pendingDeleteCard = $state<Card | null>(null);
  let panX = $state(0);
  let panY = $state(0);
  let zoom = $state(1);

  let canvasSurfaceEl = $state<HTMLElement | null>(null);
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

  let resizeState = $state<{
    cardId: string;
    startClientX: number;
    startClientY: number;
    origWidth: number;
    origImageHeight: number;
    moved: boolean;
  } | null>(null);
  let dragPreview: PreviewSession<Card | Group> | null = null;
  let resizePreview: PreviewSession<Card> | null = null;

  let lightboxCardId = $state<string | null>(null);
  let lightboxCard = $derived(cards.find((c) => c.id === lightboxCardId) ?? null);
  let suppressNextImageClick = false;

  let cameraSaveTimer: ReturnType<typeof setTimeout> | null = null;
  let pendingCameraTripId: string | null = null;

  const MIN_ZOOM = 0.2;
  const MAX_ZOOM = 3.0;
  const MIN_CARD_WIDTH = 180;
  const MAX_CARD_WIDTH = 640;
  const MIN_CARD_IMAGE_HEIGHT = 100;
  const MAX_CARD_IMAGE_HEIGHT = 600;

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
    schedulePopoverCardId = null;
    dropTargetGroupId = null;
    dropRejectedGroupId = null;
    lightboxCardId = null;
    pendingDeleteCard = null;
    dragState = null;
    resizeState = null;
    dragPreview = null;
    resizePreview = null;

    if (trip.cameraInitialized) {
      panX = trip.cameraX;
      panY = trip.cameraY;
      zoom = trip.cameraZoom;
    } else {
      panX = 0;
      panY = 0;
      zoom = 1;
    }

    if (!trip.cameraInitialized && (cards.some((c) => c.groupId === null) || groups.some((g) => g.parentGroupId === null))) {
      applyFitAll(cards, groups, false);
    }
  });

  function clampZoom(value: number): number {
    return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, Math.round(value * 100) / 100));
  }

  function getCanvasSurfaceSize(): { width: number; height: number } {
    const rect = canvasSurfaceEl?.getBoundingClientRect();
    return {
      width: rect && rect.width > 0 ? rect.width : 900,
      height: rect && rect.height > 0 ? rect.height : 600,
    };
  }

  function getCanvasCenterWorld(): { x: number; y: number } {
    const { width, height } = getCanvasSurfaceSize();
    return {
      x: Math.round((width / 2 - panX) / zoom - 120),
      y: Math.round((height / 2 - panY) / zoom - 60),
    };
  }

  function clientToWorld(clientX: number, clientY: number): { x: number; y: number } {
    const rect = canvasSurfaceEl?.getBoundingClientRect();
    const localX = rect ? clientX - rect.left : clientX;
    const localY = rect ? clientY - rect.top : clientY;
    return {
      x: Math.round(((localX - panX) / zoom) * 100) / 100,
      y: Math.round(((localY - panY) / zoom) * 100) / 100,
    };
  }

  async function persistCamera(targetTripId: string = trip.id) {
    if (cameraSaveTimer) {
      clearTimeout(cameraSaveTimer);
      cameraSaveTimer = null;
    }
    pendingCameraTripId = null;
    try {
      await vault.updateTripCamera({
        tripId: targetTripId,
        cameraX: panX,
        cameraY: panY,
        cameraZoom: zoom,
      });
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
      maxY = Math.max(maxY, c.posY + (c.imagePath ? c.imageHeight + 80 : 140));
    }
    for (const g of topGroups) {
      minX = Math.min(minX, g.posX);
      minY = Math.min(minY, g.posY);
      maxX = Math.max(maxX, g.posX + (g.wrapWidth ?? 420));
      maxY = Math.max(maxY, g.posY + 240);
    }

    const { width: vw, height: vh } = getCanvasSurfaceSize();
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
    const center = getCanvasCenterWorld();
    const offset = (cards.length % 5) * 20;
    try {
      const created = await vault.createCard({
        tripId: trip.id,
        title: null,
        notes: null,
        sourceUrl: null,
        posX: center.x + offset,
        posY: center.y + offset,
      });
      selectedCardId = created.id;
      selectedGroupId = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleAddGroup() {
    const center = getCanvasCenterWorld();
    const offset = (groups.length % 5) * 24;
    const color = GROUP_COLORS[groups.length % GROUP_COLORS.length].key;
    try {
      const created = await vault.createGroup({
        tripId: trip.id,
        parentGroupId: null,
        title: "New Group",
        color,
        posX: center.x + offset,
        posY: center.y + offset,
        wrapWidth: null,
      });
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
    schedulePopoverCardId = null;
    editingCardId = card.id;
  }

  function cancelEditingCard() {
    editingCardId = null;
  }

  function openSchedulePopover(cardId: string) {
    editingCardId = null;
    editingGroupId = null;
    schedulePopoverCardId = cardId;
  }

  function startEditingGroup(group: Group) {
    selectedGroupId = group.id;
    selectedCardId = null;
    editingCardId = null;
    schedulePopoverCardId = null;
    editingGroupId = group.id;
  }

  function cancelEditingGroup() {
    editingGroupId = null;
  }

  async function handlePasteFromClipboard() {
    try {
      const center = getCanvasCenterWorld();
      const offset = (cards.length % 5) * 20;
      const created = await vault.pasteFromClipboard(selectedCardId, {
        x: center.x + offset,
        y: center.y + offset,
      });
      if (!created) return;
      selectedCardId = created.id;
      selectedGroupId = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  const IMAGE_EXTENSIONS = new Set([
    "png",
    "jpg",
    "jpeg",
    "webp",
    "gif",
    "heic",
    "heif",
    "bmp",
    "tiff",
    "tif",
    "avif",
    "svg",
  ]);

  function isSupportedImagePath(filePath: string): boolean {
    const ext = filePath.split(".").pop()?.toLowerCase() ?? "";
    return IMAGE_EXTENSIONS.has(ext);
  }

  async function importImageFilesAt(paths: string[], baseWorld: { x: number; y: number }) {
    const imagePaths = paths.filter(isSupportedImagePath);
    if (imagePaths.length === 0) return;
    try {
      const createdCards: Card[] = [];
      for (let i = 0; i < imagePaths.length; i++) {
        const offset = i * 24;
        const created = await vault.createCardFromImageFile({
          tripId: trip.id,
          filePath: imagePaths[i],
          posX: baseWorld.x + offset,
          posY: baseWorld.y + offset,
        });
        createdCards.push(created);
      }
      selectedCardId = createdCards[createdCards.length - 1].id;
      selectedGroupId = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleImportImagesFromToolbar() {
    try {
      const center = getCanvasCenterWorld();
      const createdCards = await vault.pickAndImportImages(center);
      if (createdCards.length > 0) {
        selectedCardId = createdCards[createdCards.length - 1].id;
        selectedGroupId = null;
      }
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handlePickImageForCard(cardId: string) {
    try {
      await vault.pickAndAttachImage(cardId);
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  function handleOpenLightbox(cardId: string) {
    if (suppressNextImageClick) {
      suppressNextImageClick = false;
      return;
    }
    lightboxCardId = cardId;
  }

  async function handleViewportDrop(event: DragEvent) {
    event.preventDefault();
    const files = Array.from(event.dataTransfer?.files ?? []);
    if (files.length === 0) return;
    const baseWorld = clientToWorld(event.clientX, event.clientY);
    try {
      const createdCards: Card[] = [];
      for (let i = 0; i < files.length; i++) {
        const file = files[i];
        const ext = file.name.split(".").pop()?.toLowerCase() ?? "";
        if (!IMAGE_EXTENSIONS.has(ext) && !file.type.startsWith("image/")) continue;
        const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
        const offset = i * 24;
        const created = await vault.createCardFromImageBytes({
          tripId: trip.id,
          bytes,
          extension: ext || "png",
          posX: baseWorld.x + offset,
          posY: baseWorld.y + offset,
        });
        createdCards.push(created);
      }
      if (createdCards.length > 0) {
        selectedCardId = createdCards[createdCards.length - 1].id;
        selectedGroupId = null;
      }
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  function hasLinkedEntries(cardId: string): boolean {
    return days.some((d) =>
      d.sections.some((s) => s.entries.some((e) => e.cardId === cardId))
    );
  }

  async function executeDeleteCard(cardId: string, mode?: DeleteCardMode) {
    try {
      await vault.deleteCard(cardId, mode);
      if (selectedCardId === cardId) selectedCardId = null;
      if (editingCardId === cardId) editingCardId = null;
      pendingDeleteCard = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleDeleteSelected() {
    if (selectedCardId) {
      const card = cards.find((c) => c.id === selectedCardId);
      if (!card) return;
      if (hasLinkedEntries(card.id)) {
        pendingDeleteCard = card;
        return;
      }
      await executeDeleteCard(card.id);
      return;
    }

    if (selectedGroupId) {
      const idToDelete = selectedGroupId;
      try {
        await vault.deleteGroup(idToDelete);
        selectedGroupId = null;
        if (editingGroupId === idToDelete) {
          editingGroupId = null;
        }
      } catch (err) {
        onError(err instanceof Error ? err.message : String(err));
      }
    }
  }

  function handleViewportWheel(event: WheelEvent) {
    event.preventDefault();
    if (event.ctrlKey) {
      const rect = canvasSurfaceEl?.getBoundingClientRect();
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
    if (event.button !== 0) return;
    event.stopPropagation();
    if (editingCardId === card.id) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest("button, a, input, textarea, select")) return;

    selectedCardId = card.id;
    suppressNextImageClick = false;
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
    dragPreview = vault.beginCardPreview(card.id);
  }

  function handleGroupPointerDown(event: PointerEvent, group: Group) {
    if (event.button !== 0) return;
    event.stopPropagation();
    if (editingGroupId === group.id) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest("button, a, input, textarea, select, [role='separator']")) return;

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
    dragPreview = vault.beginGroupPreview(group.id);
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
    dragPreview = vault.beginGroupPreview(group.id);
  }

  function handleResizePointerDown(event: PointerEvent, card: Card) {
    if (event.button !== 0) return;
    event.stopPropagation();
    selectedCardId = card.id;
    resizeState = {
      cardId: card.id,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origWidth: card.width,
      origImageHeight: card.imageHeight,
      moved: false,
    };
    resizePreview = vault.beginCardPreview(card.id);
  }

  async function toggleCardImageFit(card: Card) {
    try {
      const nextFit = card.imageFit === "fill" ? "fit" : "fill";
      await vault.updateCardImageFit({
        id: card.id,
        imageFit: nextFit,
      });
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  onMount(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && lightboxCardId) {
        event.preventDefault();
        lightboxCardId = null;
        return;
      }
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
      if (resizeState) {
        const dx = (event.clientX - resizeState.startClientX) / zoom;
        const dy = (event.clientY - resizeState.startClientY) / zoom;
        if (!resizeState.moved && Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
        resizeState.moved = true;
        const nextWidth = Math.min(
          MAX_CARD_WIDTH,
          Math.max(MIN_CARD_WIDTH, Math.round(resizeState.origWidth + dx))
        );
        const nextImageHeight = Math.min(
          MAX_CARD_IMAGE_HEIGHT,
          Math.max(MIN_CARD_IMAGE_HEIGHT, Math.round(resizeState.origImageHeight + dy))
        );
        resizePreview?.preview({ width: nextWidth, imageHeight: nextImageHeight });
        return;
      }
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
        const nextWidth = Math.max(280, Math.min(1400, Math.round(dragState.origWidth + dx)));
        dragPreview?.preview({ wrapWidth: nextWidth });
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
          const nextX = Math.round((dragState.origPosX + dx) * 100) / 100;
          const nextY = Math.round((dragState.origPosY + dy) * 100) / 100;
          dragPreview?.preview({ posX: nextX, posY: nextY });
        }
        return;
      }

      // Group drag
      const activeGroupId = dragState.groupId;
      const targetGid = findDropTargetGroupId(event.clientX, event.clientY);
      if (targetGid && (targetGid === activeGroupId || isGroupDescendant(groups, activeGroupId, targetGid))) {
        dropRejectedGroupId = targetGid;
        dropTargetGroupId = null;
      } else {
        dropRejectedGroupId = null;
        dropTargetGroupId = targetGid;
      }

      if (dragState.origParentGroupId === null) {
        const nextX = Math.round((dragState.origPosX + dx) * 100) / 100;
        const nextY = Math.round((dragState.origPosY + dy) * 100) / 100;
        dragPreview?.preview({ posX: nextX, posY: nextY });
      }
    };

    const handlePointerUp = (event: PointerEvent) => {
      if (resizeState) {
        const finishedResize = resizeState;
        const preview = resizePreview;
        resizeState = null;
        resizePreview = null;
        if (finishedResize.moved) {
          void preview?.commit({ kind: "resize" }).catch(vault.reportError.bind(vault));
        } else preview?.cancel();
        return;
      }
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
      const preview = dragPreview;
      dragPreview = null;
      const hoveredTargetGroupId = dropTargetGroupId;
      const hoveredRejectedGroupId = dropRejectedGroupId;
      dragState = null;
      dropTargetGroupId = null;
      dropRejectedGroupId = null;

      if (!finished.moved) { preview?.cancel(); return; }

      if (finished.kind === "card") {
        suppressNextImageClick = true;
      }

      if (finished.kind === "wrapWidth") {
        void preview?.commit({ kind: "wrapWidth" }).catch(vault.reportError.bind(vault));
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
          void preview?.commit({ kind: "move", targetGroupId: hoveredTargetGroupId, targetIndex }).catch(vault.reportError.bind(vault));
        } else if (finished.origGroupId !== null) {
          const world = clientToWorld(event.clientX, event.clientY);
          void preview?.commit({ kind: "move", targetGroupId: null, posX: world.x, posY: world.y }).catch(vault.reportError.bind(vault));
        } else {
          void preview?.commit({ kind: "position" }).catch(vault.reportError.bind(vault));
        }
        return;
      }

      // Group pointerup
      if (hoveredRejectedGroupId) {
        onError("Cannot move a group into itself or its descendants");
        preview?.cancel();
        return;
      }

      if (hoveredTargetGroupId) {
        const targetIndex = computeDropTargetIndex(
          hoveredTargetGroupId,
          event.clientX,
          event.clientY,
          finished.groupId
        );
        void preview?.commit({ kind: "move", targetParentGroupId: hoveredTargetGroupId, targetIndex }).catch(vault.reportError.bind(vault));
      } else if (finished.origParentGroupId !== null) {
        const world = clientToWorld(event.clientX, event.clientY);
        void preview?.commit({ kind: "move", targetParentGroupId: null, posX: world.x, posY: world.y }).catch(vault.reportError.bind(vault));
      } else {
        void preview?.commit({ kind: "position" }).catch(vault.reportError.bind(vault));
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    const unlistenDrop = vault.onNativeFileDrop((paths, position) => {
      const world = clientToWorld(position.x, position.y);
      void importImageFilesAt(paths, world);
    });
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
      unlistenDrop();
    };
  });

  setCanvasContext({
    get selectedCardId() { return selectedCardId; },
    get selectedGroupId() { return selectedGroupId; },
    get editingCardId() { return editingCardId; },
    get editingGroupId() { return editingGroupId; },
    get dropTargetGroupId() { return dropTargetGroupId; },
    get dropRejectedGroupId() { return dropRejectedGroupId; },
    get schedulePopoverCardId() { return schedulePopoverCardId; },
    editCard: startEditingCard,
    editGroup: startEditingGroup,
    closeCardEditor: cancelEditingCard,
    closeGroupEditor: cancelEditingGroup,
    cardPointerDown: handleCardPointerDown,
    groupPointerDown: handleGroupPointerDown,
    wrapWidthPointerDown: handleWrapWidthPointerDown,
    resizeCardPointerDown: handleResizePointerDown,
    openUrl: (url) => { void vault.openExternalUrl(url).catch(vault.reportError.bind(vault)); },
    pickImage: (cardId) => { void handlePickImageForCard(cardId); },
    openLightbox: handleOpenLightbox,
    toggleImageFit: (card) => { void toggleCardImageFit(card); },
    startScheduleDrag: onStartScheduleDrag,
    badgeClick: onBadgeClick,
    openSchedulePopover,
    closeSchedulePopover: () => { schedulePopoverCardId = null; },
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
      <button
        type="button"
        onclick={handleImportImagesFromToolbar}
        class="px-3 py-1.5 text-xs font-medium rounded-lg border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
      >
        Import Images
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
    bind:this={canvasSurfaceEl}
    data-testid="canvas-surface"
    aria-label="Canvas"
    onwheel={handleViewportWheel}
    onpointerdown={handleViewportPointerDown}
    ondragover={(e) => e.preventDefault()}
    ondrop={handleViewportDrop}
    class="flex-1 relative overflow-hidden bg-slate-50 select-none"
    style="background-image: radial-gradient(#cbd5e1 1px, transparent 1px); background-size: {20 * zoom}px {20 * zoom}px; background-position: {panX}px {panY}px;"
  >
    <div
      data-testid="canvas-world"
      class="absolute top-0 left-0 will-change-transform"
      style="transform: translate3d({panX}px, {panY}px, 0) scale({zoom}); transform-origin: 0 0;"
    >
      {#each rootGroups as group (group.id)}
        <GroupContainer {group} />
      {/each}

      {#each rootCards as card (card.id)}
        <CardItem {card} nested={false} />
      {/each}
    </div>
  </section>

  {#if lightboxCard && lightboxCard.imagePath}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Image Lightbox"
      tabindex="-1"
      onclick={(e) => {
        if (e.target === e.currentTarget) lightboxCardId = null;
      }}
      class="fixed inset-0 z-50 bg-slate-950/85 backdrop-blur-sm flex items-center justify-center p-6"
    >
      <div class="relative max-w-[90vw] max-h-[90vh] flex flex-col items-center">
        <button
          type="button"
          aria-label="Close lightbox"
          onclick={() => (lightboxCardId = null)}
          class="absolute -top-3 -right-3 w-8 h-8 rounded-full bg-white text-slate-800 shadow-lg flex items-center justify-center text-sm font-bold hover:bg-slate-100 transition"
        >
          ✕
        </button>
        <img
          src={vault.resolveImageSrc(lightboxCard.imagePath)}
          alt={lightboxCard.title ?? "Trip inspiration"}
          class="max-w-[90vw] max-h-[85vh] object-contain rounded-lg shadow-2xl"
        />
        {#if lightboxCard.title}
          <p class="mt-3 text-sm font-medium text-white/90">{lightboxCard.title}</p>
        {/if}
      </div>
    </div>
  {/if}
</div>

{#if pendingDeleteCard}
  <div
    class="fixed inset-0 z-50 bg-slate-900/40 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="delete-scheduled-card-heading"
  >
    <div class="w-full max-w-md rounded-xl bg-white shadow-xl border border-slate-200 p-5 space-y-4">
      <h2 id="delete-scheduled-card-heading" class="text-base font-semibold text-slate-900">
        Delete Scheduled Card
      </h2>
      <p class="text-sm text-slate-600">
        <span class="font-medium text-slate-900">"{pendingDeleteCard.title ?? pendingDeleteCard.sourceUrl ?? "This Card"}"</span>
        is linked to one or more Schedule Entries. Choose what to do with those entries:
      </p>
      <div class="flex flex-col gap-2 pt-1">
        <button
          type="button"
          onclick={() => pendingDeleteCard && void executeDeleteCard(pendingDeleteCard.id, "delete_entries")}
          class="w-full px-3.5 py-2 text-sm font-medium rounded-lg bg-red-600 text-white hover:bg-red-700 transition"
        >
          Delete Schedule Entries
        </button>
        <button
          type="button"
          onclick={() => pendingDeleteCard && void executeDeleteCard(pendingDeleteCard.id, "detach_entries")}
          class="w-full px-3.5 py-2 text-sm font-medium rounded-lg border border-slate-300 text-slate-800 bg-white hover:bg-slate-50 transition"
        >
          Keep as Standalone Entries
        </button>
        <button
          type="button"
          onclick={() => (pendingDeleteCard = null)}
          class="w-full px-3.5 py-2 text-sm rounded-lg text-slate-600 hover:bg-slate-100 transition"
        >
          Cancel
        </button>
      </div>
    </div>
  </div>
{/if}
