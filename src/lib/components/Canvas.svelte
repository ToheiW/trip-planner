<script lang="ts">
  import { onMount } from "svelte";
  import type {
    Card,
    CreateLinkedEntryInput,
    DeleteCardMode,
    ScheduleDay,
    Trip,
  } from "../domain/types";
  import type { PlatformAdapter } from "../platform/adapter";
  import { isEditableTarget, parseClipboardContent } from "../canvas/clipboard";
  import { formatCardDayBadge, formatDayTabLabel } from "../domain/scheduleFormat";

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
  let selectedCardId = $state<string | null>(null);
  let editingCardId = $state<string | null>(null);
  let editTitle = $state("");
  let editNotes = $state("");
  let editSourceUrl = $state("");

  let schedulePopoverCardId = $state<string | null>(null);
  let schedulePopoverSectionId = $state("");
  let schedulePopoverNote = $state("");
  let pendingDeleteCard = $state<Card | null>(null);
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
      maxY = Math.max(maxY, c.posY + (c.imagePath ? c.imageHeight + 80 : 140));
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
      await onScheduleChanged?.();
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  function getCardScheduleSummary(cardId: string): {
    badge: string | null;
    firstDayId: string | null;
    firstEntryId: string | null;
  } {
    const dayIndices: number[] = [];
    let firstDayId: string | null = null;
    let firstEntryId: string | null = null;
    days.forEach((day, dayIdx) => {
      for (const section of day.sections) {
        for (const entry of section.entries) {
          if (entry.cardId === cardId) {
            dayIndices.push(dayIdx);
            if (!firstDayId) {
              firstDayId = day.id;
              firstEntryId = entry.id;
            }
          }
        }
      }
    });
    return {
      badge: formatCardDayBadge(dayIndices),
      firstDayId,
      firstEntryId,
    };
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
        const center = getViewportCenterWorld();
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

  function clientToWorld(clientX: number, clientY: number): { x: number; y: number } {
    const rect = viewportEl?.getBoundingClientRect();
    const vx = rect ? clientX - rect.left : clientX;
    const vy = rect ? clientY - rect.top : clientY;
    return {
      x: Math.round((vx - panX) / zoom),
      y: Math.round((vy - panY) / zoom),
    };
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
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleImportImagesFromToolbar() {
    try {
      const paths = await adapter.pickImageFiles({ multiple: true });
      if (paths.length === 0) return;
      const center = getViewportCenterWorld();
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

  async function handleDeleteSelectedCard() {
    if (!selectedCardId) return;
    const card = cards.find((c) => c.id === selectedCardId);
    if (!card) return;
    if (hasLinkedEntries(card.id)) {
      pendingDeleteCard = card;
      return;
    }
    await executeDeleteCard(card.id);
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
    suppressNextImageClick = false;
    dragState = {
      cardId: card.id,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origPosX: card.posX,
      origPosY: card.posY,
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
      if ((event.key === "Delete" || event.key === "Backspace") && selectedCardId) {
        event.preventDefault();
        void handleDeleteSelectedCard();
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
      dragState = null;
      if (finished.moved) {
        suppressNextImageClick = true;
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
              <div class="flex items-center justify-between gap-1.5 pt-1">
                <button
                  type="button"
                  onclick={() => handlePickImageForCard(card.id)}
                  class="px-2 py-1 text-[11px] font-medium rounded border border-slate-300 text-slate-700 hover:bg-slate-50"
                >
                  {card.imagePath ? "Replace Image" : "Attach Image"}
                </button>
                <div class="flex gap-1.5">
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
              </div>
            </form>
          {:else}
            {#if card.imagePath}
              <div
                class="relative mb-2 rounded-lg overflow-hidden bg-slate-100 group"
                style="height: {card.imageHeight}px;"
              >
                <button
                  type="button"
                  aria-label="Open image lightbox"
                  onclick={(e) => {
                    e.stopPropagation();
                    if (suppressNextImageClick) {
                      suppressNextImageClick = false;
                      return;
                    }
                    lightboxCardId = card.id;
                  }}
                  class="block w-full h-full p-0 border-0 bg-transparent cursor-zoom-in"
                >
                  <img
                    src={adapter.resolveImageSrc(card.imagePath)}
                    alt={card.title ?? "Trip inspiration"}
                    class="w-full h-full {card.imageFit === 'fit' ? 'object-contain' : 'object-cover'}"
                    draggable="false"
                  />
                </button>
                <button
                  type="button"
                  aria-label="Toggle image fit"
                  onclick={(e) => {
                    e.stopPropagation();
                    void toggleCardImageFit(card);
                  }}
                  class="absolute top-1.5 right-1.5 px-1.5 py-0.5 text-[10px] font-medium rounded bg-slate-900/70 text-white hover:bg-slate-900 transition"
                >
                  {card.imageFit === "fit" ? "Fit" : "Fill"}
                </button>
              </div>
            {/if}
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0 flex-1">
                {#if card.title}
                  <h3 class="text-sm font-semibold text-slate-900 break-words">{card.title}</h3>
                {/if}
              </div>
              <div class="flex items-center gap-1 shrink-0">
                <button
                  type="button"
                  data-testid="schedule-grip"
                  aria-label={`Drag ${card.title ?? card.sourceUrl ?? "card"} to schedule`}
                  title="Drag to Schedule"
                  onpointerdown={(e) => {
                    if (e.button !== 0) return;
                    e.stopPropagation();
                    onStartScheduleDrag(card, e.clientX, e.clientY);
                  }}
                  class="px-1.5 py-0.5 text-[11px] font-medium rounded text-slate-400 hover:text-blue-700 hover:bg-blue-50 cursor-grab active:cursor-grabbing transition"
                >
                  ⋮⋮
                </button>
                <button
                  type="button"
                  aria-label="Edit card"
                  onclick={(e) => {
                    e.stopPropagation();
                    startEditingCard(card);
                  }}
                  class="px-1.5 py-0.5 text-[11px] font-medium rounded text-slate-500 hover:text-slate-800 hover:bg-slate-100 transition"
                >
                  Edit
                </button>
              </div>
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
            {#if !card.imagePath && !card.title && !card.notes && !card.sourceUrl}
              <p class="text-xs italic text-slate-400 mt-1">Empty Card — double-click to edit</p>
            {/if}

            {@const schedSummary = getCardScheduleSummary(card.id)}
            <div class="mt-2.5 pt-2 border-t border-slate-100 flex items-center justify-between gap-1.5 flex-wrap">
              {#if schedSummary.badge}
                <button
                  type="button"
                  aria-label={`Scheduled: ${schedSummary.badge}`}
                  onclick={(e) => {
                    e.stopPropagation();
                    if (schedSummary.firstDayId) {
                      onBadgeClick(schedSummary.firstDayId, schedSummary.firstEntryId);
                    }
                  }}
                  class="px-2 py-0.5 text-[11px] font-medium rounded-full bg-blue-50 text-blue-700 border border-blue-200 hover:bg-blue-100 transition"
                >
                  {schedSummary.badge}
                </button>
              {:else}
                <span></span>
              {/if}

              <button
                type="button"
                aria-label="Add to Schedule"
                onclick={(e) => {
                  e.stopPropagation();
                  openSchedulePopover(card.id);
                }}
                class="px-2 py-0.5 text-[11px] font-medium rounded-md border border-slate-200 text-slate-600 hover:text-blue-700 hover:border-blue-300 hover:bg-blue-50/60 transition"
              >
                Add to Schedule…
              </button>
            </div>

            {#if schedulePopoverCardId === card.id}
              <form
                onsubmit={(e) => void submitSchedulePopover(e, card.id)}
                onpointerdown={(e) => e.stopPropagation()}
                class="mt-2 p-2.5 rounded-lg border border-slate-200 bg-slate-50 space-y-2"
              >
                <div>
                  <label for="sched-target-{card.id}" class="block text-[11px] font-medium text-slate-700 mb-1">
                    Day &amp; Section
                  </label>
                  <select
                    id="sched-target-{card.id}"
                    aria-label="Schedule target"
                    bind:value={schedulePopoverSectionId}
                    class="w-full px-2 py-1 text-xs rounded border border-slate-300 bg-white focus:outline-none focus:ring-2 focus:ring-blue-500"
                  >
                    {#each days as day, dayIdx (day.id)}
                      {#each day.sections as sec (sec.id)}
                        <option value={sec.id}>
                          {formatDayTabLabel(dayIdx, trip.startDate)} · {sec.name}
                        </option>
                      {/each}
                    {/each}
                  </select>
                </div>
                <div>
                  <label for="sched-note-{card.id}" class="sr-only">Entry note</label>
                  <input
                    id="sched-note-{card.id}"
                    type="text"
                    aria-label="Entry note"
                    bind:value={schedulePopoverNote}
                    placeholder="Optional entry note…"
                    class="w-full px-2 py-1 text-xs rounded border border-slate-300 bg-white focus:outline-none focus:ring-2 focus:ring-blue-500"
                  />
                </div>
                <div class="flex justify-end gap-1.5">
                  <button
                    type="button"
                    onclick={() => (schedulePopoverCardId = null)}
                    class="px-2 py-1 text-[11px] rounded border border-slate-300 text-slate-600 hover:bg-white"
                  >
                    Cancel
                  </button>
                  <button
                    type="submit"
                    class="px-2.5 py-1 text-[11px] font-medium rounded bg-blue-600 text-white hover:bg-blue-700"
                  >
                    Add
                  </button>
                </div>
              </form>
            {/if}
          {/if}
          <div
            data-testid="card-resize-handle"
            role="separator"
            aria-label="Resize card"
            onpointerdown={(e) => handleResizePointerDown(e, card)}
            class="absolute bottom-1 right-1 w-3.5 h-3.5 cursor-nwse-resize rounded-sm flex items-end justify-end p-0.5 text-slate-300 hover:text-blue-500 transition"
            title="Drag to resize"
          >
            <svg viewBox="0 0 10 10" class="w-2.5 h-2.5 fill-current">
              <path d="M9 1v8H1L9 1z" />
            </svg>
          </div>
        </article>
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
