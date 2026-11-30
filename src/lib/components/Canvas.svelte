<script lang="ts">
  import { onMount } from "svelte";
  import type { Card } from "../domain/types";
  import { CanvasController } from "../canvas/CanvasController.svelte";
  import { isEditableTarget } from "../canvas/clipboard";
  import { createDomCanvasGeometry } from "../canvas/geometry";
  import { GROUP_COLORS } from "../canvas/groups";
  import CardItem from "./CardItem.svelte";
  import GroupContainer from "./GroupContainer.svelte";
  import { useVault } from "../state/vaultContext";
  import { setCanvasContext } from "../canvas/canvasContext";

  const vault = useVault();
  let trip = $derived(vault.activeTrip!);
  let cards = $derived(vault.cards);
  let groups = $derived(vault.groups);
  const onError = (message: string) => vault.reportError(message);

  let canvasSurfaceEl = $state<HTMLElement | null>(null);
  const geometry = createDomCanvasGeometry(() => canvasSurfaceEl);
  const controller = new CanvasController(vault, geometry);

  let rootCards = $derived(cards.filter((c) => c.groupId === null));
  let rootGroups = $derived(groups.filter((g) => g.parentGroupId === null));

  async function handleAddBlankCard() {
    const center = controller.getCenterWorld();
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
      controller.selectCard(created.id);
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleAddGroup() {
    const center = controller.getCenterWorld();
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
      controller.selectGroup(created.id);
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handlePasteFromClipboard() {
    try {
      const center = controller.getCenterWorld();
      const offset = (cards.length % 5) * 20;
      const created = await vault.pasteFromClipboard(controller.selectedCardId, {
        x: center.x + offset,
        y: center.y + offset,
      });
      if (!created) return;
      controller.selectCard(created.id);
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
      controller.selectCard(createdCards[createdCards.length - 1].id);
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleImportImagesFromToolbar() {
    try {
      const center = controller.getCenterWorld();
      const createdCards = await vault.pickAndImportImages(center);
      if (createdCards.length > 0) {
        controller.selectCard(createdCards[createdCards.length - 1].id);
      }
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleViewportDrop(event: DragEvent) {
    event.preventDefault();
    const files = Array.from(event.dataTransfer?.files ?? []);
    if (files.length === 0) return;
    const baseWorld = controller.clientToWorld(event.clientX, event.clientY);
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
        controller.selectCard(createdCards[createdCards.length - 1].id);
      }
    } catch (err) {
      onError(err instanceof Error ? err.message : String(err));
    }
  }

  onMount(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (controller.handleKeyDown(event)) return;
      if (
        isEditableTarget(document.activeElement) ||
        isEditableTarget(event.target)
      ) {
        return;
      }
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "v") {
        event.preventDefault();
        void handlePasteFromClipboard();
      }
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
      controller.handleWindowBlur();
    };

    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("keyup", handleKeyUp);
    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    window.addEventListener("pointercancel", handlePointerCancel);
    window.addEventListener("blur", handleWindowBlur);
    const unlistenDrop = vault.onNativeFileDrop((paths, position) => {
      const world = controller.clientToWorld(position.x, position.y);
      void importImageFilesAt(paths, world);
    });
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("keyup", handleKeyUp);
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
      window.removeEventListener("pointercancel", handlePointerCancel);
      window.removeEventListener("blur", handleWindowBlur);
      unlistenDrop();
      controller.dispose();
    };
  });

  setCanvasContext(controller);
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
        onclick={() => controller.zoomOut()}
        class="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
      >
        −
      </button>
      <span
        class="w-12 text-center text-xs font-medium text-slate-600 tabular-nums"
        data-testid="zoom-indicator"
      >
        {Math.round(controller.zoom * 100)}%
      </span>
      <button
        type="button"
        aria-label="Zoom In"
        onclick={() => controller.zoomIn()}
        class="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
      >
        +
      </button>
      <button
        type="button"
        onclick={() => controller.fitAll()}
        class="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
      >
        Fit All
      </button>
      <div class="w-px h-4 bg-slate-200 mx-1"></div>
      <button
        type="button"
        disabled={!controller.hasSelection}
        onclick={() => void controller.deleteSelected()}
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
    onwheel={(e) => controller.handleCanvasWheel(e)}
    onpointerdown={(e) => controller.handleCanvasPointerDown(e)}
    ondragover={(e) => e.preventDefault()}
    ondrop={handleViewportDrop}
    class="flex-1 relative overflow-hidden bg-slate-50 select-none {controller.isPanning
      ? 'cursor-grabbing'
      : controller.spacePanActive
        ? 'cursor-grab'
        : ''}"
    style="background-image: radial-gradient(#cbd5e1 1px, transparent 1px); background-size: {20 * controller.zoom}px {20 * controller.zoom}px; background-position: {controller.panX}px {controller.panY}px;"
  >
    <div
      data-testid="canvas-world"
      class="absolute top-0 left-0 will-change-transform"
      style="transform: translate3d({controller.panX}px, {controller.panY}px, 0) scale({controller.zoom}); transform-origin: 0 0;"
    >
      {#each rootGroups as group (group.id)}
        <GroupContainer {group} />
      {/each}

      {#each rootCards as card (card.id)}
        <CardItem {card} nested={false} />
      {/each}
    </div>
  </section>

  {#if controller.lightboxCard && controller.lightboxCard.imagePath}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Image Lightbox"
      tabindex="-1"
      onclick={(e) => {
        if (e.target === e.currentTarget) controller.closeLightbox();
      }}
      class="fixed inset-0 z-50 bg-slate-950/85 backdrop-blur-sm flex items-center justify-center p-6"
    >
      <div class="relative max-w-[90vw] max-h-[90vh] flex flex-col items-center">
        <button
          type="button"
          aria-label="Close lightbox"
          onclick={() => controller.closeLightbox()}
          class="absolute -top-3 -right-3 w-8 h-8 rounded-full bg-white text-slate-800 shadow-lg flex items-center justify-center text-sm font-bold hover:bg-slate-100 transition"
        >
          ✕
        </button>
        <img
          src={vault.resolveImageSrc(controller.lightboxCard.imagePath)}
          alt={controller.lightboxCard.title ?? "Trip inspiration"}
          class="max-w-[90vw] max-h-[85vh] object-contain rounded-lg shadow-2xl"
        />
        {#if controller.lightboxCard.title}
          <p class="mt-3 text-sm font-medium text-white/90">{controller.lightboxCard.title}</p>
        {/if}
      </div>
    </div>
  {/if}
</div>

{#if controller.pendingDeleteCard}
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
        <span class="font-medium text-slate-900">"{controller.pendingDeleteCard.title ?? controller.pendingDeleteCard.sourceUrl ?? "This Card"}"</span>
        is linked to one or more Schedule Entries. Choose what to do with those entries:
      </p>
      <div class="flex flex-col gap-2 pt-1">
        <button
          type="button"
          onclick={() => controller.pendingDeleteCard && void controller.confirmDeleteCard(controller.pendingDeleteCard.id, "delete_entries")}
          class="w-full px-3.5 py-2 text-sm font-medium rounded-lg bg-red-600 text-white hover:bg-red-700 transition"
        >
          Delete Schedule Entries
        </button>
        <button
          type="button"
          onclick={() => controller.pendingDeleteCard && void controller.confirmDeleteCard(controller.pendingDeleteCard.id, "detach_entries")}
          class="w-full px-3.5 py-2 text-sm font-medium rounded-lg border border-slate-300 text-slate-800 bg-white hover:bg-slate-50 transition"
        >
          Keep as Standalone Entries
        </button>
        <button
          type="button"
          onclick={() => controller.cancelPendingDelete()}
          class="w-full px-3.5 py-2 text-sm font-medium rounded-lg text-slate-600 hover:bg-slate-100 transition"
        >
          Cancel
        </button>
      </div>
    </div>
  </div>
{/if}
