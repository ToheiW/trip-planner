<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import type { Location } from "../domain/types";
  import { useCanvas } from "../canvas/canvasContext";
  import { useVault } from "../state/vaultContext";
  import LocationSearchInput from "./LocationSearchInput.svelte";

  interface Props {
    open: boolean;
    cardId: string;
    location: Location | null;
    anchorEl: HTMLElement | null;
    onClose: (restoreFocus?: boolean) => void;
  }

  let { open, cardId, location, anchorEl, onClose }: Props = $props();

  const vault = useVault();
  const canvas = useCanvas();

  let popoverEl = $state<HTMLDivElement | null>(null);
  let pos = $state({ top: 80, left: 80, width: 300 });
  let submitting = $state(false);
  let errorMessage = $state<string | null>(null);

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  function updatePosition() {
    if (typeof window === "undefined") return;
    const width = 300;
    const maxHeight = 340;
    const margin = 12;
    const rect = anchorEl?.getBoundingClientRect();
    if (!rect || (rect.width === 0 && rect.height === 0)) {
      pos = { top: 80, left: 80, width };
      return;
    }
    const left = Math.max(
      margin,
      Math.min(rect.left, window.innerWidth - width - margin),
    );
    const fitsBelow = rect.bottom + 6 + maxHeight <= window.innerHeight - margin;
    const top = fitsBelow
      ? rect.bottom + 6
      : Math.max(margin, rect.top - maxHeight - 6);
    pos = {
      top: Math.round(top),
      left: Math.round(left),
      width,
    };
  }

  $effect(() => {
    const scope = `card-location-${cardId}`;
    const isOpen = open;
    untrack(() => vault.setInlineEditing(scope, isOpen));
    return () => {
      untrack(() => vault.setInlineEditing(scope, false));
    };
  });

  onDestroy(() => {
    untrack(() => vault.setInlineEditing(`card-location-${cardId}`, false));
  });

  $effect(() => {
    if (!open) {
      errorMessage = null;
      return;
    }
    void canvas.panX;
    void canvas.panY;
    void canvas.zoom;
    updatePosition();

    const handleOutsidePointerDown = (e: PointerEvent) => {
      if (e.button === 1 || canvas.spacePanActive) return;
      if (
        e.target instanceof Node &&
        !popoverEl?.contains(e.target) &&
        !anchorEl?.contains(e.target)
      ) {
        onClose(false);
      }
    };
    const handleWindowKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (
        e.target instanceof HTMLElement &&
        e.target.getAttribute("role") === "combobox" &&
        e.target.getAttribute("aria-expanded") === "true"
      ) {
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();
      onClose(true);
    };
    const handleReposition = () => updatePosition();

    window.addEventListener("pointerdown", handleOutsidePointerDown, true);
    window.addEventListener("keydown", handleWindowKeyDown, true);
    window.addEventListener("resize", handleReposition);
    window.addEventListener("scroll", handleReposition, true);
    return () => {
      window.removeEventListener("pointerdown", handleOutsidePointerDown, true);
      window.removeEventListener("keydown", handleWindowKeyDown, true);
      window.removeEventListener("resize", handleReposition);
      window.removeEventListener("scroll", handleReposition, true);
    };
  });

  async function handleLocationChange(nextLocation: Location | null) {
    if (submitting) return;
    submitting = true;
    errorMessage = null;
    try {
      await vault.updateCardLocation(cardId, nextLocation, {
        autoFillTitle: true,
      });
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      submitting = false;
    }
  }

  function handlePopoverKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onClose(true);
      return;
    }
    if (e.key === "Backspace" || e.key === "Delete") {
      e.stopPropagation();
    }
    if (
      (e.code === "Space" || e.key === " ") &&
      e.target instanceof HTMLElement &&
      e.target.closest("button, input")
    ) {
      e.stopPropagation();
    }
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    use:portal
    bind:this={popoverEl}
    role="dialog"
    aria-label="Edit location"
    tabindex="-1"
    onkeydown={handlePopoverKeyDown}
    onpointerdown={(e) => {
      if (e.button === 1 || (canvas.spacePanActive && e.button === 0)) return;
      e.stopPropagation();
    }}
    style="top: {pos.top}px; left: {pos.left}px; width: {pos.width}px;"
    class="fixed z-50 p-3 rounded-xl bg-[var(--surface-elevated,#ffffff)] border border-[var(--border-hairline,rgba(28,25,23,0.12))] shadow-[var(--shadow-popover,0_12px_32px_rgba(28,25,23,0.14),0_2px_6px_rgba(28,25,23,0.06))] cursor-default focus:outline-none space-y-2"
  >
    <div class="flex items-center justify-between gap-2">
      <span class="text-xs font-semibold text-[var(--ink-primary,#1c1917)]">
        Location
      </span>
      <button
        type="button"
        aria-label="Close location popover"
        onclick={(e) => {
          e.stopPropagation();
          onClose(true);
        }}
        class="tp-btn tp-btn-ghost w-6 h-6 p-0 -mr-1 text-[var(--ink-muted,#6b655e)] hover:text-[var(--ink-primary,#1c1917)]"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          aria-hidden="true"
          class="w-3.5 h-3.5"
        >
          <path d="M4 4l8 8M12 4l-8 8" />
        </svg>
      </button>
    </div>

    {#if errorMessage}
      <p
        role="alert"
        class="text-xs text-[var(--danger-ink,#991b1b)] bg-[var(--danger-soft,#fef2f2)] border border-[var(--danger-border,#fecaca)] rounded-md px-2 py-1.5"
      >
        {errorMessage}
      </p>
    {/if}

    <LocationSearchInput
      value={location}
      onChange={(next) => void handleLocationChange(next)}
      onShowOnMap={location
        ? () => {
            onClose(false);
            vault.jumpToMapMarker(`card:${cardId}`);
          }
        : undefined}
      disabled={submitting}
      autofocus={true}
      compact={true}
      inputId="quick-location-search-{cardId}"
    />
  </div>
{/if}
