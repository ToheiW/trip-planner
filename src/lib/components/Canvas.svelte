<script lang="ts">
  import { onMount } from "svelte";
  import type {
    Card,
    CreateLinkedEntryInput,
    DeleteCardMode,
    Group,
    ScheduleDay,
    Trip,
  } from "../domain/types";
  import type { PlatformAdapter } from "../platform/adapter";
  import { isEditableTarget, parseClipboardContent } from "../canvas/clipboard";
  import {
    GROUP_COLORS,
    computeDropTargetIndex,
    findDropTargetGroupId,
    isGroupDescendant,
  } from "../canvas/groups";
  import CardItem from "./CardItem.svelte";
  import GroupContainer from "./GroupContainer.svelte";

  let {
    trip,
    adapter,
    days,
    onCreateLinkedEntry,
    onBadgeClick,
    onScheduleChanged,
    onStartScheduleDrag,
    onTripUpdated,
    onError,
  }: {
    trip: Trip;
    adapter: PlatformAdapter;
    days: ScheduleDay[];
    onCreateLinkedEntry: (input: CreateLinkedEntryInput) => Promise<void>;
    onBadgeClick: (dayId: string, entryId: string | null) => void;
    onScheduleChanged?: () => Promise<void>;
    onStartScheduleDrag: (card: Card, clientX: number, clientY: number) => void;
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

  let schedulePopoverCardId = $state<string | null>(null);
  let schedulePopoverSectionId = $state("");
  let schedulePopoverNote = $state("");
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
    const center = getCanvasCenterWorld();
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
      await onScheduleChanged?.();
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  function openSchedulePopover(cardId: string) {
    schedulePopoverCardId = cardId;
    schedulePopoverSectionId = days[0]?.sections[0]?.id ?? "";
    schedulePopoverNote = "";
  }

  async function submitSchedulePopover(event: SubmitEvent, cardId: string) {
    event.preventDefault();
    if (!schedulePopoverSectionId) return;
    try {
      await onCreateLinkedEntry({
        sectionId: schedulePopoverSectionId,
        cardId,
        notes: schedulePopoverNote.trim() || null,
      });
      schedulePopoverCardId = null;
      schedulePopoverNote = "";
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
      const clipImg = await adapter.readClipboardImage();
      if (clipImg) {
        if (selectedCardId) {
          const updated = await adapter.attachImageBytesToCard({
            cardId: selectedCardId,
            bytes: clipImg.bytes,
            extension: clipImg.extension,
          });
          cards = cards.map((c) => (c.id === updated.id ? updated : c));
          return;
        }
        const center = getCanvasCenterWorld();
        const offset = (cards.length % 5) * 20;
        const created = await adapter.createCardFromImageBytes({
          tripId: trip.id,
          bytes: clipImg.bytes,
          extension: clipImg.extension,
          posX: center.x + offset,
          posY: center.y + offset,
        });
        cards = [...cards, created];
        selectedCardId = created.id;
        return;
      }

      const raw = await adapter.readClipboardText();
      const parsed = parseClipboardContent(raw);
      if (!parsed) return;

      if (parsed.kind === "url" && selectedCardId) {
        const selected = cards.find((c) => c.id === selectedCardId);
        if (selected) {
          const updated = await adapter.updateCard({
            id: selected.id,
            title: selected.title ?? parsed.defaultTitle,
            notes: selected.notes,
            sourceUrl: parsed.url,
          });
          cards = cards.map((c) => (c.id === updated.id ? updated : c));
          return;
        }
      }

      const center = getCanvasCenterWorld();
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
        const created = await adapter.createCardFromImageFile({
          tripId: trip.id,
          filePath: imagePaths[i],
          posX: baseWorld.x + offset,
          posY: baseWorld.y + offset,
        });
        createdCards.push(created);
      }
      cards = [...cards, ...createdCards];
      selectedCardId = createdCards[createdCards.length - 1].id;
      selectedGroupId = null;
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleImportImagesFromToolbar() {
    try {
      const paths = await adapter.pickImageFiles({ multiple: true });
      if (paths.length === 0) return;
      const center = getCanvasCenterWorld();
      await importImageFilesAt(paths, center);
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handlePickImageForCard(cardId: string) {
    try {
      const paths = await adapter.pickImageFiles({ multiple: false });
      if (paths.length === 0) return;
      const updated = await adapter.attachImageFileToCard({
        cardId,
        filePath: paths[0],
      });
      cards = cards.map((c) => (c.id === updated.id ? updated : c));
      await onScheduleChanged?.();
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
        const created = await adapter.createCardFromImageBytes({
          tripId: trip.id,
          bytes,
          extension: ext || "png",
          posX: baseWorld.x + offset,
          posY: baseWorld.y + offset,
        });
        createdCards.push(created);
      }
      if (createdCards.length > 0) {
        cards = [...cards, ...createdCards];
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
      await adapter.deleteCard(cardId, mode);
      cards = cards.filter((c) => c.id !== cardId);
      if (selectedCardId === cardId) selectedCardId = null;
      if (editingCardId === cardId) editingCardId = null;
      pendingDeleteCard = null;
      if (mode) {
        await onScheduleChanged?.();
      }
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
  }

  async function toggleCardImageFit(card: Card) {
    try {
      const nextFit = card.imageFit === "fill" ? "fit" : "fill";
      const updated = await adapter.updateCardImageFit({
        id: card.id,
        imageFit: nextFit,
      });
      cards = cards.map((c) => (c.id === updated.id ? updated : c));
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
        cards = cards.map((c) =>
          c.id === resizeState!.cardId
            ? { ...c, width: nextWidth, imageHeight: nextImageHeight }
            : c
        );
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
      if (resizeState) {
        const finishedResize = resizeState;
        resizeState = null;
        if (finishedResize.moved) {
          const resizedCard = cards.find((c) => c.id === finishedResize.cardId);
          if (resizedCard) {
            void adapter
              .updateCardSize({
                id: resizedCard.id,
                width: resizedCard.width,
                imageHeight: resizedCard.imageHeight,
              })
              .catch((err) => {
                onError(err instanceof Error ? err.message : String(err));
              });
          }
        }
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
      const hoveredTargetGroupId = dropTargetGroupId;
      const hoveredRejectedGroupId = dropRejectedGroupId;
      dragState = null;
      dropTargetGroupId = null;
      dropRejectedGroupId = null;

      if (!finished.moved) return;

      if (finished.kind === "card") {
        suppressNextImageClick = true;
      }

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
    const unlistenDrop = adapter.onNativeFileDrop?.((paths, position) => {
      const world = clientToWorld(position.x, position.y);
      void importImageFilesAt(paths, world);
    });
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
      unlistenDrop?.();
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
        <GroupContainer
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
          {days}
          tripStartDate={trip.startDate}
          {schedulePopoverCardId}
          {schedulePopoverSectionId}
          {schedulePopoverNote}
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
          resolveImageSrc={(path) => adapter.resolveImageSrc(path)}
          onPickImageCard={(cardId) => void handlePickImageForCard(cardId)}
          onOpenLightbox={handleOpenLightbox}
          onToggleImageFit={(card) => void toggleCardImageFit(card)}
          onResizeCardPointerDown={handleResizePointerDown}
          {onStartScheduleDrag}
          {onBadgeClick}
          onOpenSchedulePopover={openSchedulePopover}
          onCloseSchedulePopover={() => (schedulePopoverCardId = null)}
          onSchedulePopoverSectionChange={(v) => (schedulePopoverSectionId = v)}
          onSchedulePopoverNoteChange={(v) => (schedulePopoverNote = v)}
          onSubmitSchedulePopover={submitSchedulePopover}
        />
      {/each}

      {#each rootCards as card (card.id)}
        <CardItem
          {card}
          nested={false}
          selected={selectedCardId === card.id}
          editing={editingCardId === card.id}
          {editTitle}
          {editNotes}
          {editSourceUrl}
          {days}
          tripStartDate={trip.startDate}
          {schedulePopoverCardId}
          {schedulePopoverSectionId}
          {schedulePopoverNote}
          onEditTitleChange={(v) => (editTitle = v)}
          onEditNotesChange={(v) => (editNotes = v)}
          onEditSourceUrlChange={(v) => (editSourceUrl = v)}
          onPointerDown={handleCardPointerDown}
          onStartEdit={startEditingCard}
          onSaveEdit={saveEditingCard}
          onCancelEdit={cancelEditingCard}
          onOpenUrl={(url) => void adapter.openExternalUrl(url)}
          resolveImageSrc={(path) => adapter.resolveImageSrc(path)}
          onPickImage={(cardId) => void handlePickImageForCard(cardId)}
          onOpenLightbox={handleOpenLightbox}
          onToggleImageFit={(c) => void toggleCardImageFit(c)}
          onResizePointerDown={handleResizePointerDown}
          {onStartScheduleDrag}
          {onBadgeClick}
          onOpenSchedulePopover={openSchedulePopover}
          onCloseSchedulePopover={() => (schedulePopoverCardId = null)}
          onSchedulePopoverSectionChange={(v) => (schedulePopoverSectionId = v)}
          onSchedulePopoverNoteChange={(v) => (schedulePopoverNote = v)}
          onSubmitSchedulePopover={submitSchedulePopover}
        />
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
          src={adapter.resolveImageSrc(lightboxCard.imagePath)}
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
