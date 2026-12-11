<script lang="ts">
  import { getCategoryColorStyle } from "../domain/categories";
  import type { MapMarkerItem } from "../domain/mapProjection";
  import type { MapStyle } from "../domain/types";

  interface Props {
    markers: readonly MapMarkerItem[];
    mapStyle: MapStyle;
    selectedMarkerId: string | null;
    onSelectMarker: (markerId: string) => void;
    onBackgroundClick: () => void;
  }

  let {
    markers,
    mapStyle,
    selectedMarkerId,
    onSelectMarker,
    onBackgroundClick,
  }: Props = $props();

  const STYLE_LABELS: Record<MapStyle, string> = {
    standard: "Standard",
    satellite: "Satellite",
    hybrid: "Hybrid",
  };
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  data-testid="map-stub-surface"
  data-map-style={mapStyle}
  aria-label="Interactive map preview"
  onclick={(e) => {
    if (e.target === e.currentTarget) {
      onBackgroundClick();
    }
  }}
  class="w-full h-full flex flex-col justify-between p-5 select-none"
  style="background-image: radial-gradient(var(--canvas-dot) 1px, transparent 1px); background-size: 20px 20px;"
>
  <div class="flex items-center justify-between gap-3 pointer-events-none">
    <span
      class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-[var(--surface-elevated)] border border-[var(--border-subtle)] text-[11px] font-medium text-[var(--ink-secondary)] shadow-[var(--shadow-xs)]"
    >
      <span class="w-1.5 h-1.5 rounded-full bg-[var(--accent)]" aria-hidden="true"></span>
      <span>{STYLE_LABELS[mapStyle]} Map</span>
      <span class="text-[var(--ink-muted)] tabular-nums">
        · {markers.length} {markers.length === 1 ? "marker" : "markers"}
      </span>
    </span>
  </div>

  <div
    class="flex-1 flex flex-wrap content-center justify-center gap-2.5 py-6"
    onclick={(e) => {
      if (e.target === e.currentTarget) {
        onBackgroundClick();
      }
    }}
  >
    {#each markers as marker (marker.id)}
      {@const isSelected = selectedMarkerId === marker.id}
      {@const dotClass = marker.categoryColor
        ? getCategoryColorStyle(marker.categoryColor).dotClass
        : "bg-stone-500"}
      <button
        type="button"
        data-marker-id={marker.id}
        data-scheduled={marker.scheduled ? "true" : "false"}
        aria-pressed={isSelected}
        onclick={(e) => {
          e.stopPropagation();
          onSelectMarker(marker.id);
        }}
        class="inline-flex items-center gap-2 px-3 py-1.5 rounded-full text-xs border transition-[transform,box-shadow,border-color,background-color] duration-150 ease-[var(--ease-out-expo)] motion-safe:hover:-translate-y-0.5 {isSelected
          ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent-ink)] font-semibold shadow-[var(--shadow-sm)] ring-2 ring-[var(--accent-ring)]'
          : marker.scheduled
            ? 'bg-[var(--surface-elevated)] border-[var(--border-default)] text-[var(--ink-primary)] font-medium shadow-[var(--shadow-xs)] hover:border-[var(--border-strong)]'
            : 'bg-[var(--surface-toolbar)] border-dashed border-[var(--border-strong)] text-[var(--ink-secondary)] font-medium hover:bg-[var(--surface-elevated)]'}"
      >
        {#if marker.glyphText}
          <span
            class="min-w-4 h-4 px-1 rounded-full text-[10px] font-semibold text-white inline-flex items-center justify-center tabular-nums {dotClass}"
          >
            {marker.glyphText}
          </span>
        {:else}
          <span class="w-2.5 h-2.5 rounded-full shrink-0 {dotClass}" aria-hidden="true"></span>
        {/if}
        <span class="max-w-[180px] truncate">{marker.title}</span>
      </button>
    {/each}
  </div>

  <div class="text-center text-[11px] text-[var(--ink-muted)] pointer-events-none">
    Native Apple Maps renders on macOS desktop builds.
  </div>
</div>
