<script lang="ts">
  import { tick, untrack } from "svelte";
  import { CATEGORY_COLORS, getCategoryColorStyle } from "../domain/categories";
  import type { Category, CategoryColor } from "../domain/types";
  import { useVault } from "../state/vaultContext";

  let {
    open,
    anchorEl = null,
    categoryCounts,
    onClose,
  }: {
    open: boolean;
    anchorEl?: HTMLElement | null;
    categoryCounts: Map<string, number>;
    onClose: () => void;
  } = $props();

  const vault = useVault();

  let popoverEl = $state<HTMLDivElement | null>(null);
  let editInputEl = $state<HTMLInputElement | null>(null);
  let posTop = $state(56);
  let posLeft = $state(16);

  let editingCategoryId = $state<string | null>(null);
  let editName = $state("");
  let editColor = $state<CategoryColor>("sky");

  let newName = $state("");
  let newColor = $state<CategoryColor>("mint");

  let busy = $state(false);
  let errorMessage = $state<string | null>(null);

  const POPOVER_WIDTH = 312;
  const VIEWPORT_MARGIN = 12;

  function updatePosition() {
    if (typeof window === "undefined") return;
    const rect = anchorEl?.getBoundingClientRect();
    if (rect && (rect.width > 0 || rect.height > 0)) {
      const top = Math.min(
        rect.bottom + 6,
        Math.max(VIEWPORT_MARGIN, window.innerHeight - 360),
      );
      const preferredLeft = rect.right - POPOVER_WIDTH;
      const left = Math.max(
        VIEWPORT_MARGIN,
        Math.min(preferredLeft, window.innerWidth - POPOVER_WIDTH - VIEWPORT_MARGIN),
      );
      posTop = Math.round(top);
      posLeft = Math.round(left);
    } else {
      posTop = 56;
      posLeft = Math.max(VIEWPORT_MARGIN, window.innerWidth - POPOVER_WIDTH - VIEWPORT_MARGIN);
    }
  }

  $effect(() => {
    const isOpen = open;
    untrack(() => vault.setInlineEditing("categories", isOpen));
    return () => {
      vault.setInlineEditing("categories", false);
    };
  });

  $effect(() => {
    if (!open) {
      editingCategoryId = null;
      errorMessage = null;
      return;
    }

    updatePosition();
    queueMicrotask(() => {
      if (popoverEl?.isConnected) {
        popoverEl.focus();
      }
    });

    const handleOutsidePointerDown = (event: PointerEvent) => {
      if (
        event.target instanceof Node &&
        !popoverEl?.contains(event.target) &&
        !anchorEl?.contains(event.target)
      ) {
        onClose();
      }
    };

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      if (editingCategoryId !== null) {
        cancelEdit();
      } else {
        onClose();
        queueMicrotask(() => anchorEl?.focus());
      }
    };

    const handleReposition = () => updatePosition();

    window.addEventListener("pointerdown", handleOutsidePointerDown);
    window.addEventListener("keydown", handleKeyDown, true);
    window.addEventListener("resize", handleReposition);
    window.addEventListener("scroll", handleReposition, true);

    return () => {
      window.removeEventListener("pointerdown", handleOutsidePointerDown);
      window.removeEventListener("keydown", handleKeyDown, true);
      window.removeEventListener("resize", handleReposition);
      window.removeEventListener("scroll", handleReposition, true);
    };
  });

  $effect(() => {
    if (editingCategoryId && editInputEl) {
      editInputEl.focus();
      editInputEl.select();
    }
  });

  function startEdit(cat: Category) {
    editingCategoryId = cat.id;
    editName = cat.name;
    editColor = getCategoryColorStyle(cat.color).key;
    errorMessage = null;
  }

  function cancelEdit() {
    const cancelledId = editingCategoryId;
    editingCategoryId = null;
    errorMessage = null;
    void tick().then(() => {
      const editBtn = cancelledId
        ? popoverEl?.querySelector<HTMLButtonElement>(
            `[data-edit-category-id="${cancelledId}"]`
          )
        : null;
      if (editBtn?.isConnected) {
        editBtn.focus();
      } else if (popoverEl?.isConnected) {
        popoverEl.focus();
      }
    });
  }

  async function saveEdit(event: SubmitEvent) {
    event.preventDefault();
    if (!editingCategoryId || busy) return;
    const trimmed = editName.trim();
    if (!trimmed) {
      errorMessage = "Category name cannot be empty";
      return;
    }
    busy = true;
    errorMessage = null;
    try {
      await vault.updateCategory({
        id: editingCategoryId,
        name: trimmed,
        color: editColor,
      });
      editingCategoryId = null;
    } catch (error) {
      errorMessage = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  async function removeCategory(cat: Category) {
    if (busy) return;
    busy = true;
    errorMessage = null;
    try {
      await vault.deleteCategory(cat.id);
      if (editingCategoryId === cat.id) {
        editingCategoryId = null;
      }
    } catch (error) {
      errorMessage = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  async function createNewCategory(event: SubmitEvent) {
    event.preventDefault();
    const tripId = vault.activeTripId;
    if (!tripId || busy) return;
    const trimmed = newName.trim();
    if (!trimmed) {
      errorMessage = "Category name cannot be empty";
      return;
    }
    busy = true;
    errorMessage = null;
    try {
      await vault.createCategory({
        tripId,
        name: trimmed,
        color: newColor,
      });
      newName = "";
      const nextIdx = (CATEGORY_COLORS.findIndex((c) => c.key === newColor) + 1) % CATEGORY_COLORS.length;
      newColor = CATEGORY_COLORS[nextIdx].key;
    } catch (error) {
      errorMessage = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  function handlePopoverKeyDown(event: KeyboardEvent) {
    if (
      event.key === "Backspace" ||
      event.key === "Delete" ||
      event.code === "Space" ||
      event.key === " "
    ) {
      event.stopPropagation();
    }
  }

  const focusBtnClass =
    "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary,#0f766e)] focus-visible:ring-offset-1";
</script>

{#if open}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    bind:this={popoverEl}
    role="dialog"
    aria-label="Manage Categories"
    tabindex="-1"
    onkeydown={handlePopoverKeyDown}
    onpointerdown={(e) => e.stopPropagation()}
    style="top: {posTop}px; left: {posLeft}px; width: {POPOVER_WIDTH}px;"
    class="fixed z-50 rounded-xl bg-[var(--surface-elevated,#ffffff)] border border-[var(--border-subtle,#e7e3da)] shadow-[var(--shadow-popover,0_12px_32px_rgba(28,25,23,0.14),0_2px_6px_rgba(28,25,23,0.06))] overflow-hidden focus:outline-none"
  >
    <div class="px-3.5 py-2.5 border-b border-[var(--border-subtle,#e7e3da)] flex items-center justify-between gap-2">
      <h2 class="text-xs font-semibold text-[var(--ink-primary,#1c1917)]">
        Categories
      </h2>
      <button
        type="button"
        aria-label="Close categories manager"
        onclick={() => {
          onClose();
          queueMicrotask(() => anchorEl?.focus());
        }}
        class="w-6 h-6 rounded-md inline-flex items-center justify-center text-[var(--ink-muted,#6b655e)] hover:text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece4)] transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {focusBtnClass}"
      >
        <svg viewBox="0 0 16 16" class="w-3.5 h-3.5" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" aria-hidden="true">
          <path d="M4 4l8 8M12 4l-8 8" />
        </svg>
      </button>
    </div>

    <div class="p-3 space-y-3">
      {#if errorMessage}
        <p
          role="alert"
          class="text-xs text-[var(--danger-ink,#991b1b)] bg-[var(--danger-soft,#fef2f2)] border border-[var(--danger-border,#fecaca)] rounded-lg px-2.5 py-1.5"
        >
          {errorMessage}
        </p>
      {/if}

      <div class="max-h-56 overflow-y-auto space-y-1">
        {#if vault.categories.length === 0}
          <p class="py-3 px-2 text-xs text-center text-[var(--ink-muted,#6b655e)]">
            No categories yet. Add one below to organize cards.
          </p>
        {:else}
          {#each vault.categories as cat (cat.id)}
            {@const style = getCategoryColorStyle(cat.color)}
            {@const count = categoryCounts.get(cat.id) ?? 0}
            {#if editingCategoryId === cat.id}
              <form
                onsubmit={saveEdit}
                class="p-2 rounded-lg bg-[var(--surface-sidebar,#f7f5f0)] border border-[var(--border-default,#d6d0c5)] space-y-2"
              >
                <input
                  bind:this={editInputEl}
                  type="text"
                  aria-label="Category name"
                  value={editName}
                  oninput={(e) => { editName = (e.currentTarget as HTMLInputElement).value; }}
                  placeholder="Category name"
                  class="tp-input px-2 py-1 text-xs font-medium"
                />

                <div class="flex items-center gap-1.5" role="group" aria-label="Category color">
                  {#each CATEGORY_COLORS as c (c.key)}
                    <button
                      type="button"
                      aria-label="Color {c.key}"
                      aria-pressed={editColor === c.key}
                      onclick={() => { editColor = c.key; }}
                      title={c.label}
                      class="w-5 h-5 rounded-full border flex items-center justify-center transition-transform duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {c.swatchClass} {editColor === c.key
                        ? 'ring-2 ring-offset-1 ring-stone-800 border-stone-800'
                        : 'hover:scale-105'} {focusBtnClass}"
                    >
                      {#if editColor === c.key}
                        <svg viewBox="0 0 12 12" class="w-2.5 h-2.5 {c.swatchCheckClass}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                          <path d="M2.5 6.2 4.9 8.6 9.5 3.6" />
                        </svg>
                      {/if}
                    </button>
                  {/each}
                </div>

                <div class="flex items-center justify-end gap-1.5">
                  <button
                    type="button"
                    disabled={busy}
                    onclick={cancelEdit}
                    class="tp-btn tp-btn-secondary h-6 px-2 text-[11px]"
                  >
                    Cancel
                  </button>
                  <button
                    type="submit"
                    disabled={busy || !editName.trim()}
                    class="tp-btn tp-btn-primary h-6 px-2.5 text-[11px]"
                  >
                    {busy ? "Saving…" : "Save"}
                  </button>
                </div>
              </form>
            {:else}
              <div class="group/catrow flex items-center justify-between gap-2 px-2 py-1.5 rounded-lg hover:bg-[var(--surface-hover,#efece4)] transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none">
                <div class="flex items-center gap-2 min-w-0 flex-1">
                  <span class="w-2 h-2 rounded-full shrink-0 {style.dotClass}" aria-hidden="true"></span>
                  <span class="text-xs font-medium text-[var(--ink-primary,#1c1917)] truncate">
                    {cat.name}
                  </span>
                  <span class="text-[11px] text-[var(--ink-muted,#6b655e)] tabular-nums shrink-0">
                    {count}
                  </span>
                </div>
                <div class="flex items-center gap-0.5 shrink-0">
                  <button
                    type="button"
                    data-edit-category-id={cat.id}
                    aria-label="Edit {cat.name}"
                    disabled={busy}
                    onclick={() => startEdit(cat)}
                    class="px-1.5 py-0.5 rounded-md text-[11px] font-medium text-[var(--ink-secondary,#524d47)] hover:text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-elevated,#ffffff)] disabled:opacity-50 transition-colors duration-150 ease-[var(--ease-out-expo)] {focusBtnClass}"
                  >
                    Edit
                  </button>
                  <button
                    type="button"
                    aria-label="Delete {cat.name}"
                    title="Delete category (cards become uncategorized)"
                    disabled={busy}
                    onclick={() => void removeCategory(cat)}
                    class="w-6 h-6 rounded-md inline-flex items-center justify-center text-[var(--ink-muted,#6b655e)] hover:text-[var(--danger-ink,#991b1b)] hover:bg-[var(--danger-soft,#fef2f2)] disabled:opacity-50 transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {focusBtnClass}"
                  >
                    <svg viewBox="0 0 16 16" class="w-3.5 h-3.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M3 4.5h10M6 4.5V3.25a.75.75 0 0 1 .75-.75h2.5a.75.75 0 0 1 .75.75V4.5M4.5 4.5l.55 8a1 1 0 0 0 1 .95h3.9a1 1 0 0 0 1-.95l.55-8" />
                    </svg>
                  </button>
                </div>
              </div>
            {/if}
          {/each}
        {/if}
      </div>

      <form
        onsubmit={createNewCategory}
        class="pt-2.5 border-t border-[var(--border-subtle,#e7e3da)] space-y-2"
      >
        <div class="flex items-center gap-1.5">
          <input
            type="text"
            aria-label="New category name"
            value={newName}
            oninput={(e) => { newName = (e.currentTarget as HTMLInputElement).value; }}
            placeholder="New category (e.g. Transit)…"
            class="tp-input px-2.5 py-1.5 text-xs flex-1 min-w-0"
          />
          <button
            type="submit"
            disabled={busy || !newName.trim()}
            class="tp-btn tp-btn-primary h-7 px-3 text-xs shrink-0"
          >
            Add
          </button>
        </div>

        <div class="flex items-center gap-1.5" role="group" aria-label="New category color">
          {#each CATEGORY_COLORS as c (c.key)}
            <button
              type="button"
              aria-label="Color {c.key}"
              aria-pressed={newColor === c.key}
              onclick={() => { newColor = c.key; }}
              title={c.label}
              class="w-5 h-5 rounded-full border flex items-center justify-center transition-transform duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {c.swatchClass} {newColor === c.key
                ? 'ring-2 ring-offset-1 ring-stone-800 border-stone-800'
                : 'hover:scale-105'} {focusBtnClass}"
            >
              {#if newColor === c.key}
                <svg viewBox="0 0 12 12" class="w-2.5 h-2.5 {c.swatchCheckClass}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M2.5 6.2 4.9 8.6 9.5 3.6" />
                </svg>
              {/if}
            </button>
          {/each}
        </div>
      </form>
    </div>
  </div>
{/if}
