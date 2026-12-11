<script lang="ts">
  import {
    DEFAULT_TRIP_CURRENCY,
    formatPriceRange,
    resolveEffectiveEntryPrice,
  } from "../domain/budget";
  import { getCategoryColorStyle } from "../domain/categories";
  import { buildAppleMapsUrl } from "../domain/location";
  import type { MapMarkerItem, MapScheduledOccurrence } from "../domain/mapProjection";
  import type { MapScopeFilter } from "../domain/types";
  import { useVault } from "../state/vaultContext";
  import TravelModeIcon from "./TravelModeIcon.svelte";

  interface Props {
    item: MapMarkerItem;
    scopeLabel: string;
    listCount: number;
    scopeFilter: MapScopeFilter;
    onBack: () => void;
    onScheduled?: (dayId: string, markerId: string) => void;
  }

  let {
    item,
    scopeLabel,
    listCount,
    scopeFilter,
    onBack,
    onScheduled,
  }: Props = $props();

  const vault = useVault();

  let addToDayOpen = $state(false);
  let schedulingSectionId = $state<string | null>(null);
  let scheduleError = $state<string | null>(null);

  // Reset inline Add to Day accordion when switching to another marker
  $effect(() => {
    void item.id;
    addToDayOpen = false;
    schedulingSectionId = null;
    scheduleError = null;
  });

  let currency = $derived(vault.activeTrip?.currency ?? DEFAULT_TRIP_CURRENCY);

  let categoryStyle = $derived(
    item.categoryColor ? getCategoryColorStyle(item.categoryColor) : null,
  );

  let priceLabel = $derived.by((): string | null => {
    if (item.kind === "card" && item.card) {
      if (
        item.card.priceMinMinor !== null &&
        item.card.priceMinMinor !== undefined &&
        item.card.priceMaxMinor !== null &&
        item.card.priceMaxMinor !== undefined
      ) {
        return formatPriceRange(
          item.card.priceMinMinor,
          item.card.priceMaxMinor,
          currency,
        );
      }
      return null;
    }
    if (item.entry) {
      const effective = resolveEffectiveEntryPrice(item.entry);
      if (effective.range) {
        return formatPriceRange(
          effective.range.minMinor,
          effective.range.maxMinor,
          currency,
        );
      }
    }
    return null;
  });

  let allOccurrences = $derived.by((): MapScheduledOccurrence[] => {
    if (item.kind === "card" && item.cardId) {
      const list: MapScheduledOccurrence[] = [];
      vault.scheduleDays.forEach((day, dayIndex) => {
        for (const section of day.sections) {
          for (const entry of section.entries) {
            if (entry.cardId === item.cardId) {
              list.push({
                dayId: day.id,
                dayIndex,
                sectionId: section.id,
                sectionName: section.name,
                entryId: entry.id,
              });
            }
          }
        }
      });
      return list;
    }
    return item.occurrences;
  });

  let notes = $derived.by((): string | null => {
    const raw = item.kind === "card" ? item.card?.notes : item.entry?.notes;
    const trimmed = raw?.trim();
    return trimmed ? raw! : null;
  });

  let imageSrc = $derived(
    item.kind === "card" && item.card?.imagePath
      ? vault.resolveImageSrc(item.card.imagePath)
      : null,
  );

  let canJumpToCanvas = $derived(item.kind === "card" && item.cardId !== null);
  let canJumpToSchedule = $derived(allOccurrences.length > 0);

  function resolveJumpOccurrence(): MapScheduledOccurrence | null {
    if (allOccurrences.length === 0) return null;
    if (scopeFilter !== "all" && scopeFilter !== "unscheduled") {
      const inActiveDay = allOccurrences.find((occ) => occ.dayId === scopeFilter);
      if (inActiveDay) return inActiveDay;
    }
    return allOccurrences[0];
  }

  function handleJumpToCanvas() {
    if (!item.cardId) return;
    vault.jumpToCanvasCard(item.cardId);
  }

  function handleJumpToSchedule() {
    const target = resolveJumpOccurrence();
    if (!target) return;
    vault.jumpToScheduleEntry(target.dayId, target.entryId);
  }

  function handleOpenInAppleMaps() {
    void vault
      .openExternalUrl(buildAppleMapsUrl(item.location))
      .catch(vault.reportError.bind(vault));
  }

  async function handleScheduleToSection(dayId: string, sectionId: string) {
    if (!item.cardId || schedulingSectionId !== null) return;
    schedulingSectionId = sectionId;
    scheduleError = null;
    try {
      const markerId = item.id;
      await vault.createLinkedEntry({
        sectionId,
        cardId: item.cardId,
      });
      addToDayOpen = false;
      onScheduled?.(dayId, markerId);
    } catch (err) {
      scheduleError = err instanceof Error ? err.message : String(err);
    } finally {
      schedulingSectionId = null;
    }
  }
</script>

<div
  data-testid="map-inspector"
  class="flex flex-col flex-1 min-h-0 bg-[var(--surface-sidebar)]"
>
  <div
    class="px-2.5 py-2 border-b border-[var(--border-subtle)] bg-[var(--surface-sidebar)] flex items-center shrink-0"
  >
    <button
      type="button"
      onclick={onBack}
      class="tp-btn tp-btn-ghost h-7 px-2 text-xs font-medium text-[var(--ink-secondary)] hover:text-[var(--ink-primary)] inline-flex items-center gap-1.5 min-w-0 max-w-full"
    >
      <svg
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
        class="w-3.5 h-3.5 shrink-0"
      >
        <path d="M10 3.5L5.5 8 10 12.5" />
      </svg>
      <span class="truncate tabular-nums">Back to {scopeLabel} ({listCount})</span>
    </button>
  </div>

  <div class="flex-1 overflow-y-auto min-h-0">
    {#if imageSrc}
      <div
        data-testid="map-inspector-cover"
        class="aspect-video w-full overflow-hidden border-b border-[var(--border-subtle)] bg-[var(--surface-toolbar)]"
      >
        <img
          src={imageSrc}
          alt={item.title}
          class="w-full h-full {item.card?.imageFit === 'fit'
            ? 'object-contain'
            : 'object-cover'}"
        />
      </div>
    {/if}

    <div class="p-3.5 space-y-3">
      <div class="space-y-2">
        <h2
          class="text-sm font-semibold tracking-[-0.01em] text-[var(--ink-primary)] leading-snug break-words select-text"
        >
          {item.title}
        </h2>

        {#if (item.categoryName && categoryStyle) || priceLabel}
          <div class="flex flex-wrap items-center gap-1.5">
            {#if item.categoryName && categoryStyle}
              <span
                data-testid="map-inspector-category"
                class="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full border text-[11px] font-medium {categoryStyle.pillClass}"
              >
                <span
                  class="w-1.5 h-1.5 rounded-full shrink-0 {categoryStyle.dotClass}"
                  aria-hidden="true"
                ></span>
                <span class="truncate max-w-[180px]">{item.categoryName}</span>
              </span>
            {/if}

            {#if priceLabel}
              <span
                data-testid="map-inspector-price"
                class="inline-flex items-center px-2 py-0.5 rounded-full border border-[var(--border-subtle)] bg-[var(--surface-elevated)] text-[11px] font-medium text-[var(--ink-secondary)] tabular-nums"
              >
                {priceLabel}
              </span>
            {/if}
          </div>
        {/if}
      </div>

      <div data-testid="map-inspector-schedule" class="space-y-2">
        <div class="flex flex-wrap items-center gap-1.5">
          {#if allOccurrences.length > 0}
            {#each allOccurrences as occ (occ.entryId)}
              <span
                class="inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-medium tabular-nums bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-ink)]"
              >
                Day {occ.dayIndex + 1} · {occ.sectionName}
              </span>
            {/each}
          {:else}
            <span
              class="inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-medium bg-[var(--surface-toolbar)] border border-[var(--border-subtle)] text-[var(--ink-muted)]"
            >
              Unscheduled
            </span>
          {/if}
        </div>

        {#if item.kind === "card" && item.cardId !== null && vault.scheduleDays.length > 0}
          <div>
            <button
              type="button"
              aria-expanded={addToDayOpen}
              aria-controls="map-inspector-add-to-day-picker"
              onclick={() => {
                addToDayOpen = !addToDayOpen;
                scheduleError = null;
              }}
              class="tp-btn tp-btn-secondary w-full h-7 px-2.5 text-xs justify-between"
            >
              <span>Add to Day…</span>
              <svg
                viewBox="0 0 16 16"
                fill="none"
                stroke="currentColor"
                stroke-width="1.6"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
                class="w-3.5 h-3.5 transition-transform duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {addToDayOpen
                  ? 'rotate-180'
                  : ''}"
              >
                <path d="M4 6l4 4 4-4" />
              </svg>
            </button>

            {#if addToDayOpen}
              <div
                id="map-inspector-add-to-day-picker"
                data-testid="map-inspector-add-to-day-picker"
                class="mt-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--surface-elevated)] p-2 space-y-2"
              >
                {#if scheduleError}
                  <p
                    role="alert"
                    class="text-[11px] text-[var(--danger-ink)] bg-[var(--danger-soft)] border border-[var(--danger-border)] rounded-md px-2 py-1"
                  >
                    {scheduleError}
                  </p>
                {/if}

                {#each vault.scheduleDays as day, dayIndex (day.id)}
                  <div class="space-y-1">
                    <div
                      class="text-[11px] font-semibold text-[var(--ink-secondary)] tabular-nums px-1"
                    >
                      Day {dayIndex + 1}
                    </div>
                    <div class="flex flex-wrap gap-1">
                      {#each day.sections as section (section.id)}
                        <button
                          type="button"
                          disabled={schedulingSectionId !== null}
                          aria-label={`Add to Day ${dayIndex + 1} · ${section.name}`}
                          onclick={() =>
                            void handleScheduleToSection(day.id, section.id)}
                          class="tp-btn tp-btn-ghost h-6 px-2 text-[11px] border border-[var(--border-subtle)] bg-[var(--surface-toolbar)] hover:bg-[var(--accent-soft)] hover:border-[var(--accent-border)] hover:text-[var(--accent-ink)]"
                        >
                          {section.name}
                        </button>
                      {/each}
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <div
        data-testid="map-inspector-location"
        class="rounded-lg border border-[var(--border-subtle)] bg-[var(--surface-elevated)]/80 p-2.5 space-y-1"
      >
        <div class="flex items-start gap-1.5">
          <TravelModeIcon
            kind="pin"
            size={13}
            class="mt-0.5 shrink-0 text-[var(--accent)]"
          />
          <span
            class="text-xs font-medium text-[var(--ink-primary)] leading-snug break-words select-text"
          >
            {item.location.name}
          </span>
        </div>

        {#if item.location.address}
          <p
            class="pl-[18px] text-[11px] text-[var(--ink-secondary)] leading-relaxed break-words select-text"
          >
            {item.location.address}
          </p>
        {/if}

        <p
          data-testid="map-inspector-coords"
          class="pl-[18px] text-[11px] text-[var(--ink-muted)] tabular-nums select-text"
        >
          {item.location.latitude.toFixed(5)}, {item.location.longitude.toFixed(5)}
        </p>
      </div>

      {#if notes}
        <div data-testid="map-inspector-notes" class="space-y-1">
          <div class="text-[11px] font-medium text-[var(--ink-muted)]">
            Notes
          </div>
          <p
            class="text-xs text-[var(--ink-secondary)] whitespace-pre-wrap break-words select-text leading-relaxed"
          >
            {notes}
          </p>
        </div>
      {/if}
    </div>
  </div>

  <div
    data-testid="map-inspector-actions"
    class="p-2.5 border-t border-[var(--border-subtle)] bg-[var(--surface-sidebar)] space-y-1.5 shrink-0"
  >
    {#if canJumpToCanvas || canJumpToSchedule}
      <div
        class="grid gap-1.5 {canJumpToCanvas && canJumpToSchedule
          ? 'grid-cols-2'
          : 'grid-cols-1'}"
      >
        {#if canJumpToCanvas}
          <button
            type="button"
            onclick={handleJumpToCanvas}
            class="tp-btn tp-btn-secondary h-8 px-2 text-xs justify-center"
          >
            Jump to Canvas
          </button>
        {/if}
        {#if canJumpToSchedule}
          <button
            type="button"
            onclick={handleJumpToSchedule}
            class="tp-btn tp-btn-secondary h-8 px-2 text-xs justify-center"
          >
            Jump to Schedule
          </button>
        {/if}
      </div>
    {/if}

    <button
      type="button"
      onclick={handleOpenInAppleMaps}
      class="tp-btn tp-btn-ghost w-full h-8 px-2.5 text-xs justify-center gap-1.5 border border-[var(--border-subtle)] bg-[var(--surface-elevated)]/70"
    >
      <TravelModeIcon kind="external-link" size={12} />
      <span>Open in Apple Maps</span>
    </button>
  </div>
</div>
