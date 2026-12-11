<script lang="ts">
  import { getCategoryColorStyle } from "../domain/categories";
  import { formatRouteLabel, TRAVEL_MODE_LABELS } from "../domain/location";
  import {
    makeMapRouteLegId,
    type MapDayStopItem,
    type MapMarkerItem,
  } from "../domain/mapProjection";
  import type { DayTravelSummary, DistanceUnit, TravelLeg } from "../domain/types";
  import TravelModeIcon from "./TravelModeIcon.svelte";

  interface Props {
    stops: readonly MapDayStopItem[];
    dayTravelSummary: DayTravelSummary | null;
    distanceUnit: DistanceUnit;
    routesPausedByCategoryFilter: boolean;
    selectedMarkerId: string | null;
    focusedLegId: string | null;
    onSelectStop: (marker: MapMarkerItem) => void;
    onSelectLeg: (leg: TravelLeg) => void;
    onClearSelection: () => void;
  }

  let {
    stops,
    dayTravelSummary,
    distanceUnit,
    routesPausedByCategoryFilter,
    selectedMarkerId,
    focusedLegId,
    onSelectStop,
    onSelectLeg,
    onClearSelection,
  }: Props = $props();

  let rowEls = $state<Record<string, HTMLButtonElement | null>>({});

  let legByToEntryId = $derived.by(() => {
    const map = new Map<string, TravelLeg>();
    if (!dayTravelSummary) return map;
    for (const leg of dayTravelSummary.legs) {
      map.set(leg.toEntryId, leg);
    }
    return map;
  });

  function handleStopKeyDown(event: KeyboardEvent, index: number) {
    if (stops.length === 0) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      const next = stops[(index + 1) % stops.length];
      rowEls[next.entryId]?.focus();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      const prev = stops[(index - 1 + stops.length) % stops.length];
      rowEls[prev.entryId]?.focus();
    } else if (event.key === "Home") {
      event.preventDefault();
      rowEls[stops[0].entryId]?.focus();
    } else if (event.key === "End") {
      event.preventDefault();
      rowEls[stops[stops.length - 1].entryId]?.focus();
    } else if (event.key === "Enter") {
      event.preventDefault();
      const current = stops[index];
      if (current) onSelectStop(current.marker);
    } else if (event.key === "Escape") {
      event.preventDefault();
      onClearSelection();
    }
  }
</script>

<div role="listbox" aria-label="Day chronological stops" class="space-y-0.5">
  {#each stops as stop, index (stop.entryId)}
    {@const incomingLeg =
      index > 0 && !routesPausedByCategoryFilter
        ? (legByToEntryId.get(stop.entryId) ?? null)
        : null}

    {#if incomingLeg}
      {@const legId = makeMapRouteLegId(
        incomingLeg.dayId,
        incomingLeg.fromEntryId,
        incomingLeg.toEntryId,
      )}
      {@const isFocused = focusedLegId === legId}
      {@const legLabel = formatRouteLabel(
        incomingLeg.distanceMeters,
        incomingLeg.durationSeconds,
        distanceUnit,
        incomingLeg.isEstimate,
        incomingLeg.isSameSpot,
      )}
      {@const isDashedVisual =
        !incomingLeg.isSameSpot &&
        (incomingLeg.isEstimate || incomingLeg.travelMode === "transit")}
      <div class="relative flex items-center justify-center py-1">
        <span
          aria-hidden="true"
          class="pointer-events-none absolute top-0 bottom-0 left-[22px] w-px bg-[var(--border-default)]"
        ></span>
        <button
          type="button"
          data-testid="map-travel-leg"
          data-leg-id={legId}
          data-leg-mode={incomingLeg.travelMode}
          data-leg-same-spot={incomingLeg.isSameSpot ? "true" : "false"}
          data-leg-estimate={incomingLeg.isEstimate ? "true" : "false"}
          aria-pressed={isFocused}
          aria-label={`Focus ${TRAVEL_MODE_LABELS[incomingLeg.travelMode]} travel leg from ${incomingLeg.fromTitle} to ${incomingLeg.toTitle}: ${legLabel}`}
          onclick={() => onSelectLeg(incomingLeg)}
          class="relative z-10 inline-flex items-center gap-1 h-5 px-2 rounded-full border text-[11px] font-medium tabular-nums transition-[background-color,border-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1 {isFocused
            ? 'bg-[var(--accent-soft)] border-[#0d9488] text-[var(--accent-ink)] font-semibold shadow-[var(--shadow-xs)] ring-1 ring-[#0d9488]/30'
            : incomingLeg.isSameSpot
              ? 'bg-[var(--surface-toolbar)] border-[var(--border-subtle)] text-[var(--ink-muted)] hover:border-[var(--border-strong)] hover:text-[var(--ink-secondary)]'
              : isDashedVisual
                ? 'bg-[var(--surface-elevated)]/90 border-dashed border-[var(--border-strong)] text-[var(--ink-secondary)] hover:border-[var(--accent-border)] hover:text-[var(--ink-primary)]'
                : 'bg-[var(--surface-elevated)] border-[var(--border-default)] text-[var(--ink-primary)] hover:border-[var(--accent-border)] hover:bg-[var(--surface-hover)]/60'}"
        >
          {#if !incomingLeg.isSameSpot}
            <TravelModeIcon kind={incomingLeg.travelMode} size={11} class="shrink-0 opacity-85" />
          {/if}
          <span>{legLabel}</span>
        </button>
      </div>
    {/if}

    {@const isSelected = selectedMarkerId === stop.markerId}
    {@const dotClass = stop.categoryColor
      ? getCategoryColorStyle(stop.categoryColor).dotClass
      : "bg-stone-500"}
    <button
      bind:this={rowEls[stop.entryId]}
      type="button"
      role="option"
      data-testid="map-day-stop-row"
      data-stop-number={stop.stopNumber}
      data-marker-id={stop.markerId}
      aria-selected={isSelected}
      onclick={() => onSelectStop(stop.marker)}
      onkeydown={(e) => handleStopKeyDown(e, index)}
      class="w-full text-left px-2.5 py-2 rounded-lg border transition-[background-color,border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {isSelected
        ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] shadow-[var(--shadow-xs)]'
        : 'bg-[var(--surface-elevated)]/70 border-transparent hover:bg-[var(--surface-hover)]'}"
    >
      <div class="flex items-start justify-between gap-2">
        <div class="flex items-center gap-2 min-w-0">
          <span
            class="min-w-5 h-5 px-1 rounded-full text-[11px] font-bold text-white inline-flex items-center justify-center shrink-0 tabular-nums {dotClass}"
          >
            {stop.stopNumber}
          </span>
          <span
            class="text-xs font-medium truncate {isSelected
              ? 'text-[var(--accent-ink)]'
              : 'text-[var(--ink-primary)]'}"
          >
            {stop.title}
          </span>
        </div>

        {#if !stop.isDefaultAllDay}
          <span
            class="text-[10px] font-medium px-1.5 py-0.5 rounded-full shrink-0 max-w-[92px] truncate {isSelected
              ? 'bg-[var(--surface-elevated)] text-[var(--accent-ink)] border border-[var(--accent-border)]'
              : 'bg-[var(--surface-hover)] text-[var(--ink-secondary)]'}"
          >
            {stop.sectionName}
          </span>
        {/if}
      </div>

      {#if stop.location.address || stop.location.name !== stop.title}
        <p class="mt-0.5 pl-7 text-[11px] text-[var(--ink-muted)] truncate">
          {stop.location.address ?? stop.location.name}
        </p>
      {/if}
    </button>
  {/each}
</div>
