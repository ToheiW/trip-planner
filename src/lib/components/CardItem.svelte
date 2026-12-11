<script lang="ts">
  import type { Card, UpdateCardInput } from "../domain/types";
  import { getCategoryColorStyle } from "../domain/categories";
  import { formatDayTabLabel } from "../domain/scheduleFormat";
  import { useVault } from "../state/vaultContext";
  import { useCanvas } from "../canvas/canvasContext";

  let { card, nested = false }: { card: Card; nested?: boolean } = $props();
  const vault = useVault();
  const canvas = useCanvas();
  let selected = $derived(canvas.selectedCardId === card.id);
  let editing = $derived(canvas.editingCardId === card.id);
  let editTitle = $state("");
  let editNotes = $state("");
  let editSourceUrl = $state("");
  let editCategoryId = $state("");
  let editError = $state<string | null>(null);
  let savingEdit = $state(false);
  let days = $derived(vault.scheduleDays);
  let hasScheduleSections = $derived(days.some((d) => d.sections.length > 0));
  let tripStartDate = $derived(vault.activeTrip?.startDate ?? null);
  let schedulePopoverCardId = $derived(canvas.schedulePopoverCardId);
  let schedulePopoverOpen = $derived(schedulePopoverCardId === card.id);
  let categoryPopoverOpen = $derived(canvas.categoryPopoverCardId === card.id);
  let categorySubmitting = $state(false);
  let categoryPopoverError = $state<string | null>(null);
  let schedulePopoverSectionId = $state("");
  let schedulePopoverNote = $state("");
  let schedulePopoverError = $state<string | null>(null);
  let schedulingSubmitting = $state(false);
  let imageLoadFailed = $state(false);
  let isDragging = $state(false);

  let titleInputEl = $state<HTMLInputElement | null>(null);
  let scheduleTriggerEl = $state<HTMLButtonElement | null>(null);
  let schedulePopoverEl = $state<HTMLFormElement | null>(null);
  let categoryTriggerEl = $state<HTMLButtonElement | null>(null);
  let categoryPopoverEl = $state<HTMLDivElement | null>(null);

  let cardCategory = $derived(
    card.categoryId ? vault.categoryMap.get(card.categoryId) ?? null : null
  );
  let cardCategoryStyle = $derived(
    cardCategory ? getCategoryColorStyle(cardCategory.color) : null
  );

  let isSpotlightDimmed = $derived.by(() => {
    const filter = vault.activeCanvasCategoryFilter;
    if (filter === null) return false;
    if (filter === "uncategorized") return card.categoryId !== null;
    return card.categoryId !== filter;
  });

  let isScheduleDragging = $derived(
    Boolean(vault.scheduleDrag?.active && vault.scheduleDrag.card.id === card.id)
  );

  let chromeRevealClass = $derived(
    selected || schedulePopoverOpen || categoryPopoverOpen || isScheduleDragging
      ? "opacity-100"
      : "opacity-0 group-hover/card:opacity-100 group-focus-within/card:opacity-100"
  );

  $effect(() => {
    void card.imagePath;
    imageLoadFailed = false;
  });

  $effect(() => {
    if (editing && titleInputEl) {
      titleInputEl.focus();
    }
  });

  $effect(() => {
    if (!schedulePopoverOpen) return;
    schedulePopoverEl?.focus();
    const handleOutsidePointerDown = (e: PointerEvent) => {
      if (e.button === 1 || canvas.spacePanActive) return;
      if (
        e.target instanceof Node &&
        !schedulePopoverEl?.contains(e.target) &&
        !scheduleTriggerEl?.contains(e.target)
      ) {
        onCloseSchedulePopover();
      }
    };
    window.addEventListener("pointerdown", handleOutsidePointerDown);
    return () => {
      window.removeEventListener("pointerdown", handleOutsidePointerDown);
    };
  });

  $effect(() => {
    if (!categoryPopoverOpen) return;
    categoryPopoverEl?.focus();
    const handleOutsidePointerDown = (e: PointerEvent) => {
      if (e.button === 1 || canvas.spacePanActive) return;
      if (
        e.target instanceof Node &&
        !categoryPopoverEl?.contains(e.target) &&
        !categoryTriggerEl?.contains(e.target)
      ) {
        onCloseCategoryPopover();
      }
    };
    window.addEventListener("pointerdown", handleOutsidePointerDown);
    return () => {
      window.removeEventListener("pointerdown", handleOutsidePointerDown);
    };
  });

  let dragCleanup: (() => void) | null = null;
  $effect(() => {
    return () => {
      dragCleanup?.();
      dragCleanup = null;
    };
  });

  const onEditTitleChange = (value: string) => { editTitle = value; };
  const onEditNotesChange = (value: string) => { editNotes = value; };
  const onEditSourceUrlChange = (value: string) => { editSourceUrl = value; };
  const onPointerDown = canvas.cardPointerDown.bind(canvas);

  function handleCardPointerDown(e: PointerEvent) {
    onPointerDown(e, card);
    if (editing || e.button !== 0 || canvas.spacePanActive) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest("button, a, input, textarea, select, [role='separator']")) return;

    const startX = e.clientX;
    const startY = e.clientY;
    dragCleanup?.();

    const handleMove = (moveEvent: PointerEvent) => {
      if (
        !isDragging &&
        (Math.abs(moveEvent.clientX - startX) > 2 || Math.abs(moveEvent.clientY - startY) > 2)
      ) {
        isDragging = true;
      }
    };
    const handleKeyDown = (keyEvent: KeyboardEvent) => {
      if (keyEvent.key === "Escape") cleanup();
    };
    const cleanup = () => {
      isDragging = false;
      window.removeEventListener("pointermove", handleMove);
      window.removeEventListener("pointerup", cleanup);
      window.removeEventListener("pointercancel", cleanup);
      window.removeEventListener("blur", cleanup);
      window.removeEventListener("keydown", handleKeyDown);
      dragCleanup = null;
    };

    window.addEventListener("pointermove", handleMove);
    window.addEventListener("pointerup", cleanup);
    window.addEventListener("pointercancel", cleanup);
    window.addEventListener("blur", cleanup);
    window.addEventListener("keydown", handleKeyDown);
    dragCleanup = cleanup;
  }

  const onStartEdit = (target: Card) => {
    editTitle = target.title ?? "";
    editNotes = target.notes ?? "";
    editSourceUrl = target.sourceUrl ?? "";
    editCategoryId = target.categoryId ?? "";
    editError = null;
    canvas.editCard(target);
  };

  const onSaveEdit = async (event: SubmitEvent) => {
    event.preventDefault();
    if (savingEdit) return;
    savingEdit = true;
    editError = null;
    try {
      const nextCategoryId = editCategoryId || null;
      const payload: UpdateCardInput = {
        id: card.id,
        title: editTitle.trim() || null,
        notes: editNotes.trim() || null,
        sourceUrl: editSourceUrl.trim() || null,
      };
      if (nextCategoryId !== card.categoryId) {
        payload.categoryId = nextCategoryId;
      }
      await vault.updateCard(payload);
      canvas.closeCardEditor();
    } catch (error) {
      editError = error instanceof Error ? error.message : String(error);
    } finally {
      savingEdit = false;
    }
  };

  const onCancelEdit = canvas.closeCardEditor.bind(canvas);
  const onOpenUrl = canvas.openUrl.bind(canvas);
  const resolveImageSrc = vault.resolveImageSrc.bind(vault);
  const onPickImage = canvas.pickImage.bind(canvas);
  const onOpenLightbox = canvas.openLightbox.bind(canvas);
  const onToggleImageFit = canvas.toggleImageFit.bind(canvas);
  const onResizePointerDown = canvas.resizeCardPointerDown.bind(canvas);
  const onStartScheduleDrag = canvas.startScheduleDrag.bind(canvas);
  const onBadgeClick = canvas.badgeClick.bind(canvas);

  const onOpenSchedulePopover = (cardId: string) => {
    if (schedulePopoverOpen) {
      onCloseSchedulePopover();
      return;
    }
    const firstSection = vault.scheduleDays.find((d) => d.sections.length > 0)?.sections[0];
    schedulePopoverSectionId = firstSection?.id ?? "";
    schedulePopoverNote = "";
    schedulePopoverError = null;
    canvas.openSchedulePopover(cardId);
  };

  const onCloseSchedulePopover = canvas.closeSchedulePopover.bind(canvas);
  const onOpenCategoryPopover = (cardId: string) => {
    if (categoryPopoverOpen) {
      onCloseCategoryPopover();
      return;
    }
    categoryPopoverError = null;
    canvas.openCategoryPopover(cardId);
  };
  const onCloseCategoryPopover = canvas.closeCategoryPopover.bind(canvas);

  const onSelectCategory = async (categoryId: string | null) => {
    if (categorySubmitting) return;
    if (categoryId === card.categoryId) {
      onCloseCategoryPopover();
      return;
    }
    categorySubmitting = true;
    categoryPopoverError = null;
    try {
      await vault.setCardCategory(card.id, categoryId);
      canvas.closeCategoryPopover();
    } catch (error) {
      categoryPopoverError = error instanceof Error ? error.message : String(error);
    } finally {
      categorySubmitting = false;
    }
  };

  function handleCategoryPopoverKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      e.preventDefault();
      onCloseCategoryPopover();
      return;
    }
    if (e.key === "Backspace" || e.key === "Delete") {
      e.stopPropagation();
    }
    if (
      (e.code === "Space" || e.key === " ") &&
      e.target instanceof HTMLElement &&
      e.target.closest("button")
    ) {
      e.stopPropagation();
    }
  }
  const onSchedulePopoverSectionChange = (sectionId: string) => { schedulePopoverSectionId = sectionId; };
  const onSchedulePopoverNoteChange = (note: string) => { schedulePopoverNote = note; };

  const onSubmitSchedulePopover = async (event: SubmitEvent, cardId: string) => {
    event.preventDefault();
    if (!schedulePopoverSectionId || schedulingSubmitting) return;
    schedulingSubmitting = true;
    schedulePopoverError = null;
    try {
      await vault.createLinkedEntry({
        sectionId: schedulePopoverSectionId,
        cardId,
        notes: schedulePopoverNote.trim() || null,
      });
      canvas.closeSchedulePopover();
    } catch (error) {
      schedulePopoverError = error instanceof Error ? error.message : String(error);
    } finally {
      schedulingSubmitting = false;
    }
  };

  function handleEditFormKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      e.preventDefault();
      onCancelEdit();
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
      e.preventDefault();
      (e.currentTarget as HTMLFormElement).requestSubmit();
      return;
    }
    if (e.key === "Backspace" || e.key === "Delete") {
      e.stopPropagation();
    }
    if (
      (e.code === "Space" || e.key === " ") &&
      e.target instanceof HTMLElement &&
      e.target.closest("button")
    ) {
      e.stopPropagation();
    }
  }

  function handlePopoverKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      e.preventDefault();
      onCloseSchedulePopover();
      return;
    }
    if (e.key === "Backspace" || e.key === "Delete") {
      e.stopPropagation();
    }
    if (
      (e.code === "Space" || e.key === " ") &&
      e.target instanceof HTMLElement &&
      e.target.closest("button")
    ) {
      e.stopPropagation();
    }
  }

  let schedSummary = $derived(vault.cardScheduleMap.get(card.id) ?? {
    badge: null, firstDayId: null, firstEntryId: null, dayIndices: [], entryCount: 0,
  });

  function formatDisplayUrl(url: string): string {
    try {
      const parsed = new URL(url);
      return (
        parsed.hostname.replace(/^www\./i, "") +
        (parsed.pathname === "/" ? "" : parsed.pathname)
      );
    } catch {
      return url;
    }
  }

  const focusBtnClass =
    "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary,#0f766e)] focus-visible:ring-offset-1";
  const transitionClass =
    "transition-[box-shadow,border-color,background-color,color,opacity] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none";
</script>

<article
  data-testid="canvas-card"
  data-card-id={card.id}
  data-spotlight-dimmed={isSpotlightDimmed ? "true" : undefined}
  data-group-child-of={nested ? card.groupId ?? undefined : undefined}
  data-child-id={nested ? card.id : undefined}
  onpointerdown={handleCardPointerDown}
  ondblclick={(e) => {
    e.stopPropagation();
    onStartEdit(card);
  }}
  style={nested
    ? `width: ${card.width}px;`
    : `left: ${card.posX}px; top: ${card.posY}px; width: ${card.width}px;`}
  class="group/card {nested ? 'relative shrink-0 max-w-full' : 'absolute'} rounded-xl bg-[var(--surface-card,#ffffff)] border {transitionClass} {editing
    ? 'cursor-default'
    : 'cursor-grab active:cursor-grabbing'} {editing || schedulePopoverOpen || categoryPopoverOpen
    ? 'z-30'
    : isDragging
      ? 'z-40'
      : selected
        ? 'z-20'
        : 'z-0 hover:z-10'} {isSpotlightDimmed && !selected && !editing && !categoryPopoverOpen && !schedulePopoverOpen && !isDragging
    ? 'opacity-25 hover:opacity-80'
    : ''} {isScheduleDragging
    ? 'ring-2 ring-[var(--accent-primary,#0f766e)]/60 border-[var(--accent-primary,#0f766e)] opacity-75'
    : isDragging
      ? nested
        ? 'opacity-65 border-dashed border-[var(--accent-primary,#0f766e)] ring-2 ring-[var(--accent-primary,#0f766e)]/35'
        : 'border-[var(--accent-primary,#0f766e)]/60 ring-2 ring-[var(--accent-primary,#0f766e)]/35 shadow-[var(--shadow-card-lifted,0_10px_28px_rgba(28,25,23,0.14),0_4px_10px_rgba(28,25,23,0.08))]'
      : selected
        ? 'border-[var(--accent-primary,#0f766e)] ring-2 ring-[var(--accent-ring,rgba(15,118,110,0.25))] shadow-[var(--shadow-card-hover,0_4px_12px_rgba(28,25,23,0.08),0_10px_24px_rgba(28,25,23,0.06))]'
        : 'border-[var(--border-hairline,rgba(28,25,23,0.11))] shadow-[var(--shadow-card,0_1px_2px_rgba(28,25,23,0.06),0_4px_12px_rgba(28,25,23,0.04))] hover:border-stone-900/18 hover:shadow-[var(--shadow-card-hover,0_4px_12px_rgba(28,25,23,0.08),0_10px_24px_rgba(28,25,23,0.06))]'}"
>
  {#if editing}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <form onsubmit={onSaveEdit} onkeydown={handleEditFormKeyDown} class="p-3 space-y-2.5">
      {#if editError}
        <p role="alert" class="text-xs text-[var(--danger-ink,#991b1b)] bg-[var(--danger-soft,#fef2f2)] border border-[var(--danger-border,#fecaca)] rounded-md px-2 py-1.5">
          {editError}
        </p>
      {/if}
      {#if card.imagePath && !imageLoadFailed}
        <div class="h-14 w-full rounded-lg overflow-hidden bg-stone-100 border border-stone-200/80">
          <img
            src={resolveImageSrc(card.imagePath)}
            alt={card.title ?? "Trip inspiration"}
            class="w-full h-full object-cover"
            draggable="false"
            onerror={() => { imageLoadFailed = true; }}
          />
        </div>
      {/if}
      <div>
        <label for="card-title-{card.id}" class="block text-[11px] font-medium text-stone-600 mb-1">
          Card Title
        </label>
        <input
          bind:this={titleInputEl}
          id="card-title-{card.id}"
          type="text"
          value={editTitle}
          oninput={(e) => onEditTitleChange((e.currentTarget as HTMLInputElement).value)}
          placeholder="Place or idea name"
          class="w-full px-2.5 py-1.5 text-xs font-medium text-stone-900 bg-white rounded-lg border border-stone-300 focus:outline-none focus:border-[var(--accent-primary,#0f766e)] focus:ring-2 focus:ring-[var(--accent-ring,rgba(15,118,110,0.25))]"
        />
      </div>
      <div>
        <label for="card-notes-{card.id}" class="block text-[11px] font-medium text-stone-600 mb-1">
          Card Notes
        </label>
        <textarea
          id="card-notes-{card.id}"
          rows="3"
          value={editNotes}
          oninput={(e) => onEditNotesChange((e.currentTarget as HTMLTextAreaElement).value)}
          placeholder="Notes, hours, or tips…"
          class="w-full px-2.5 py-1.5 text-xs leading-relaxed text-stone-900 bg-white rounded-lg border border-stone-300 resize-y min-h-[60px] focus:outline-none focus:border-[var(--accent-primary,#0f766e)] focus:ring-2 focus:ring-[var(--accent-ring,rgba(15,118,110,0.25))]"
        ></textarea>
      </div>
      <div>
        <label for="card-url-{card.id}" class="block text-[11px] font-medium text-stone-600 mb-1">
          Source URL
        </label>
        <input
          id="card-url-{card.id}"
          type="url"
          value={editSourceUrl}
          oninput={(e) => onEditSourceUrlChange((e.currentTarget as HTMLInputElement).value)}
          placeholder="https://..."
          class="w-full px-2.5 py-1.5 text-xs text-stone-900 bg-white rounded-lg border border-stone-300 focus:outline-none focus:border-[var(--accent-primary,#0f766e)] focus:ring-2 focus:ring-[var(--accent-ring,rgba(15,118,110,0.25))]"
        />
      </div>
      <div>
        <label for="card-category-{card.id}" class="block text-[11px] font-medium text-stone-600 mb-1">
          Category
        </label>
        <select
          id="card-category-{card.id}"
          value={editCategoryId}
          onchange={(e) => { editCategoryId = (e.currentTarget as HTMLSelectElement).value; }}
          class="w-full px-2.5 py-1.5 text-xs text-stone-900 bg-white rounded-lg border border-stone-300 focus:outline-none focus:border-[var(--accent-primary,#0f766e)] focus:ring-2 focus:ring-[var(--accent-ring,rgba(15,118,110,0.25))]"
        >
          <option value="">None</option>
          {#each vault.categories as cat (cat.id)}
            <option value={cat.id}>{cat.name}</option>
          {/each}
        </select>
      </div>
      <div class="space-y-2 pt-0.5">
        <button
          type="button"
          onclick={() => onPickImage(card.id)}
          disabled={savingEdit}
          class="w-full inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 text-[11px] font-medium rounded-lg border border-stone-300 text-stone-700 bg-stone-50/70 hover:bg-stone-100 disabled:opacity-50 {transitionClass} {focusBtnClass}"
        >
          {card.imagePath ? "Replace Image" : "Attach Image"}
        </button>
        <div class="flex items-center justify-end gap-1.5">
          <button
            type="button"
            onclick={onCancelEdit}
            disabled={savingEdit}
            class="px-2.5 py-1 text-[11px] font-medium rounded-lg border border-stone-300 text-stone-700 bg-white hover:bg-stone-50 disabled:opacity-50 {transitionClass} {focusBtnClass}"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={savingEdit}
            class="px-3 py-1 text-[11px] font-semibold rounded-lg bg-[var(--accent-primary,#0f766e)] text-white hover:bg-[var(--accent-primary-hover,#115e59)] disabled:opacity-60 {transitionClass} {focusBtnClass}"
          >
            {savingEdit ? "Saving…" : "Save"}
          </button>
        </div>
      </div>
    </form>
  {:else}
    {#if !card.title}
      <div
        class="absolute top-2 right-2 z-10 flex items-center gap-0.5 rounded-lg bg-white/92 backdrop-blur-sm border border-stone-900/10 shadow-sm p-0.5 {transitionClass} {chromeRevealClass}"
      >
        <button
          type="button"
          data-testid="schedule-grip"
          aria-label={`Drag ${card.title ?? card.sourceUrl ?? "card"} to schedule`}
          title="Drag to Schedule"
          onpointerdown={(e) => {
            if (e.button !== 0 || canvas.spacePanActive) return;
            e.stopPropagation();
            onStartScheduleDrag(card, e.clientX, e.clientY);
          }}
          class="inline-flex items-center justify-center p-1 rounded-md text-stone-600 hover:text-[var(--accent-primary,#0f766e)] hover:bg-[var(--accent-soft,rgba(15,118,110,0.1))] cursor-grab active:cursor-grabbing {transitionClass} {focusBtnClass}"
        >
          <svg viewBox="0 0 16 16" class="w-3.5 h-3.5" fill="currentColor" aria-hidden="true">
            <circle cx="5.5" cy="4" r="1.15" />
            <circle cx="10.5" cy="4" r="1.15" />
            <circle cx="5.5" cy="8" r="1.15" />
            <circle cx="10.5" cy="8" r="1.15" />
            <circle cx="5.5" cy="12" r="1.15" />
            <circle cx="10.5" cy="12" r="1.15" />
          </svg>
        </button>
        <button
          type="button"
          aria-label="Edit card"
          onclick={(e) => {
            e.stopPropagation();
            onStartEdit(card);
          }}
          class="px-1.5 py-0.5 text-[11px] font-medium rounded-md text-stone-600 hover:text-stone-900 hover:bg-stone-100 {transitionClass} {focusBtnClass}"
        >
          Edit
        </button>
      </div>
    {/if}

    {#if card.imagePath}
      <div
        class="relative overflow-hidden rounded-t-[11px] bg-stone-100/90 border-b border-stone-900/[0.06]"
        style="height: {card.imageHeight}px;"
      >
        {#if imageLoadFailed}
          <div class="flex flex-col items-center justify-center gap-1.5 h-full px-3 text-stone-600 text-xs">
            <svg viewBox="0 0 24 24" class="w-5 h-5 text-stone-500" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="3" y="4" width="18" height="16" rx="2" />
              <path d="m3 16 5-5 4 4 3-3 6 6" />
              <path d="M2 2l20 20" />
            </svg>
            <span>Image unavailable</span>
          </div>
        {:else}
          <button
            type="button"
            aria-label="Open image lightbox"
            onclick={(e) => {
              e.stopPropagation();
              onOpenLightbox(card.id);
            }}
            class="block w-full h-full p-0 border-0 bg-transparent cursor-zoom-in focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent-primary,#0f766e)]"
          >
            <img
              src={resolveImageSrc(card.imagePath)}
              alt={card.title ?? "Trip inspiration"}
              class="w-full h-full {card.imageFit === 'fit' ? 'object-contain' : 'object-cover'}"
              draggable="false"
              onerror={() => { imageLoadFailed = true; }}
            />
          </button>
          <button
            type="button"
            aria-label="Toggle image fit"
            aria-pressed={card.imageFit === "fit"}
            onclick={(e) => {
              e.stopPropagation();
              onToggleImageFit(card);
            }}
            class="absolute top-2 left-2 px-2 py-0.5 text-[11px] font-medium rounded-md backdrop-blur-sm bg-stone-900/70 hover:bg-stone-900/90 text-white {transitionClass} {chromeRevealClass} {focusBtnClass}"
          >
            {card.imageFit === "fit" ? "Fit" : "Fill"}
          </button>
        {/if}
      </div>
    {/if}

    <div class="px-3.5 py-3">
      {#if card.title}
        <div class="flex items-start justify-between gap-2">
          <div class="min-w-0 flex-1">
            <h3 class="text-[14px] font-semibold leading-snug tracking-[-0.01em] text-[var(--ink-primary,#1c1917)] [overflow-wrap:anywhere]">
              {card.title}
            </h3>
          </div>
          <div class="flex items-center gap-0.5 shrink-0 -mr-1 {transitionClass} {chromeRevealClass}">
            <button
              type="button"
              data-testid="schedule-grip"
              aria-label={`Drag ${card.title ?? card.sourceUrl ?? "card"} to schedule`}
              title="Drag to Schedule"
              onpointerdown={(e) => {
                if (e.button !== 0 || canvas.spacePanActive) return;
                e.stopPropagation();
                onStartScheduleDrag(card, e.clientX, e.clientY);
              }}
              class="inline-flex items-center justify-center p-1 rounded-md text-stone-500 hover:text-[var(--accent-primary,#0f766e)] hover:bg-[var(--accent-soft,rgba(15,118,110,0.1))] cursor-grab active:cursor-grabbing {transitionClass} {focusBtnClass}"
            >
              <svg viewBox="0 0 16 16" class="w-3.5 h-3.5" fill="currentColor" aria-hidden="true">
                <circle cx="5.5" cy="4" r="1.15" />
                <circle cx="10.5" cy="4" r="1.15" />
                <circle cx="5.5" cy="8" r="1.15" />
                <circle cx="10.5" cy="8" r="1.15" />
                <circle cx="5.5" cy="12" r="1.15" />
                <circle cx="10.5" cy="12" r="1.15" />
              </svg>
            </button>
            <button
              type="button"
              aria-label="Edit card"
              onclick={(e) => {
                e.stopPropagation();
                onStartEdit(card);
              }}
              class="px-1.5 py-0.5 text-[11px] font-medium rounded-md text-stone-600 hover:text-stone-900 hover:bg-stone-100 {transitionClass} {focusBtnClass}"
            >
              Edit
            </button>
          </div>
        </div>
      {/if}

      {#if cardCategory && cardCategoryStyle}
        <div class="{card.title ? 'mt-1.5' : !card.imagePath ? 'pr-16 mb-1.5' : 'mb-1.5'}">
          <button
            bind:this={categoryTriggerEl}
            type="button"
            aria-label={`Category: ${cardCategory.name}`}
            aria-expanded={categoryPopoverOpen}
            aria-haspopup="dialog"
            title="Change category"
            onclick={(e) => {
              e.stopPropagation();
              onOpenCategoryPopover(card.id);
            }}
            class="inline-flex items-center gap-1.5 h-5 px-2 max-w-full rounded-full border text-[11px] font-medium leading-none {cardCategoryStyle.pillClass} {cardCategoryStyle.pillHoverClass} {transitionClass} {focusBtnClass}"
          >
            <span class="w-1.5 h-1.5 rounded-full shrink-0 {cardCategoryStyle.dotClass}" aria-hidden="true"></span>
            <span class="truncate">{cardCategory.name}</span>
          </button>
        </div>
      {/if}

      {#if card.notes}
        <p
          class="text-[13px] leading-[1.45] text-[var(--ink-secondary,#57534e)] whitespace-pre-wrap [overflow-wrap:anywhere] {card.title ? 'mt-1.5' : ''} {!card.title && !card.imagePath ? 'pr-16' : ''}"
        >
          {card.notes}
        </p>
      {/if}

      {#if card.sourceUrl}
        <button
          type="button"
          onclick={(e) => {
            e.stopPropagation();
            if (card.sourceUrl) onOpenUrl(card.sourceUrl);
          }}
          class="mt-2 inline-flex items-center gap-1.5 max-w-full text-xs font-medium text-[var(--accent-ink,#0f766e)] hover:text-[var(--accent-primary-hover,#115e59)] hover:underline underline-offset-2 rounded-sm {transitionClass} {focusBtnClass} {!card.title && !card.imagePath && !card.notes ? 'pr-16' : ''}"
          title={card.sourceUrl}
        >
          <span class="truncate">{formatDisplayUrl(card.sourceUrl)}</span>
          <svg viewBox="0 0 16 16" class="w-3 h-3 shrink-0 opacity-75" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M6.5 3.5H4a1.5 1.5 0 0 0-1.5 1.5v7A1.5 1.5 0 0 0 4 13.5h7a1.5 1.5 0 0 0 1.5-1.5V9.5" />
            <path d="M9.5 2.5h4v4" />
            <path d="M13.5 2.5 7.5 8.5" />
          </svg>
        </button>
      {/if}

      {#if !card.imagePath && !card.title && !card.notes && !card.sourceUrl}
        <div class="rounded-lg border border-dashed border-stone-300/90 px-3 py-4 text-center text-xs text-stone-600">
          Empty Card — double-click to edit
        </div>
      {/if}

      <div class="mt-2.5 pt-2 pr-5 border-t border-stone-900/[0.06] flex items-center justify-between gap-1.5 flex-wrap">
        <div class="flex items-center gap-1.5 flex-wrap min-w-0">
          {#if schedSummary.badge}
            <button
              type="button"
              aria-label={`Scheduled: ${schedSummary.badge}`}
              title={`View ${schedSummary.badge} in Schedule`}
              onclick={(e) => {
                e.stopPropagation();
                if (schedSummary.firstDayId) {
                  onBadgeClick(schedSummary.firstDayId, schedSummary.firstEntryId);
                }
              }}
              class="inline-flex items-center gap-1 px-2 py-0.5 text-[11px] font-semibold rounded-full bg-emerald-50 text-emerald-800 border border-emerald-200/90 hover:bg-emerald-100 tabular-nums {transitionClass} {focusBtnClass}"
            >
              <svg viewBox="0 0 16 16" class="w-3 h-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="2.5" y="3.5" width="11" height="10" rx="1.5" />
                <path d="M5.5 2v2.5M10.5 2v2.5M2.5 6.5h11" />
                <path d="m6 10 1.3 1.3L10 8.6" />
              </svg>
              <span>{schedSummary.badge}</span>
            </button>
          {/if}

          {#if !cardCategory}
            <button
              bind:this={categoryTriggerEl}
              type="button"
              aria-label="+ Category"
              aria-expanded={categoryPopoverOpen}
              aria-haspopup="dialog"
              onclick={(e) => {
                e.stopPropagation();
                onOpenCategoryPopover(card.id);
              }}
              class="inline-flex items-center gap-1 h-5 px-1.5 rounded-full text-[11px] font-medium text-[var(--ink-muted,#6b655e)] hover:text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece4)] {transitionClass} {chromeRevealClass} {focusBtnClass}"
            >
              <svg viewBox="0 0 12 12" class="w-2.5 h-2.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
                <path d="M6 2.5v7M2.5 6h7" />
              </svg>
              <span>Category</span>
            </button>
          {/if}
        </div>

        <button
          bind:this={scheduleTriggerEl}
          type="button"
          aria-label="Add to Schedule"
          aria-expanded={schedulePopoverOpen}
          aria-haspopup="dialog"
          onclick={(e) => {
            e.stopPropagation();
            onOpenSchedulePopover(card.id);
          }}
          class="px-2 py-0.5 text-[11px] font-medium rounded-md border {transitionClass} {focusBtnClass} {schedulePopoverOpen
            ? 'bg-[var(--accent-soft,rgba(15,118,110,0.1))] text-[var(--accent-ink,#0f766e)] border-[var(--accent-border,rgba(15,118,110,0.3))]'
            : 'border-transparent text-stone-600 hover:text-[var(--accent-ink,#0f766e)] hover:bg-[var(--accent-soft,rgba(15,118,110,0.08))] hover:border-[var(--accent-border,rgba(15,118,110,0.25))] group-hover/card:text-stone-700'}"
        >
          Add to Schedule…
        </button>
      </div>
    </div>

    {#if categoryPopoverOpen}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div
        bind:this={categoryPopoverEl}
        role="dialog"
        aria-label="Choose category"
        tabindex="-1"
        onkeydown={handleCategoryPopoverKeyDown}
        onpointerdown={(e) => {
          if (e.button === 1 || (canvas.spacePanActive && e.button === 0)) return;
          e.stopPropagation();
        }}
        class="absolute left-0 top-full mt-1.5 z-40 min-w-[208px] w-full max-w-[260px] p-1.5 rounded-xl bg-[var(--surface-card,#ffffff)] border border-[var(--border-hairline,rgba(28,25,23,0.12))] shadow-[var(--shadow-popover,0_12px_32px_rgba(28,25,23,0.14),0_2px_6px_rgba(28,25,23,0.06))] cursor-default focus:outline-none"
      >
        {#if categoryPopoverError}
          <p role="alert" class="mb-1.5 text-xs text-[var(--danger-ink,#991b1b)] bg-[var(--danger-soft,#fef2f2)] border border-[var(--danger-border,#fecaca)] rounded-md px-2 py-1.5">
            {categoryPopoverError}
          </p>
        {/if}

        {#if vault.categories.length === 0}
          <p class="px-2 py-2 text-xs text-[var(--ink-muted,#6b655e)]">
            No categories yet. Add one from the toolbar.
          </p>
        {:else}
          <div class="space-y-0.5 max-h-56 overflow-y-auto">
            {#each vault.categories as cat (cat.id)}
              {@const style = getCategoryColorStyle(cat.color)}
              {@const isCurrent = card.categoryId === cat.id}
              <button
                type="button"
                disabled={categorySubmitting}
                onclick={(e) => {
                  e.stopPropagation();
                  void onSelectCategory(cat.id);
                }}
                class="w-full flex items-center justify-between gap-2 px-2 py-1.5 rounded-lg text-xs text-left {isCurrent
                  ? 'bg-[var(--surface-hover,#efece4)] font-medium text-[var(--ink-primary,#1c1917)]'
                  : 'text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece4)]'} disabled:opacity-50 {transitionClass} {focusBtnClass}"
              >
                <span class="inline-flex items-center gap-2 min-w-0">
                  <span class="w-2 h-2 rounded-full shrink-0 {style.dotClass}" aria-hidden="true"></span>
                  <span class="truncate">{cat.name}</span>
                </span>
                {#if isCurrent}
                  <svg viewBox="0 0 12 12" class="w-3.5 h-3.5 shrink-0 text-[var(--accent-primary,#0f766e)]" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M2.5 6.2 4.9 8.6 9.5 3.6" />
                  </svg>
                {/if}
              </button>
            {/each}
          </div>
        {/if}

        <div class="mt-1 pt-1 border-t border-[var(--border-subtle,#e7e3da)]">
          <button
            type="button"
            disabled={categorySubmitting}
            onclick={(e) => {
              e.stopPropagation();
              void onSelectCategory(null);
            }}
            class="w-full flex items-center justify-between gap-2 px-2 py-1.5 rounded-lg text-xs text-left {card.categoryId === null
              ? 'bg-[var(--surface-hover,#efece4)] font-medium text-[var(--ink-secondary,#524d47)]'
              : 'text-[var(--ink-secondary,#524d47)] hover:bg-[var(--surface-hover,#efece4)] hover:text-[var(--ink-primary,#1c1917)]'} disabled:opacity-50 {transitionClass} {focusBtnClass}"
          >
            <span>None</span>
            {#if card.categoryId === null}
              <svg viewBox="0 0 12 12" class="w-3.5 h-3.5 shrink-0 text-[var(--accent-primary,#0f766e)]" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M2.5 6.2 4.9 8.6 9.5 3.6" />
              </svg>
            {/if}
          </button>
        </div>
      </div>
    {/if}

    {#if schedulePopoverOpen}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <form
        bind:this={schedulePopoverEl}
        tabindex="-1"
        onsubmit={(e) => onSubmitSchedulePopover(e, card.id)}
        onkeydown={handlePopoverKeyDown}
        onpointerdown={(e) => {
          if (e.button === 1 || (canvas.spacePanActive && e.button === 0)) return;
          e.stopPropagation();
        }}
        class="absolute left-0 top-full mt-1.5 z-40 min-w-[248px] w-full p-3 rounded-xl bg-[var(--surface-card,#ffffff)] border border-[var(--border-hairline,rgba(28,25,23,0.12))] shadow-[var(--shadow-popover,0_12px_32px_rgba(28,25,23,0.14),0_2px_6px_rgba(28,25,23,0.06))] space-y-2.5 cursor-default focus:outline-none"
      >
        {#if schedulePopoverError}
          <p role="alert" class="text-xs text-[var(--danger-ink,#991b1b)] bg-[var(--danger-soft,#fef2f2)] border border-[var(--danger-border,#fecaca)] rounded-md px-2 py-1.5">
            {schedulePopoverError}
          </p>
        {/if}
        {#if schedSummary.badge}
          <p class="text-[11px] text-[var(--accent-ink,#115e59)] bg-[var(--accent-soft,#e6f4f1)] border border-[var(--accent-border,#99d5cb)] rounded-md px-2 py-1">
            Already on {schedSummary.badge} — adds another entry
          </p>
        {/if}
        {#if !hasScheduleSections}
          <p class="text-xs text-stone-600">No schedule days available.</p>
        {:else}
          <div>
            <label for="sched-target-{card.id}" class="block text-[11px] font-medium text-stone-700 mb-1">
              Day &amp; Section
            </label>
            <select
              id="sched-target-{card.id}"
              aria-label="Schedule target"
              value={schedulePopoverSectionId}
              onchange={(e) => onSchedulePopoverSectionChange((e.currentTarget as HTMLSelectElement).value)}
              class="w-full px-2 py-1.5 text-xs text-stone-900 rounded-lg border border-stone-300 bg-white focus:outline-none focus:border-[var(--accent-primary,#0f766e)] focus:ring-2 focus:ring-[var(--accent-ring,rgba(15,118,110,0.25))]"
            >
              {#each days as day, dayIdx (day.id)}
                {#if day.sections.length > 0}
                  <optgroup label={formatDayTabLabel(dayIdx, tripStartDate)}>
                    {#each day.sections as sec (sec.id)}
                      <option value={sec.id}>
                        {formatDayTabLabel(dayIdx, tripStartDate)} · {sec.name}
                      </option>
                    {/each}
                  </optgroup>
                {/if}
              {/each}
            </select>
          </div>
          <div>
            <label for="sched-note-{card.id}" class="block text-[11px] font-medium text-stone-700 mb-1">
              Entry note
            </label>
            <input
              id="sched-note-{card.id}"
              type="text"
              aria-label="Entry note"
              value={schedulePopoverNote}
              oninput={(e) => onSchedulePopoverNoteChange((e.currentTarget as HTMLInputElement).value)}
              placeholder="Optional entry note…"
              class="w-full px-2 py-1.5 text-xs text-stone-900 rounded-lg border border-stone-300 bg-white focus:outline-none focus:border-[var(--accent-primary,#0f766e)] focus:ring-2 focus:ring-[var(--accent-ring,rgba(15,118,110,0.25))]"
            />
          </div>
        {/if}
        <div class="flex justify-end gap-1.5">
          <button
            type="button"
            onclick={onCloseSchedulePopover}
            disabled={schedulingSubmitting}
            class="px-2.5 py-1 text-[11px] font-medium rounded-lg border border-stone-300 text-stone-700 bg-white hover:bg-stone-50 disabled:opacity-50 {transitionClass} {focusBtnClass}"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={!hasScheduleSections || !schedulePopoverSectionId || schedulingSubmitting}
            class="px-3 py-1 text-[11px] font-semibold rounded-lg bg-[var(--accent-primary,#0f766e)] text-white hover:bg-[var(--accent-primary-hover,#115e59)] disabled:opacity-50 {transitionClass} {focusBtnClass}"
          >
            {schedulingSubmitting ? "Adding…" : "Add"}
          </button>
        </div>
      </form>
    {/if}
  {/if}

  {#if !editing && !schedulePopoverOpen && !categoryPopoverOpen}
    <div
      data-testid="card-resize-handle"
      role="separator"
      aria-label="Resize card"
      onpointerdown={(e) => onResizePointerDown(e, card)}
      class="absolute bottom-0 right-0 w-6 h-6 {card.imagePath
        ? 'cursor-nwse-resize'
        : 'cursor-ew-resize'} rounded-br-xl flex items-end justify-end p-1.5 text-stone-500 hover:text-[var(--accent-primary,#0f766e)] {transitionClass} {chromeRevealClass}"
      title={card.imagePath ? "Drag to resize card & image" : "Drag to resize card width"}
    >
      <svg viewBox="0 0 10 10" class="w-2.5 h-2.5" fill="none" aria-hidden="true">
        <path
          d="M9 4L4 9M9 7.5L7.5 9"
          stroke="currentColor"
          stroke-width="1.35"
          stroke-linecap="round"
        />
      </svg>
    </div>
  {/if}
</article>
