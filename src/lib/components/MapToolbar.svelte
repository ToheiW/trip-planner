<script lang="ts">
  import { getCategoryColorStyle } from "../domain/categories";
  import type {
    Category,
    MapCategoryFilter,
    MapScopeFilter,
    MapStyle,
    ScheduleDay,
  } from "../domain/types";
  import TravelModeIcon from "./TravelModeIcon.svelte";

  interface Props {
    panelCollapsed: boolean;
    onTogglePanel: () => void;
    scheduleDays: readonly ScheduleDay[];
    categories: readonly Category[];
    scopeFilter: MapScopeFilter;
    onScopeChange: (scope: MapScopeFilter) => void;
    categoryFilter: MapCategoryFilter;
    onCategoryChange: (filter: MapCategoryFilter) => void;
    scopeItemCount: number;
    categoryCounts: ReadonlyMap<string, number>;
    uncategorizedCount: number;
    routesEnabled: boolean;
    routesDisabled: boolean;
    routesTooltip: string;
    onToggleRoutes: () => void;
    mapStyle: MapStyle;
    onMapStyleChange: (style: MapStyle) => void;
    canFitAll: boolean;
    onFitAll: () => void;
  }

  let {
    panelCollapsed,
    onTogglePanel,
    scheduleDays,
    categories,
    scopeFilter,
    onScopeChange,
    categoryFilter,
    onCategoryChange,
    scopeItemCount,
    categoryCounts,
    uncategorizedCount,
    routesEnabled,
    routesDisabled,
    routesTooltip,
    onToggleRoutes,
    mapStyle,
    onMapStyleChange,
    canFitAll,
    onFitAll,
  }: Props = $props();

  const MAP_STYLES: ReadonlyArray<{ value: MapStyle; label: string }> = [
    { value: "standard", label: "Standard" },
    { value: "satellite", label: "Satellite" },
    { value: "hybrid", label: "Hybrid" },
  ];

  const chipBaseClass =
    "h-7 px-2.5 rounded-full text-[11px] font-medium inline-flex items-center gap-1.5 whitespace-nowrap shrink-0 border transition-[background-color,border-color,color,transform] duration-150 ease-[var(--ease-out-expo)] motion-safe:active:scale-[0.98] motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1";

  function toggleCategory(target: string | "uncategorized") {
    onCategoryChange(categoryFilter === target ? null : target);
  }
</script>

<div
  class="min-h-11 px-3 py-1.5 border-b border-[var(--border-subtle)] bg-[var(--surface-toolbar)] flex items-center justify-between gap-2 shrink-0 select-none min-w-0 overflow-hidden"
  role="toolbar"
  aria-label="Map Toolbar"
>
  <!-- Left cluster: panel toggle + Scope/Day strip -->
  <div class="flex items-center gap-2 min-w-0 shrink">
    <button
      type="button"
      onclick={onTogglePanel}
      aria-label={panelCollapsed ? "Expand locations panel" : "Collapse locations panel"}
      aria-pressed={!panelCollapsed}
      title={panelCollapsed ? "Show locations panel" : "Hide locations panel"}
      class="tp-btn tp-btn-secondary w-8 h-8 p-0 shrink-0"
    >
      <svg
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
        class="w-[15px] h-[15px]"
      >
        <rect x="2" y="2.5" width="12" height="11" rx="2" />
        <line x1="6" y1="2.5" x2="6" y2="13.5" />
        {#if panelCollapsed}
          <polyline points="8.75,6.25 10.5,8 8.75,9.75" />
        {:else}
          <polyline points="10.5,6.25 8.75,8 10.5,9.75" />
        {/if}
      </svg>
    </button>

    <div
      role="group"
      aria-label="Filter by scope or day"
      class="inline-flex items-center gap-0.5 p-0.5 h-8 rounded-lg bg-[var(--surface-hover)] border border-[var(--border-subtle)] overflow-x-auto min-w-0 max-w-[200px] lg:max-w-[260px] xl:max-w-[340px]"
    >
      <button
        type="button"
        aria-pressed={scopeFilter === "all"}
        onclick={() => onScopeChange("all")}
        class="h-7 px-2.5 rounded-md text-[11px] whitespace-nowrap shrink-0 transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {scopeFilter === 'all'
          ? 'bg-[var(--surface-elevated)] text-[var(--ink-primary)] font-semibold shadow-[var(--shadow-xs)]'
          : 'text-[var(--ink-secondary)] font-medium hover:text-[var(--ink-primary)]'}"
      >
        All
      </button>

      <button
        type="button"
        aria-pressed={scopeFilter === "unscheduled"}
        onclick={() => onScopeChange("unscheduled")}
        class="h-7 px-2.5 rounded-md text-[11px] whitespace-nowrap shrink-0 transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {scopeFilter === 'unscheduled'
          ? 'bg-[var(--surface-elevated)] text-[var(--ink-primary)] font-semibold shadow-[var(--shadow-xs)]'
          : 'text-[var(--ink-secondary)] font-medium hover:text-[var(--ink-primary)]'}"
      >
        Unscheduled
      </button>

      {#each scheduleDays as day, index (day.id)}
        {@const isActive = scopeFilter === day.id}
        <button
          type="button"
          aria-pressed={isActive}
          onclick={() => onScopeChange(day.id)}
          class="h-7 px-2.5 rounded-md text-[11px] tabular-nums whitespace-nowrap shrink-0 transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {isActive
            ? 'bg-[var(--surface-elevated)] text-[var(--ink-primary)] font-semibold shadow-[var(--shadow-xs)]'
            : 'text-[var(--ink-secondary)] font-medium hover:text-[var(--ink-primary)]'}"
        >
          Day {index + 1}
        </button>
      {/each}
    </div>
  </div>

  <div class="w-px h-5 bg-[var(--border-subtle)] shrink-0" aria-hidden="true"></div>

  <!-- Middle cluster: Category filter chips -->
  <div
    role="group"
    aria-label="Filter by category"
    class="min-w-0 flex-1 overflow-x-auto flex items-center gap-1.5 py-0.5"
  >
    <button
      type="button"
      aria-pressed={categoryFilter === null}
      onclick={() => onCategoryChange(null)}
      class="{chipBaseClass} {categoryFilter === null
        ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-ink)]'
        : 'bg-[var(--surface-elevated)] border-[var(--border-control)] text-[var(--ink-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--ink-primary)]'}"
    >
      <span>All</span>
      {#if scopeItemCount > 0}
        <span class="tabular-nums opacity-75">{scopeItemCount}</span>
      {/if}
    </button>

    {#each categories as cat (cat.id)}
      {@const style = getCategoryColorStyle(cat.color)}
      {@const isActive = categoryFilter === cat.id}
      {@const count = categoryCounts.get(cat.id) ?? 0}
      <button
        type="button"
        aria-pressed={isActive}
        onclick={() => toggleCategory(cat.id)}
        class="{chipBaseClass} {isActive
          ? style.activeChipClass
          : 'bg-[var(--surface-elevated)] border-[var(--border-control)] text-[var(--ink-primary)] hover:bg-[var(--surface-hover)]'}"
      >
        <span class="w-1.5 h-1.5 rounded-full shrink-0 {style.dotClass}" aria-hidden="true"></span>
        <span>{cat.name}</span>
        <span class="tabular-nums opacity-70">{count}</span>
      </button>
    {/each}

    {#if uncategorizedCount > 0}
      {@const isUncatActive = categoryFilter === "uncategorized"}
      <button
        type="button"
        aria-pressed={isUncatActive}
        onclick={() => toggleCategory("uncategorized")}
        class="{chipBaseClass} {isUncatActive
          ? 'bg-stone-200/90 border-stone-400 text-stone-950'
          : 'bg-[var(--surface-elevated)] border-[var(--border-control)] text-[var(--ink-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--ink-primary)]'}"
      >
        <span class="w-1.5 h-1.5 rounded-full shrink-0 bg-stone-500" aria-hidden="true"></span>
        <span>Uncategorized</span>
        <span class="tabular-nums opacity-75">{uncategorizedCount}</span>
      </button>
    {/if}
  </div>

  <!-- Right cluster: strictly inline Routes toggle + Map Style + Fit All (zero popovers) -->
  <div class="flex items-center gap-2 shrink-0">
    <button
      type="button"
      data-testid="map-routes-toggle"
      disabled={routesDisabled}
      aria-pressed={routesEnabled && !routesDisabled}
      title={routesTooltip}
      onclick={onToggleRoutes}
      class="h-8 px-2.5 rounded-full text-[11px] font-medium inline-flex items-center gap-1.5 whitespace-nowrap shrink-0 border transition-[background-color,border-color,color,opacity,transform] duration-150 ease-[var(--ease-out-expo)] motion-safe:active:scale-[0.98] motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring-focus,#0f766e)] focus-visible:ring-offset-1 {routesDisabled
        ? 'bg-[var(--surface-toolbar)] border-[var(--border-subtle)] text-[var(--ink-muted)] opacity-55 cursor-not-allowed'
        : routesEnabled
          ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-ink)]'
          : 'bg-[var(--surface-elevated)] border-[var(--border-control)] text-[var(--ink-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--ink-primary)]'}"
    >
      <TravelModeIcon kind="route" size={13} class="shrink-0" />
      <span>Routes</span>
    </button>

    <div
      role="group"
      aria-label="Map style"
      class="inline-flex items-center gap-0.5 p-0.5 h-8 rounded-lg bg-[var(--surface-hover)] border border-[var(--border-subtle)] shrink-0"
    >
      {#each MAP_STYLES as option (option.value)}
        {@const isActive = mapStyle === option.value}
        <button
          type="button"
          aria-pressed={isActive}
          onclick={() => onMapStyleChange(option.value)}
          class="h-7 px-2 rounded-md text-[11px] whitespace-nowrap transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {isActive
            ? 'bg-[var(--surface-elevated)] text-[var(--ink-primary)] font-semibold shadow-[var(--shadow-xs)]'
            : 'text-[var(--ink-secondary)] font-medium hover:text-[var(--ink-primary)]'}"
        >
          {option.label}
        </button>
      {/each}
    </div>

    <button
      type="button"
      disabled={!canFitAll}
      onclick={onFitAll}
      title="Fit all visible locations"
      class="tp-btn tp-btn-secondary h-8 px-2.5 text-xs shrink-0"
    >
      <svg
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
        class="w-3.5 h-3.5 shrink-0"
      >
        <path d="M2.5 6V3.5a1 1 0 0 1 1-1H6M10 2.5h2.5a1 1 0 0 1 1 1V6M13.5 10v2.5a1 1 0 0 1-1 1H10M6 13.5H3.5a1 1 0 0 1-1-1V10" />
      </svg>
      <span>Fit All</span>
    </button>
  </div>
</div>
