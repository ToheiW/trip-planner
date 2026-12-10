<script lang="ts">
  import { useCanvas } from "../canvas/canvasContext";
  import { useVault } from "../state/vaultContext";

  const canvas = useCanvas();
  const vault = useVault();

  let dialogEl = $state<HTMLElement | null>(null);
  let cancelBtnEl = $state<HTMLButtonElement | null>(null);
  let pendingAction = $state<"detach_entries" | "delete_entries" | null>(null);

  let scheduleInfo = $derived(
    canvas.pendingDeleteCard
      ? (vault.cardScheduleMap.get(canvas.pendingDeleteCard.id) ?? null)
      : null,
  );

  let cardLabel = $derived(
    canvas.pendingDeleteCard?.title ??
      canvas.pendingDeleteCard?.sourceUrl ??
      "This Card",
  );

  $effect(() => {
    if (!canvas.pendingDeleteCard) return;
    const previouslyFocused = document.activeElement as HTMLElement | null;
    window.addEventListener("keydown", handleWindowKeyDown, true);
    queueMicrotask(() => {
      if (cancelBtnEl?.isConnected) {
        cancelBtnEl.focus();
      } else {
        dialogEl?.focus();
      }
    });
    return () => {
      window.removeEventListener("keydown", handleWindowKeyDown, true);
      if (previouslyFocused?.isConnected) {
        previouslyFocused.focus();
      }
    };
  });

  async function handleConfirm(mode: "detach_entries" | "delete_entries") {
    if (!canvas.pendingDeleteCard || pendingAction !== null) return;
    pendingAction = mode;
    try {
      await canvas.confirmDeleteCard(canvas.pendingDeleteCard.id, mode);
    } finally {
      pendingAction = null;
    }
  }

  function handleWindowKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && pendingAction !== null) {
      event.preventDefault();
      event.stopImmediatePropagation();
      return;
    }

    if (event.key === "Tab" && dialogEl) {
      const focusables = Array.from(
        dialogEl.querySelectorAll<HTMLElement>(
          'button:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])',
        ),
      );
      if (focusables.length === 0) {
        event.preventDefault();
        dialogEl.focus();
        return;
      }

      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement as HTMLElement | null;

      if (event.shiftKey) {
        if (active === first || active === dialogEl || !dialogEl.contains(active)) {
          event.preventDefault();
          last.focus();
        }
      } else if (active === last || !dialogEl.contains(active)) {
        event.preventDefault();
        first.focus();
      }
      return;
    }

    if (
      event.key !== "Escape" &&
      !(event.target instanceof Node && dialogEl?.contains(event.target))
    ) {
      event.stopImmediatePropagation();
      if (
        event.code === "Space" ||
        event.key === " " ||
        event.key === "Backspace" ||
        event.key === "Delete"
      ) {
        event.preventDefault();
      }
    }
  }
</script>

{#if canvas.pendingDeleteCard}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    bind:this={dialogEl}
    class="modal-backdrop fixed inset-0 z-50 bg-[var(--scrim-modal,rgba(28,25,23,0.42))] backdrop-blur-[2px] flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="delete-scheduled-card-heading"
    aria-describedby="delete-scheduled-card-desc"
    tabindex="-1"
    onkeydown={(e) => {
      if (e.key !== "Escape") e.stopPropagation();
    }}
    onclick={(e) => {
      if (e.target === e.currentTarget && pendingAction === null) {
        canvas.cancelPendingDelete();
      }
    }}
  >
    <div
      class="modal-panel w-full max-w-md rounded-2xl bg-[var(--surface-elevated,#ffffff)] shadow-[var(--shadow-modal,0_20px_50px_rgba(28,25,23,0.18))] border border-[var(--border-subtle,#e5e2dc)] p-5 space-y-4"
    >
      <div class="flex items-start justify-between gap-3">
        <div class="flex items-center gap-3 min-w-0">
          <div
            class="w-9 h-9 rounded-full bg-[var(--warning-soft,#fffbeb)] border border-[var(--warning-border,#fde68a)] text-[var(--warning-ink,#b45309)] flex items-center justify-center shrink-0"
            aria-hidden="true"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
              class="w-4 h-4"
            >
              <path d="M8 2.25L14 13H2L8 2.25z" />
              <path d="M8 6.25v3M8 11.25h.01" />
            </svg>
          </div>
          <h2
            id="delete-scheduled-card-heading"
            class="text-base font-semibold text-[var(--text-primary,#1c1917)] leading-snug"
          >
            Delete Scheduled Card
          </h2>
        </div>

        <button
          type="button"
          aria-label="Close dialog"
          disabled={pendingAction !== null}
          onclick={() => canvas.cancelPendingDelete()}
          class="w-8 h-8 rounded-lg text-[var(--text-muted,#78716c)] hover:text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)] inline-flex items-center justify-center shrink-0 disabled:opacity-40 disabled:pointer-events-none transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
        >
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.75"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-3.5 h-3.5"
          >
            <path d="M4 4l8 8M12 4l-8 8" />
          </svg>
        </button>
      </div>

      <div
        class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[var(--warning-soft,#fffbeb)] border border-[var(--warning-border,#fde68a)] text-xs font-medium text-[var(--warning-ink,#92400e)]"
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
          <rect x="2.25" y="3.25" width="11.5" height="10.5" rx="1.75" />
          <path d="M5.25 1.75v2.5M10.75 1.75v2.5M2.25 6.75h11.5" />
        </svg>
        <span>
          {#if scheduleInfo}
            {scheduleInfo.entryCount}
            {scheduleInfo.entryCount === 1 ? "schedule entry" : "schedule entries"}{scheduleInfo.badge
              ? ` · ${scheduleInfo.badge}`
              : ""}
          {:else}
            Linked to schedule entries
          {/if}
        </span>
      </div>

      <p
        id="delete-scheduled-card-desc"
        class="text-sm text-[var(--text-secondary,#57534e)] leading-relaxed min-w-0"
      >
        Removing
        <span class="font-medium text-[var(--text-primary,#1c1917)] break-words [overflow-wrap:anywhere]"
          >"{cardLabel}"</span
        >
        from the canvas affects its linked schedule entries. Choose how to handle them:
      </p>

      <div class="flex flex-col gap-2.5 pt-0.5">
        <button
          type="button"
          aria-label="Keep as Standalone Entries"
          aria-describedby="keep-entries-help"
          disabled={pendingAction !== null}
          onclick={() => void handleConfirm("detach_entries")}
          class="w-full text-left px-3.5 py-2.5 rounded-xl border border-[var(--border-control,#d6d2c9)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)] hover:border-[var(--border-strong,#c4bfb4)] disabled:opacity-50 disabled:pointer-events-none transition-[background-color,border-color,color,transform] duration-150 motion-safe:active:scale-[0.99] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
        >
          <span class="block text-sm font-medium">
            {pendingAction === "detach_entries"
              ? "Keeping entries…"
              : "Keep as Standalone Entries"}
          </span>
          <span
            id="keep-entries-help"
            class="block mt-0.5 text-xs font-normal text-[var(--text-secondary,#57534e)]"
          >
            Deletes card from canvas; keeps entries on your schedule.
          </span>
        </button>

        <button
          type="button"
          aria-label="Delete Schedule Entries"
          aria-describedby="delete-entries-help"
          disabled={pendingAction !== null}
          onclick={() => void handleConfirm("delete_entries")}
          class="group w-full text-left px-3.5 py-2.5 rounded-xl border border-[var(--danger-border,#fecaca)] bg-[var(--danger-soft,#fef2f2)] text-[var(--danger-ink,#b91c1c)] hover:bg-[var(--danger,#dc2626)] hover:text-white hover:border-[var(--danger,#dc2626)] disabled:opacity-50 disabled:pointer-events-none transition-[background-color,border-color,color,transform] duration-150 motion-safe:active:scale-[0.99] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--danger,#dc2626)] focus-visible:ring-offset-1"
        >
          <span class="block text-sm font-medium">
            {pendingAction === "delete_entries"
              ? "Deleting…"
              : "Delete Schedule Entries"}
          </span>
          <span
            id="delete-entries-help"
            class="block mt-0.5 text-xs font-normal text-[var(--danger-ink,#991b1b)]/90 group-hover:text-red-50"
          >
            Deletes card from canvas and permanently removes linked entries.
          </span>
        </button>
      </div>

      <div class="border-t border-[var(--border-subtle,#e5e2dc)] pt-3 flex justify-end">
        <button
          bind:this={cancelBtnEl}
          type="button"
          disabled={pendingAction !== null}
          onclick={() => canvas.cancelPendingDelete()}
          class="h-8 px-3.5 rounded-lg text-xs font-medium text-[var(--text-secondary,#57534e)] hover:text-[var(--text-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece5)] disabled:opacity-50 disabled:pointer-events-none transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1"
        >
          Cancel
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  @media (prefers-reduced-motion: no-preference) {
    .modal-backdrop {
      animation: modal-fade-in 160ms cubic-bezier(0.16, 1, 0.3, 1);
    }

    .modal-panel {
      animation: modal-panel-in 160ms cubic-bezier(0.16, 1, 0.3, 1);
    }

    @keyframes modal-fade-in {
      from {
        opacity: 0;
      }
      to {
        opacity: 1;
      }
    }

    @keyframes modal-panel-in {
      from {
        opacity: 0;
        transform: scale(0.985);
      }
      to {
        opacity: 1;
        transform: scale(1);
      }
    }
  }
</style>
