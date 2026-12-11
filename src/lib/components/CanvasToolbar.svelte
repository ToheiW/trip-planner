<script lang="ts">
  import { useCanvas } from "../canvas/canvasContext";
  import { getCategoryColorStyle } from "../domain/categories";
  import { TRAVEL_MODES, TRAVEL_MODE_LABELS } from "../domain/location";
  import type { TravelMode } from "../domain/types";
  import { useVault } from "../state/vaultContext";
  import CategoryManagerPopover from "./CategoryManagerPopover.svelte";
  import TravelModeIcon from "./TravelModeIcon.svelte";

  const canvas = useCanvas();
  const vault = useVault();

  let managerOpen = $state(false);
  let savingTravelMode = $state(false);
  let categoriesTriggerEl = $state<HTMLButtonElement | null>(null);

  let selectedCard = $derived(
    canvas.selectedCardId
      ? vault.cards.find((card) => card.id === canvas.selectedCardId) ?? null
      : null,
  );

  let anchorLabel = $derived(
    selectedCard?.location
      ? selectedCard.title?.trim() || selectedCard.location.name
      : null,
  );

  let selectionLabel = $derived(
    canvas.selectedCardId
      ? "Card selected"
      : canvas.selectedGroupId
        ? "Group selected"
        : null,
  );

  async function handleTravelModeChange(mode: TravelMode) {
    if (!vault.activeTrip || savingTravelMode || vault.defaultTravelMode === mode) {
      return;
    }
    savingTravelMode = true;
    try {
      await vault.setTripDefaultTravelMode(mode);
    } catch (err) {
      vault.reportError(err);
    } finally {
      savingTravelMode = false;
    }
  }

  let deleteTitle = $derived(
    canvas.selectedGroupId
      ? "Delete selected group (⌫)"
      : canvas.selectedCardId
        ? "Delete selected card (⌫)"
        : "Select a card or group to delete",
  );

  let categoryCounts = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const card of vault.cards) {
      if (card.categoryId) {
        counts.set(card.categoryId, (counts.get(card.categoryId) ?? 0) + 1);
      }
    }
    return counts;
  });

  let uncategorizedCount = $derived(
    vault.cards.filter((card) => card.categoryId === null).length,
  );

  $effect(() => {
    void vault.activeTripId;
    managerOpen = false;
  });

  $effect(() => {
    if (
      vault.activeCanvasCategoryFilter === "uncategorized" &&
      uncategorizedCount === 0
    ) {
      vault.setCanvasCategoryFilter(null);
    }
  });

  function toggleCategoryFilter(target: string | "uncategorized") {
    vault.setCanvasCategoryFilter(
      vault.activeCanvasCategoryFilter === target ? null : target,
    );
  }

  const chipBaseClass =
    "h-7 px-2.5 rounded-full text-[11px] font-medium inline-flex items-center gap-1.5 whitespace-nowrap shrink-0 border transition-[background-color,border-color,color,transform] duration-150 ease-[var(--ease-out-expo)] motion-safe:active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1";
</script>

<div
  class="min-h-11 px-4 py-1.5 border-b border-[var(--border-subtle,#e5e2dc)] bg-[var(--surface-toolbar,#f9f7f2)] flex items-center justify-between gap-2.5 shrink-0 relative z-20"
  role="toolbar"
  aria-label="Canvas Toolbar"
>
  <div class="flex items-center gap-2 shrink-0">
    <button
      type="button"
      aria-label="+ Add Card"
      onclick={() => void canvas.addBlankCard()}
      class="h-8 px-3 rounded-lg text-xs font-medium inline-flex items-center justify-center gap-1.5 whitespace-nowrap shrink-0 bg-[var(--accent-primary,#0f766e)] text-white hover:bg-[var(--accent-primary-hover,#115e59)] shadow-[var(--shadow-xs,0_1px_2px_rgba(28,25,23,0.08))] transition-[background-color,border-color,color,transform] duration-150 motion-safe:active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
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
      <span>Add Card</span>
    </button>

    <button
      type="button"
      aria-label="+ Add Group"
      onclick={() => void canvas.addGroup()}
      class="h-8 px-3 rounded-lg text-xs font-medium inline-flex items-center justify-center gap-1.5 whitespace-nowrap shrink-0 border border-[var(--border-control,#d6d2c9)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)] transition-[background-color,border-color,color,transform] duration-150 motion-safe:active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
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
        <rect x="2.25" y="2.75" width="11.5" height="10.5" rx="2" stroke-dasharray="2.5 2" />
        <path d="M8 5.75v4.5M5.75 8h4.5" />
      </svg>
      <span>Add Group</span>
    </button>

    <button
      type="button"
      onclick={() => void canvas.importImages()}
      class="h-8 px-3 rounded-lg text-xs font-medium inline-flex items-center justify-center gap-1.5 whitespace-nowrap shrink-0 border border-[var(--border-control,#d6d2c9)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)] transition-[background-color,border-color,color,transform] duration-150 motion-safe:active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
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
      <span>Import Images</span>
    </button>
  </div>

  <div class="w-px h-5 bg-[var(--border-subtle,#e5e2dc)] shrink-0" aria-hidden="true"></div>

  <div
    role="group"
    aria-label="Filter by category"
    class="min-w-0 flex-1 overflow-x-auto flex items-center gap-1.5 py-0.5"
  >
    <button
      type="button"
      aria-pressed={vault.activeCanvasCategoryFilter === null}
      onclick={() => vault.setCanvasCategoryFilter(null)}
      class="{chipBaseClass} {vault.activeCanvasCategoryFilter === null
        ? 'bg-[var(--accent-soft,#e6f4f1)] border-[var(--accent-border,#99d5cb)] text-[var(--accent-ink,#115e59)]'
        : 'bg-[var(--surface-elevated,#ffffff)] border-[var(--border-control,#d6d0c5)] text-[var(--ink-secondary,#524d47)] hover:bg-[var(--surface-hover,#efece4)] hover:text-[var(--ink-primary,#1c1917)]'}"
    >
      <span>All</span>
      {#if vault.cards.length > 0}
        <span class="tabular-nums opacity-75">{vault.cards.length}</span>
      {/if}
    </button>

    {#each vault.categories as cat (cat.id)}
      {@const style = getCategoryColorStyle(cat.color)}
      {@const isActive = vault.activeCanvasCategoryFilter === cat.id}
      {@const count = categoryCounts.get(cat.id) ?? 0}
      <button
        type="button"
        aria-pressed={isActive}
        onclick={() => toggleCategoryFilter(cat.id)}
        class="{chipBaseClass} {isActive
          ? style.activeChipClass
          : 'bg-[var(--surface-elevated,#ffffff)] border-[var(--border-control,#d6d0c5)] text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece4)]'}"
      >
        <span class="w-1.5 h-1.5 rounded-full shrink-0 {style.dotClass}" aria-hidden="true"></span>
        <span>{cat.name}</span>
        <span class="tabular-nums opacity-70">{count}</span>
      </button>
    {/each}

    {#if uncategorizedCount > 0}
      {@const isUncatActive = vault.activeCanvasCategoryFilter === "uncategorized"}
      <button
        type="button"
        aria-pressed={isUncatActive}
        onclick={() => toggleCategoryFilter("uncategorized")}
        class="{chipBaseClass} {isUncatActive
          ? 'bg-stone-200/90 border-stone-400 text-stone-950'
          : 'bg-[var(--surface-elevated,#ffffff)] border-[var(--border-control,#d6d0c5)] text-[var(--ink-secondary,#524d47)] hover:bg-[var(--surface-hover,#efece4)] hover:text-[var(--ink-primary,#1c1917)]'}"
      >
        <span class="w-1.5 h-1.5 rounded-full shrink-0 bg-stone-400" aria-hidden="true"></span>
        <span>Uncategorized</span>
        <span class="tabular-nums opacity-75">{uncategorizedCount}</span>
      </button>
    {/if}
  </div>

  <div class="flex items-center gap-2 shrink-0">
    <div
      role="group"
      aria-label="Travel mode"
      class="inline-flex items-center gap-0.5 p-0.5 h-8 rounded-lg bg-[var(--surface-hover,#efece4)] border border-[var(--border-subtle,#e7e3da)] shrink-0"
    >
      {#each TRAVEL_MODES as mode (mode)}
        {@const isActive = vault.defaultTravelMode === mode}
        <button
          type="button"
          aria-pressed={isActive}
          aria-label={TRAVEL_MODE_LABELS[mode]}
          title={`Travel mode: ${TRAVEL_MODE_LABELS[mode]}`}
          disabled={!vault.activeTrip || savingTravelMode}
          onclick={() => void handleTravelModeChange(mode)}
          class="h-7 px-2 rounded-md text-[11px] font-medium inline-flex items-center gap-1 whitespace-nowrap border transition-[background-color,border-color,color,transform] duration-150 ease-[var(--ease-out-expo)] motion-safe:active:scale-[0.98] disabled:opacity-55 disabled:pointer-events-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1 {isActive
            ? 'bg-[var(--accent-soft,#e6f4f1)] border-[var(--accent-border,#99d5cb)] text-[var(--accent-ink,#115e59)] font-semibold'
            : 'border-transparent text-[var(--ink-secondary,#524d47)] hover:text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-elevated,#ffffff)]/60'}"
        >
          <TravelModeIcon kind={mode} size={13} class="shrink-0" />
          <span class="hidden @[860px]:inline">{TRAVEL_MODE_LABELS[mode]}</span>
        </button>
      {/each}
    </div>

    <button
      bind:this={categoriesTriggerEl}
      type="button"
      aria-expanded={managerOpen}
      aria-haspopup="dialog"
      onclick={() => { managerOpen = !managerOpen; }}
      class="h-8 px-2.5 rounded-lg text-xs font-medium inline-flex items-center justify-center gap-1.5 whitespace-nowrap shrink-0 border transition-[background-color,border-color,color,transform] duration-150 motion-safe:active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1 {managerOpen
        ? 'bg-[var(--accent-soft,#e6f4f1)] border-[var(--accent-border,#99d5cb)] text-[var(--accent-ink,#115e59)]'
        : 'border-[var(--border-control,#d6d2c9)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)]'}"
    >
      <svg
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
        class="w-3.5 h-3.5 shrink-0 {managerOpen ? 'text-[var(--accent-ink,#115e59)]' : 'text-[var(--text-secondary,#57534e)]'}"
      >
        <path d="M2.5 8.2V3.5a1 1 0 0 1 1-1h4.7a1 1 0 0 1 .7.3l4.6 4.6a1 1 0 0 1 0 1.4l-4.2 4.2a1 1 0 0 1-1.4 0L2.8 8.9a1 1 0 0 1-.3-.7z" />
        <circle cx="5.75" cy="5.75" r="0.85" fill="currentColor" stroke="none" />
      </svg>
      <span>Categories</span>
    </button>

    {#if anchorLabel}
      <span
        data-testid="canvas-anchor-chip"
        title={`Distances from ${anchorLabel}`}
        class="inline-flex items-center gap-1 h-7 px-2.5 max-w-[180px] text-[11px] font-medium rounded-full bg-[var(--accent-soft,#e6f4f1)] text-[var(--accent-ink,#115e59)] border border-[var(--accent-border,#99d5cb)] whitespace-nowrap"
      >
        <TravelModeIcon kind="pin" size={12} class="shrink-0" />
        <span class="truncate">From {anchorLabel}</span>
      </span>
    {:else if selectionLabel}
      <span
        class="px-2 py-0.5 text-[11px] font-medium rounded-md bg-[var(--surface-canvas,#f4f2ec)] text-[var(--text-secondary,#57534e)] border border-[var(--border-subtle,#e5e2dc)] whitespace-nowrap"
      >
        {selectionLabel}
      </span>
    {/if}

    <button
      type="button"
      aria-label="Delete"
      title={deleteTitle}
      disabled={!canvas.hasSelection}
      onclick={() => void canvas.deleteSelected()}
      class="h-8 px-3 rounded-lg text-xs font-medium inline-flex items-center justify-center gap-1.5 whitespace-nowrap shrink-0 border border-[var(--danger-border,#fecaca)] text-[var(--danger-ink,#991b1b)] bg-[var(--surface-elevated,#ffffff)] hover:bg-[var(--danger-soft,#fef2f2)] hover:border-[var(--danger)] disabled:border-[var(--border-subtle,#e5e2dc)] disabled:text-[var(--text-muted,#78716c)] disabled:bg-transparent disabled:opacity-55 disabled:pointer-events-none transition-[background-color,border-color,color,transform] duration-150 motion-safe:active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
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
        <path d="M3 4.5h10M6 4.5V3.25a.75.75 0 0 1 .75-.75h2.5a.75.75 0 0 1 .75.75V4.5M4.5 4.5l.55 8a1 1 0 0 0 1 .95h3.9a1 1 0 0 0 1-.95l.55-8" />
      </svg>
      <span>Delete</span>
    </button>
  </div>

  <CategoryManagerPopover
    open={managerOpen}
    anchorEl={categoriesTriggerEl}
    {categoryCounts}
    onClose={() => { managerOpen = false; }}
  />
</div>
