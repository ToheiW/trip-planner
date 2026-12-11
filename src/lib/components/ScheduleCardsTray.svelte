<script lang="ts">
  import { untrack } from "svelte";
  import type { Card } from "../domain/types";
  import {
    DEFAULT_TRIP_CURRENCY,
    formatMinorAmount,
    formatPriceRange,
  } from "../domain/budget";
  import { getCategoryColorStyle } from "../domain/categories";
  import { formatDayTabLabel } from "../domain/scheduleFormat";
  import { useVault } from "../state/vaultContext";
  import TravelModeIcon from "./TravelModeIcon.svelte";

  let {
    onDragCardStart,
    onDragCardEnd,
    onQuickScheduleStateChange,
    onError,
  }: {
    onDragCardStart?: (cardId: string) => void;
    onDragCardEnd?: () => void;
    onQuickScheduleStateChange?: (open: boolean) => void;
    onError?: (message: string) => void;
  } = $props();

  const vault = useVault();

  let searchQuery = $state("");
  let unscheduledOnly = $state(false);
  let selectedCategoryFilter = $state<string | "uncategorized" | null>(null);
  let failedThumbPaths = $state<Record<string, boolean>>({});

  let pickerCardId = $state<string | null>(null);
  let pickerPosition = $state<{ top: number; left: number } | null>(null);
  let pickerEl = $state<HTMLDivElement | null>(null);
  let pickerTriggerEl: HTMLButtonElement | null = null;
  let schedulingSectionId = $state<string | null>(null);

  let trip = $derived(vault.activeTrip);
  let currency = $derived(trip?.currency ?? DEFAULT_TRIP_CURRENCY);
  let days = $derived(vault.scheduleDays);
  let categories = $derived(vault.categories);
  let categoryMap = $derived(vault.categoryMap);
  let cardScheduleMap = $derived(vault.cardScheduleMap);

  let unscheduledCount = $derived(
    vault.cards.filter((card) => !cardScheduleMap.has(card.id)).length
  );

  let hasUncategorizedCards = $derived(
    vault.cards.some((card) => card.categoryId === null)
  );

  let hasActiveFilters = $derived(
    searchQuery.trim().length > 0 ||
      unscheduledOnly ||
      selectedCategoryFilter !== null
  );

  // Clear stale category filter if a category was deleted externally or no uncategorized cards remain
  $effect(() => {
    if (selectedCategoryFilter === "uncategorized" && !hasUncategorizedCards) {
      selectedCategoryFilter = null;
      return;
    }
    if (
      selectedCategoryFilter !== null &&
      selectedCategoryFilter !== "uncategorized" &&
      !categories.some((c) => c.id === selectedCategoryFilter)
    ) {
      selectedCategoryFilter = null;
    }
  });

  // Reset transient tray state when switching Trips
  let lastTripId: string | null = untrack(() => vault.activeTripId);
  $effect(() => {
    const currentTripId = vault.activeTripId;
    if (currentTripId === lastTripId) return;
    lastTripId = currentTripId;
    untrack(() => {
      resetFilters();
      failedThumbPaths = {};
      closeQuickSchedule(false);
    });
  });

  // Clear stale quick-schedule popover if its Card was removed externally
  $effect(() => {
    if (pickerCardId !== null && pickerCard === null) {
      closeQuickSchedule(false);
    }
  });

  // Notify ScheduleBoard when quick-schedule popover opens/closes (and on unmount)
  $effect(() => {
    onQuickScheduleStateChange?.(pickerCardId !== null);
    return () => {
      onQuickScheduleStateChange?.(false);
    };
  });

  // Escape, outside-click dismissal, reposition on scroll/resize, and initial focus
  $effect(() => {
    if (!pickerCardId) return;

    queueMicrotask(() => {
      const firstFocusable = pickerEl?.querySelector<HTMLElement>(
        "button:not([disabled])"
      );
      firstFocusable?.focus();
    });

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        closeQuickSchedule(true);
      }
    };

    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (!target) return;
      if (pickerEl?.contains(target) || pickerTriggerEl?.contains(target)) {
        return;
      }
      closeQuickSchedule(false);
    };

    const handleReposition = () => {
      if (!pickerTriggerEl || !pickerTriggerEl.isConnected) {
        closeQuickSchedule(false);
        return;
      }
      updatePickerPosition(pickerTriggerEl);
    };

    window.addEventListener("keydown", handleKeyDown, true);
    window.addEventListener("pointerdown", handlePointerDown);
    window.addEventListener("resize", handleReposition);
    window.addEventListener("scroll", handleReposition, true);
    return () => {
      window.removeEventListener("keydown", handleKeyDown, true);
      window.removeEventListener("pointerdown", handlePointerDown);
      window.removeEventListener("resize", handleReposition);
      window.removeEventListener("scroll", handleReposition, true);
    };
  });

  let filteredCards = $derived.by(() => {
    const query = searchQuery.trim().toLowerCase();
    return vault.cards.filter((card) => {
      if (unscheduledOnly && cardScheduleMap.has(card.id)) {
        return false;
      }
      if (selectedCategoryFilter === "uncategorized") {
        if (card.categoryId !== null) return false;
      } else if (selectedCategoryFilter !== null) {
        if (card.categoryId !== selectedCategoryFilter) return false;
      }
      if (query) {
        const title = (card.title ?? "").toLowerCase();
        const notes = (card.notes ?? "").toLowerCase();
        const url = (card.sourceUrl ?? "").toLowerCase();
        const catName = card.categoryId
          ? (categoryMap.get(card.categoryId)?.name ?? "").toLowerCase()
          : "";
        const locName = (card.location?.name ?? "").toLowerCase();
        const locAddr = (card.location?.address ?? "").toLowerCase();
        if (
          !title.includes(query) &&
          !notes.includes(query) &&
          !url.includes(query) &&
          !catName.includes(query) &&
          !locName.includes(query) &&
          !locAddr.includes(query)
        ) {
          return false;
        }
      }
      return true;
    });
  });

  let pickerCard = $derived(
    pickerCardId ? vault.cards.find((c) => c.id === pickerCardId) ?? null : null
  );

  function getCardTitle(card: Card): string {
    return card.title?.trim() || card.sourceUrl?.trim() || "Untitled Card";
  }

  function resetFilters() {
    searchQuery = "";
    unscheduledOnly = false;
    selectedCategoryFilter = null;
  }

  function updatePickerPosition(trigger: HTMLButtonElement) {
    const rect = trigger.getBoundingClientRect();
    const popoverWidth = 232;
    const popoverMaxHeight = 280;
    const viewportW = typeof window !== "undefined" ? window.innerWidth : 1200;
    const viewportH = typeof window !== "undefined" ? window.innerHeight : 800;

    if (rect.width === 0 && rect.height === 0) {
      pickerPosition = { top: 120, left: 260 };
      return;
    }

    const left = Math.min(
      Math.max(12, rect.right - popoverWidth),
      Math.max(12, viewportW - popoverWidth - 12)
    );
    const fitsBelow = rect.bottom + 6 + popoverMaxHeight <= viewportH;
    const top = fitsBelow
      ? rect.bottom + 6
      : Math.max(12, rect.top - popoverMaxHeight - 6);
    pickerPosition = { top, left };
  }

  function openQuickSchedule(cardId: string, trigger: HTMLButtonElement) {
    if (pickerCardId === cardId) {
      closeQuickSchedule(false);
      return;
    }
    pickerTriggerEl = trigger;
    pickerCardId = cardId;
    updatePickerPosition(trigger);
  }

  function closeQuickSchedule(restoreFocus = false) {
    const trigger = pickerTriggerEl;
    pickerCardId = null;
    pickerPosition = null;
    pickerTriggerEl = null;
    if (restoreFocus) {
      queueMicrotask(() => trigger?.focus());
    }
  }

  async function handleQuickSchedule(cardId: string, sectionId: string) {
    if (schedulingSectionId) return;
    schedulingSectionId = sectionId;
    try {
      await vault.createLinkedEntry({ sectionId, cardId });
      closeQuickSchedule(true);
    } catch (err) {
      onError?.(err instanceof Error ? err.message : String(err));
    } finally {
      schedulingSectionId = null;
    }
  }

  function handleDragStart(event: DragEvent, card: Card) {
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = "copy";
      event.dataTransfer.setData("application/x-trip-card", card.id);
      event.dataTransfer.setData("text/plain", card.id);
    }
    onDragCardStart?.(card.id);
  }

  function handleDragEnd() {
    onDragCardEnd?.();
  }
</script>

<aside
  id="schedule-cards-tray"
  aria-label="Cards tray"
  class="w-[296px] shrink-0 border-r border-[var(--border-subtle)] bg-[var(--surface-sidebar)] flex flex-col min-h-0 select-none"
>
  <div class="p-3 border-b border-[var(--border-subtle)] bg-[var(--surface-sidebar)] space-y-2.5 shrink-0">
    <div class="flex items-center gap-1.5">
      <div class="relative flex-1 min-w-0">
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-3.5 h-3.5 text-[var(--ink-muted)] pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2"
        >
          <circle cx="7.25" cy="7.25" r="4.5" />
          <path d="M10.75 10.75L13.75 13.75" />
        </svg>
        <input
          type="search"
          aria-label="Filter cards"
          bind:value={searchQuery}
          placeholder="Filter cards…"
          class="tp-input h-8 pl-8 pr-7 text-xs"
        />
        {#if searchQuery}
          <button
            type="button"
            aria-label="Clear search"
            onclick={() => (searchQuery = "")}
            class="absolute right-1.5 top-1/2 -translate-y-1/2 w-5 h-5 inline-flex items-center justify-center rounded text-[var(--ink-muted)] hover:text-[var(--ink-primary)] hover:bg-[var(--surface-hover)] cursor-pointer"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              aria-hidden="true"
              class="w-3 h-3"
            >
              <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
            </svg>
          </button>
        {/if}
      </div>

      <button
        type="button"
        aria-pressed={unscheduledOnly}
        onclick={() => (unscheduledOnly = !unscheduledOnly)}
        class="h-8 px-2.5 rounded-lg text-xs font-medium inline-flex items-center gap-1.5 shrink-0 border transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {unscheduledOnly
          ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-ink)]'
          : 'bg-[var(--surface-elevated)] border-[var(--border-default)] text-[var(--ink-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--ink-primary)]'}"
      >
        <span>Unscheduled</span>
        <span class="text-[11px] tabular-nums opacity-80">{unscheduledCount}</span>
      </button>
    </div>

    {#if categories.length > 0 || hasUncategorizedCards}
      <div
        role="group"
        aria-label="Filter tray by category"
        class="flex items-center gap-1.5 overflow-x-auto pb-0.5 tray-chips-scroll"
      >
        <button
          type="button"
          aria-pressed={selectedCategoryFilter === null}
          onclick={() => (selectedCategoryFilter = null)}
          class="h-6 px-2.5 rounded-full text-[11px] font-medium shrink-0 border transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {selectedCategoryFilter === null
            ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-ink)]'
            : 'bg-[var(--surface-elevated)] border-[var(--border-subtle)] text-[var(--ink-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--ink-primary)]'}"
        >
          All
        </button>

        {#each categories as category (category.id)}
          {@const style = getCategoryColorStyle(category.color)}
          {@const active = selectedCategoryFilter === category.id}
          <button
            type="button"
            aria-pressed={active}
            onclick={() =>
              (selectedCategoryFilter = active ? null : category.id)}
            class="h-6 px-2 rounded-full text-[11px] font-medium inline-flex items-center gap-1.5 shrink-0 border transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {active
              ? style.activeChipClass
              : 'bg-[var(--surface-elevated)] border-[var(--border-subtle)] text-[var(--ink-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--ink-primary)]'}"
          >
            <span
              class="w-1.5 h-1.5 rounded-full shrink-0 {style.dotClass}"
              aria-hidden="true"
            ></span>
            <span class="truncate max-w-[120px]">{category.name}</span>
          </button>
        {/each}

        {#if hasUncategorizedCards}
          {@const active = selectedCategoryFilter === "uncategorized"}
          <button
            type="button"
            aria-pressed={active}
            onclick={() =>
              (selectedCategoryFilter = active ? null : "uncategorized")}
            class="h-6 px-2.5 rounded-full text-[11px] font-medium shrink-0 border transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {active
              ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-ink)]'
              : 'bg-[var(--surface-elevated)] border-[var(--border-subtle)] text-[var(--ink-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--ink-primary)]'}"
          >
            Uncategorized
          </button>
        {/if}
      </div>
    {/if}
  </div>

  <div class="flex-1 overflow-y-auto p-2.5 space-y-2">
    {#if vault.cards.length === 0}
      <div class="px-3 py-10 text-center space-y-2.5">
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-7 h-7 text-[var(--ink-muted)] opacity-70 mx-auto"
        >
          <rect x="3" y="4" width="7.5" height="7.5" rx="1.5" />
          <rect x="13.5" y="4" width="7.5" height="5.5" rx="1.5" />
          <rect x="3" y="14.5" width="7.5" height="5.5" rx="1.5" />
          <rect x="13.5" y="12.5" width="7.5" height="7.5" rx="1.5" />
        </svg>
        <p class="text-xs font-medium text-[var(--ink-secondary)]">
          No Cards in this Trip yet
        </p>
        <p class="text-[11px] text-[var(--ink-muted)] leading-relaxed">
          Gather places, links, and photos on your Canvas first, then place them into days here.
        </p>
        <button
          type="button"
          onclick={() => vault.setActiveTab("canvas")}
          class="tp-btn tp-btn-secondary h-7 px-3 text-xs mt-1"
        >
          Go to Canvas
        </button>
      </div>
    {:else if filteredCards.length === 0}
      <div class="px-3 py-10 text-center space-y-2">
        <p class="text-xs font-medium text-[var(--ink-secondary)]">
          No matching Cards
        </p>
        <p class="text-[11px] text-[var(--ink-muted)] leading-relaxed">
          Try clearing your search or category filter to see all Trip Cards.
        </p>
        {#if hasActiveFilters}
          <button
            type="button"
            onclick={resetFilters}
            class="tp-btn tp-btn-secondary h-7 px-3 text-xs mt-1"
          >
            Reset filters
          </button>
        {/if}
      </div>
    {:else}
      <ul class="space-y-2" aria-label="Trip Cards">
        {#each filteredCards as card (card.id)}
          {@const title = getCardTitle(card)}
          {@const category = card.categoryId ? categoryMap.get(card.categoryId) ?? null : null}
          {@const hasPrice =
            card.priceMinMinor !== null &&
            card.priceMinMinor !== undefined &&
            card.priceMaxMinor !== null &&
            card.priceMaxMinor !== undefined}
          {@const priceLabel = hasPrice
            ? formatPriceRange(card.priceMinMinor!, card.priceMaxMinor!, currency)
            : null}
          {@const isFreePrice = hasPrice && card.priceMinMinor === 0 && card.priceMaxMinor === 0}
          {@const priceAriaLabel = hasPrice
            ? isFreePrice
              ? "Price: Free"
              : card.priceMinMinor === card.priceMaxMinor
                ? `Price: ${formatMinorAmount(card.priceMinMinor!, currency)}`
                : `Price: ${formatMinorAmount(card.priceMinMinor!, currency)} to ${formatMinorAmount(card.priceMaxMinor!, currency)}`
            : undefined}
          {@const scheduleSummary = cardScheduleMap.get(card.id) ?? null}
          {@const hasThumb = Boolean(card.imagePath) && !failedThumbPaths[card.imagePath ?? ""]}
          <li>
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              data-testid="tray-card"
              data-tray-card-id={card.id}
              draggable="true"
              ondragstart={(e) => handleDragStart(e, card)}
              ondragend={handleDragEnd}
              class="group rounded-lg bg-[var(--surface-elevated)] border border-[var(--border-subtle)] p-2 shadow-[var(--shadow-xs)] hover:border-[var(--border-strong)] hover:shadow-[var(--shadow-sm)] transition-[border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-grab active:cursor-grabbing flex items-start gap-2.5"
            >
              {#if hasThumb && card.imagePath}
                <div
                  class="w-12 h-12 rounded-md overflow-hidden shrink-0 border border-[var(--border-subtle)] {card.imageFit === 'fit'
                    ? 'bg-[var(--surface-hover)]'
                    : 'bg-[var(--surface-canvas)]'}"
                >
                  <img
                    src={vault.resolveImageSrc(card.imagePath)}
                    alt={title}
                    draggable="false"
                    onerror={() => {
                      if (card.imagePath) failedThumbPaths[card.imagePath] = true;
                    }}
                    class="w-full h-full {card.imageFit === 'fit' ? 'object-contain' : 'object-cover'}"
                  />
                </div>
              {/if}

              <div class="flex-1 min-w-0 space-y-1">
                <div class="flex items-start justify-between gap-1.5">
                  <p
                    class="text-xs font-medium text-[var(--ink-primary)] leading-snug line-clamp-2 break-words"
                    title={title}
                  >
                    {title}
                  </p>
                  <button
                    type="button"
                    aria-label={`Schedule ${title}`}
                    aria-expanded={pickerCardId === card.id}
                    aria-haspopup="dialog"
                    title="Add to Day"
                    onclick={(e) => openQuickSchedule(card.id, e.currentTarget)}
                    class="w-6 h-6 -mt-0.5 -mr-0.5 inline-flex items-center justify-center rounded-md border border-[var(--border-subtle)] bg-[var(--surface-elevated)] text-[var(--ink-secondary)] hover:border-[var(--accent-border)] hover:bg-[var(--accent-soft)] hover:text-[var(--accent-ink)] shrink-0 transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer"
                  >
                    <svg
                      viewBox="0 0 16 16"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="1.75"
                      stroke-linecap="round"
                      aria-hidden="true"
                      class="w-3.5 h-3.5"
                    >
                      <path d="M8 3.5v9M3.5 8h9" />
                    </svg>
                  </button>
                </div>

                {#if category || priceLabel || card.location || scheduleSummary?.badge}
                  <div class="flex flex-wrap items-center gap-1">
                    {#if category}
                      {@const style = getCategoryColorStyle(category.color)}
                      <span
                        class="inline-flex items-center gap-1 h-5 px-2 rounded-full border text-[11px] font-medium max-w-full {style.pillClass}"
                      >
                        <span
                          class="w-1.5 h-1.5 rounded-full shrink-0 {style.dotClass}"
                          aria-hidden="true"
                        ></span>
                        <span class="truncate">{category.name}</span>
                      </span>
                    {/if}

                    {#if priceLabel}
                      <span
                        data-testid="tray-card-price"
                        aria-label={priceAriaLabel}
                        class="inline-flex items-center h-5 px-2 rounded-full border border-[var(--border-default)] bg-[var(--surface-hover)] text-[11px] font-medium tabular-nums shrink-0 {isFreePrice
                          ? 'text-[var(--ink-secondary)]'
                          : 'text-[var(--ink-primary)]'}"
                      >
                        {priceLabel}
                      </span>
                    {/if}

                    {#if card.location}
                      <span
                        data-testid="tray-card-location"
                        title={card.location.address
                          ? `${card.location.name} — ${card.location.address}`
                          : card.location.name}
                        class="inline-flex items-center gap-1 h-5 px-2 rounded-full border border-[var(--border-subtle)] bg-[var(--surface-panel)] text-[11px] font-medium text-[var(--ink-secondary)] max-w-full"
                      >
                        <TravelModeIcon
                          kind="pin"
                          size={11}
                          class="shrink-0 text-[var(--ink-muted)]"
                        />
                        <span class="truncate">{card.location.name}</span>
                      </span>
                    {/if}

                    {#if scheduleSummary?.badge}
                      <span
                        class="inline-flex items-center h-5 px-1.5 rounded-full border border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent-ink)] text-[11px] font-medium tabular-nums"
                      >
                        {scheduleSummary.badge}
                      </span>
                    {/if}
                  </div>
                {/if}
              </div>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</aside>

{#if pickerCard && pickerPosition}
  <div
    bind:this={pickerEl}
    role="dialog"
    aria-label={`Add ${getCardTitle(pickerCard)} to Schedule`}
    class="fixed z-40 w-[232px] max-h-[280px] overflow-y-auto rounded-xl border border-[var(--border-subtle)] bg-[var(--surface-elevated)] p-2 shadow-[var(--shadow-popover)] space-y-1.5"
    style="top: {pickerPosition.top}px; left: {pickerPosition.left}px;"
  >
    <div class="px-1.5 py-1 flex items-center justify-between gap-2 border-b border-[var(--border-subtle)]">
      <span class="text-xs font-semibold text-[var(--ink-primary)] truncate">
        Add to Schedule
      </span>
      <button
        type="button"
        aria-label="Close schedule picker"
        onclick={() => closeQuickSchedule(true)}
        class="w-6 h-6 -mr-1 inline-flex items-center justify-center rounded text-[var(--ink-muted)] hover:text-[var(--ink-primary)] hover:bg-[var(--surface-hover)] cursor-pointer"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          aria-hidden="true"
          class="w-3 h-3"
        >
          <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
        </svg>
      </button>
    </div>

    {#if days.length === 0}
      <p class="px-2 py-2 text-xs text-[var(--ink-muted)]">No days available.</p>
    {:else}
      <div class="space-y-1">
        {#each days as day, dayIndex (day.id)}
          {@const dayLabel = formatDayTabLabel(dayIndex, trip?.startDate ?? null)}
          {@const hasCustom = !(day.sections.length === 1 && day.sections[0].isDefaultAllDay)}
          {#if !hasCustom && day.sections[0]}
            {@const allDaySec = day.sections[0]}
            <button
              type="button"
              disabled={schedulingSectionId !== null}
              onclick={() => void handleQuickSchedule(pickerCard.id, allDaySec.id)}
              class="w-full text-left px-2.5 py-1.5 rounded-lg text-xs font-medium text-[var(--ink-primary)] hover:bg-[var(--accent-soft)] hover:text-[var(--accent-ink)] disabled:opacity-50 transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer tabular-nums"
            >
              {dayLabel}
            </button>
          {:else}
            <div class="pt-1 first:pt-0">
              <div class="px-2 py-0.5 text-[11px] font-semibold text-[var(--ink-muted)] tabular-nums">
                {dayLabel}
              </div>
              <div class="space-y-0.5 mt-0.5">
                {#each day.sections as section (section.id)}
                  <button
                    type="button"
                    disabled={schedulingSectionId !== null}
                    onclick={() => void handleQuickSchedule(pickerCard.id, section.id)}
                    class="w-full text-left px-2.5 py-1.5 rounded-lg text-xs text-[var(--ink-secondary)] hover:bg-[var(--accent-soft)] hover:text-[var(--accent-ink)] disabled:opacity-50 transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer flex items-center justify-between gap-2"
                  >
                    <span class="truncate">{section.name}</span>
                    <span class="text-[11px] text-[var(--ink-muted)] tabular-nums">
                      {section.entries.length}
                    </span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .tray-chips-scroll {
    scrollbar-width: none;
  }
  .tray-chips-scroll::-webkit-scrollbar {
    display: none;
  }
</style>
