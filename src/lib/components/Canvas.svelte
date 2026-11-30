<script lang="ts">
  import { onMount } from "svelte";
  import { CanvasController } from "../canvas/CanvasController.svelte";
  import { setCanvasContext } from "../canvas/canvasContext";
  import { createDomCanvasGeometry } from "../canvas/geometry";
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
      controller.handleWindowBlur();
    };

    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("keyup", handleKeyUp);
    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    window.addEventListener("pointercancel", handlePointerCancel);
    window.addEventListener("blur", handleWindowBlur);
    const unlistenDrop = vault.onNativeFileDrop((paths, position) => {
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
      controller.dispose();
    };
  });
</script>

<div class="flex-1 flex flex-col min-h-0 relative">
  <CanvasToolbar />

  <section
    bind:this={canvasSurfaceEl}
    data-testid="canvas-surface"
    aria-label="Canvas"
    onwheel={(e) => controller.handleCanvasWheel(e)}
    onpointerdown={(e) => controller.handleCanvasPointerDown(e)}
    ondragover={(e) => e.preventDefault()}
    ondrop={(e) => void controller.handleCanvasDrop(e)}
    class="flex-1 relative overflow-hidden bg-slate-50 select-none {controller.isPanning
      ? 'cursor-grabbing **:cursor-grabbing!'
      : controller.spacePanActive
        ? 'cursor-grab **:cursor-grab!'
        : ''}"
    style="background-image: radial-gradient(#cbd5e1 1px, transparent 1px); background-size: {20 * controller.zoom}px {20 * controller.zoom}px; background-position: {controller.panX}px {controller.panY}px;"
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

  <CanvasLightbox />
</div>

<DeleteScheduledCardModal />
