<script lang="ts">
  import { useCanvas } from "../canvas/canvasContext";

  const canvas = useCanvas();

  let selectionLabel = $derived(
    canvas.selectedCardId
      ? "Card selected"
      : canvas.selectedGroupId
        ? "Group selected"
        : null,
  );

  let deleteTitle = $derived(
    canvas.selectedGroupId
      ? "Delete selected group (⌫)"
      : canvas.selectedCardId
        ? "Delete selected card (⌫)"
        : "Select a card or group to delete",
  );
</script>

<div
  class="min-h-11 px-4 py-1.5 border-b border-[var(--border-subtle,#e5e2dc)] bg-[var(--surface-toolbar,#f7f5f0)] flex items-center justify-between gap-2 shrink-0 z-10 overflow-x-auto"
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

  <div class="flex items-center gap-2 shrink-0">
    {#if selectionLabel}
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
</div>
