<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte";
  import { getCategoryColorStyle } from "../domain/categories";
  import { formatDayTravelSummaryText } from "../domain/location";
  import {
    computeMapBoundingRegion,
    isDayMapScope,
    makeMapRouteLegId,
    projectTripMap,
    toNativeMapMarkers,
    type MapMarkerItem,
  } from "../domain/mapProjection";
  import type {
    MapCategoryFilter,
    MapScopeFilter,
    MapStyle,
    NativeMapRect,
    TravelLeg,
  } from "../domain/types";
  import { useVault } from "../state/vaultContext";
  import MapDayStopList from "./MapDayStopList.svelte";
  import MapInspector from "./MapInspector.svelte";
  import MapStubSurface from "./MapStubSurface.svelte";
  import MapToolbar from "./MapToolbar.svelte";

  interface Props {
    modalOpen?: boolean;
    sidebarCollapsed?: boolean;
  }

  let { modalOpen = false, sidebarCollapsed = false }: Props = $props();

  const vault = useVault();

  let scopeFilter = $state<MapScopeFilter>("all");
  let categoryFilter = $state<MapCategoryFilter>(null);
  let mapStyle = $state<MapStyle>("standard");
  let panelCollapsed = $state(false);
  let selectedMarkerId = $state<string | null>(null);
  let routesEnabledInAll = $state(false);
  let routesEnabledInDay = $state(true);
  let focusedLegId = $state<string | null>(null);
  let activeTripSessionId = $state<string | null>(null);

  let mapHostEl = $state<HTMLDivElement | null>(null);
  let mapRect = $state<NativeMapRect>({ x: 0, y: 0, width: 0, height: 0 });
  let listRowEls = $state<Record<string, HTMLButtonElement | null>>({});

  function prefersReducedMotion(): boolean {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
      return false;
    }
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  }

  // Restore per-Trip in-memory Map session when activeTripId changes
  $effect(() => {
    const tripId = vault.activeTripId;
    if (tripId === activeTripSessionId) return;
    activeTripSessionId = tripId;
    if (!tripId) {
      scopeFilter = "all";
      categoryFilter = null;
      mapStyle = "standard";
      panelCollapsed = false;
      selectedMarkerId = null;
      routesEnabledInAll = false;
      routesEnabledInDay = true;
      focusedLegId = null;
      return;
    }
    const session = vault.getMapSession(tripId);
    scopeFilter = session.scopeFilter;
    categoryFilter = session.categoryFilter;
    mapStyle = session.mapStyle;
    panelCollapsed = session.panelCollapsed;
    selectedMarkerId = session.selectedMarkerId;
    routesEnabledInAll = session.routesEnabledInAll;
    routesEnabledInDay = session.routesEnabledInDay;
    focusedLegId = session.focusedLegId;
  });

  function persistSession(patch: {
    scopeFilter?: MapScopeFilter;
    categoryFilter?: MapCategoryFilter;
    mapStyle?: MapStyle;
    panelCollapsed?: boolean;
    selectedMarkerId?: string | null;
    fittedKey?: string | null;
    routesEnabledInAll?: boolean;
    routesEnabledInDay?: boolean;
    focusedLegId?: string | null;
  }) {
    if (vault.activeTripId) {
      vault.setMapSession(vault.activeTripId, patch);
    }
  }

  let isDayScope = $derived(isDayMapScope(scopeFilter));
  let routesUserEnabled = $derived(
    scopeFilter === "unscheduled"
      ? false
      : isDayScope
        ? routesEnabledInDay
        : routesEnabledInAll,
  );

  let projection = $derived(
    projectTripMap({
      cards: vault.cards,
      scheduleDays: vault.scheduleDays,
      categories: vault.categories,
      scopeFilter,
      categoryFilter,
      defaultTravelMode: vault.defaultTravelMode,
      routeMap: vault.routeCache,
      routesEnabled: routesUserEnabled,
      focusedLegId,
    }),
  );

  let selectedItem = $derived(
    selectedMarkerId
      ? (projection.markers.find((item) => item.id === selectedMarkerId) ?? null)
      : null,
  );

  let scopeLabel = $derived.by((): string => {
    if (scopeFilter === "all") return "All";
    if (scopeFilter === "unscheduled") return "Unscheduled";
    const dayIndex = vault.scheduleDays.findIndex((day) => day.id === scopeFilter);
    return dayIndex >= 0 ? `Day ${dayIndex + 1}` : "All";
  });

  let routesDisabled = $derived(
    !projection.routesAvailable || projection.routesPausedByCategoryFilter,
  );

  let routesTooltip = $derived(
    projection.routesPausedByCategoryFilter
      ? "Clear category filter to view Day routes"
      : !projection.routesAvailable
        ? "Routes are available for scheduled Days"
        : routesUserEnabled
          ? "Hide Travel Leg routes"
          : "Show Travel Leg routes",
  );

  let dayHeaderSummaryText = $derived.by((): string | null => {
    if (!isDayScope || projection.routesPausedByCategoryFilter) return null;
    const summary = projection.dayTravelSummary;
    if (!summary || summary.legCount === 0) return null;
    return formatDayTravelSummaryText(summary, vault.distanceUnit);
  });

  // Clean up stale filters or deleted selection on live vault updates without resetting camera
  $effect(() => {
    if (
      scopeFilter !== "all" &&
      scopeFilter !== "unscheduled" &&
      !vault.scheduleDays.some((day) => day.id === scopeFilter)
    ) {
      scopeFilter = "all";
      persistSession({ scopeFilter: "all" });
    }
  });

  $effect(() => {
    if (
      categoryFilter === "uncategorized" &&
      projection.uncategorizedCount === 0
    ) {
      categoryFilter = null;
      persistSession({ categoryFilter: null });
    } else if (
      categoryFilter !== null &&
      categoryFilter !== "uncategorized" &&
      !vault.categories.some((cat) => cat.id === categoryFilter)
    ) {
      categoryFilter = null;
      persistSession({ categoryFilter: null });
    }
  });

  $effect(() => {
    if (
      selectedMarkerId !== null &&
      !projection.markers.some((item) => item.id === selectedMarkerId)
    ) {
      selectedMarkerId = null;
      persistSession({ selectedMarkerId: null });
    }
  });

  $effect(() => {
    if (focusedLegId === null) return;
    const inRouteLegs = projection.routeLegs.some((leg) => leg.id === focusedLegId);
    const inDaySummary =
      !projection.routesPausedByCategoryFilter &&
      (projection.dayTravelSummary?.legs.some(
        (leg) =>
          makeMapRouteLegId(leg.dayId, leg.fromEntryId, leg.toEntryId) === focusedLegId,
      ) ??
        false);
    if (!inRouteLegs && !inDaySummary) {
      focusedLegId = null;
      persistSession({ focusedLegId: null });
    }
  });

  function measureMapRect() {
    if (!mapHostEl) return;
    const rect = mapHostEl.getBoundingClientRect();
    const next: NativeMapRect = {
      x: Math.round(rect.left * 100) / 100,
      y: Math.round(rect.top * 100) / 100,
      width: Math.max(0, Math.round(rect.width * 100) / 100),
      height: Math.max(0, Math.round(rect.height * 100) / 100),
    };
    if (
      next.x !== mapRect.x ||
      next.y !== mapRect.y ||
      next.width !== mapRect.width ||
      next.height !== mapRect.height
    ) {
      mapRect = next;
    }
  }

  // Track map container layout via ResizeObserver + window resize
  $effect(() => {
    const el = mapHostEl;
    if (!el) return;
    measureMapRect();

    let observer: ResizeObserver | null = null;
    if (typeof ResizeObserver !== "undefined") {
      observer = new ResizeObserver(() => measureMapRect());
      observer.observe(el);
    }
    const handleResize = () => measureMapRect();
    window.addEventListener("resize", handleResize);
    return () => {
      observer?.disconnect();
      window.removeEventListener("resize", handleResize);
    };
  });

  // Re-measure native map rect whenever shell chrome (Trips sidebar or error banner) changes
  $effect(() => {
    void sidebarCollapsed;
    void vault.errorMessage;
    if (!mapHostEl) return;
    queueMicrotask(() => measureMapRect());
  });

  // Subscribe to native map events (marker click, background click)
  onMount(() => {
    const unsubscribe = vault.services.maps?.onNativeMapEvent?.((event) => {
      if (modalOpen) return;
      if (event.kind === "marker_selected") {
        handleStubSelectMarker(event.markerId);
      } else if (event.kind === "background_clicked") {
        clearSelection();
      }
    });
    return () => {
      unsubscribe?.();
    };
  });

  onDestroy(() => {
    void vault.services.maps?.hideNativeMap?.();
  });

  let shouldShowNativeMap = $derived(
    !modalOpen && vault.activeTrip !== null && projection.allLocatedCount > 0,
  );

  // Lazily hydrate cached/fetched Driving & Walking route polylines when routes are visible
  $effect(() => {
    if (!shouldShowNativeMap || !routesUserEnabled || projection.routesPausedByCategoryFilter) {
      return;
    }
    // Track scheduleDays & defaultTravelMode so edits or mode changes re-hydrate missing polylines,
    // but untrack the hydrate calls themselves so reading routeCache never creates a reactive loop.
    void vault.scheduleDays;
    void vault.defaultTravelMode;
    const currentScope = scopeFilter;
    const dayScope = isDayScope;
    untrack(() => {
      if (dayScope) {
        void vault.hydrateDayRoutePolylines(currentScope);
      } else if (currentScope === "all") {
        void vault.hydrateAllDayRoutePolylines({ resolveMissing: false });
      }
    });
  });

  // Sync declarative state to native MKMapView (or hide immediately on modal/empty trip)
  $effect(() => {
    const maps = vault.services.maps;
    if (!maps) return;

    if (!shouldShowNativeMap) {
      void maps.hideNativeMap?.();
      return;
    }

    const nativeMarkers = toNativeMapMarkers(projection.markers);
    void maps.syncNativeMap?.({
      visible: true,
      rect: mapRect,
      style: mapStyle,
      markers: nativeMarkers,
      polylines: projection.polylines,
      selectedMarkerId,
    });
  });

  // Consume cross-tab "Show on Map" focus intent from Canvas or Schedule
  $effect(() => {
    const pending = vault.pendingMapFocus;
    const tripId = vault.activeTripId;
    if (!pending || !tripId || vault.loadedTripId !== tripId) return;

    let nextScope: MapScopeFilter = scopeFilter;
    if (pending.scopeFilter !== undefined) {
      const validRequested =
        pending.scopeFilter === "all" ||
        pending.scopeFilter === "unscheduled" ||
        vault.scheduleDays.some((day) => day.id === pending.scopeFilter);
      nextScope = validRequested ? pending.scopeFilter : "all";
    }

    let nextCategory: MapCategoryFilter = categoryFilter;

    // Ensure the requested marker is actually visible under the chosen scope & category filter
    let candidateProjection = projectTripMap({
      cards: vault.cards,
      scheduleDays: vault.scheduleDays,
      categories: vault.categories,
      scopeFilter: nextScope,
      categoryFilter: nextCategory,
    });
    let target = candidateProjection.markers.find(
      (item) => item.id === pending.markerId,
    );

    if (!target && nextCategory !== null) {
      nextCategory = null;
      candidateProjection = projectTripMap({
        cards: vault.cards,
        scheduleDays: vault.scheduleDays,
        categories: vault.categories,
        scopeFilter: nextScope,
        categoryFilter: null,
      });
      target = candidateProjection.markers.find(
        (item) => item.id === pending.markerId,
      );
    }

    if (!target && nextScope !== "all") {
      nextScope = "all";
      candidateProjection = projectTripMap({
        cards: vault.cards,
        scheduleDays: vault.scheduleDays,
        categories: vault.categories,
        scopeFilter: "all",
        categoryFilter: null,
      });
      target = candidateProjection.markers.find(
        (item) => item.id === pending.markerId,
      );
    }

    const fitKey = `${tripId}|${nextScope}|${nextCategory ?? ""}`;
    scopeFilter = nextScope;
    categoryFilter = nextCategory;
    panelCollapsed = false;
    selectedMarkerId = target ? target.id : null;
    focusedLegId = null;
    persistSession({
      scopeFilter: nextScope,
      categoryFilter: nextCategory,
      panelCollapsed: false,
      selectedMarkerId: target ? target.id : null,
      focusedLegId: null,
      fittedKey: fitKey,
    });

    if (target) {
      void vault.services.maps?.focusNativeMapMarker?.(
        target.id,
        target.location.latitude,
        target.location.longitude,
        !prefersReducedMotion(),
      );
    }

    vault.clearPendingMapFocus();
  });

  // Dismiss Inspector or focused Travel Leg on Escape key (when no full-window modal is open)
  $effect(() => {
    if ((selectedMarkerId === null && focusedLegId === null) || modalOpen) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      const target = event.target;
      if (
        target instanceof HTMLElement &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }
      event.preventDefault();
      clearSelection();
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  });

  // Auto-fit camera on fresh Trip open or filter change, preserving manual pan/zoom across tab flips
  $effect(() => {
    const tripId = vault.activeTripId;
    if (!tripId || !shouldShowNativeMap || vault.pendingMapFocus !== null) return;
    const fitKey = `${tripId}|${scopeFilter}|${categoryFilter ?? ""}`;
    const session = vault.getMapSession(tripId);
    if (session.fittedKey === fitKey) return;

    const targetRegion = projection.region ?? projection.tripRegion;
    if (!targetRegion) return;

    persistSession({ fittedKey: fitKey });
    void vault.services.maps?.fitNativeMap?.(targetRegion, !prefersReducedMotion());
  });

  function handleScopeChange(nextScope: MapScopeFilter) {
    scopeFilter = nextScope;
    focusedLegId = null;
    persistSession({ scopeFilter: nextScope, focusedLegId: null });
  }

  function handleCategoryChange(nextFilter: MapCategoryFilter) {
    categoryFilter = nextFilter;
    if (nextFilter !== null) {
      focusedLegId = null;
      persistSession({ categoryFilter: nextFilter, focusedLegId: null });
    } else {
      persistSession({ categoryFilter: nextFilter });
    }
  }

  function handleToggleRoutes() {
    if (routesDisabled) return;
    if (isDayScope) {
      const next = !routesEnabledInDay;
      routesEnabledInDay = next;
      if (!next) focusedLegId = null;
      persistSession({
        routesEnabledInDay: next,
        ...(next ? {} : { focusedLegId: null }),
      });
    } else if (scopeFilter === "all") {
      const next = !routesEnabledInAll;
      routesEnabledInAll = next;
      if (!next) focusedLegId = null;
      persistSession({
        routesEnabledInAll: next,
        ...(next ? {} : { focusedLegId: null }),
      });
    }
  }

  function handleMapStyleChange(nextStyle: MapStyle) {
    mapStyle = nextStyle;
    persistSession({ mapStyle: nextStyle });
  }

  function handleTogglePanel() {
    panelCollapsed = !panelCollapsed;
    persistSession({ panelCollapsed });
    queueMicrotask(() => measureMapRect());
  }

  function handleFitAll() {
    const targetRegion = projection.region ?? projection.tripRegion;
    if (!targetRegion) return;
    focusedLegId = null;
    persistSession({ focusedLegId: null });
    void vault.services.maps?.fitNativeMap?.(targetRegion, !prefersReducedMotion());
  }

  function handleResetFilters() {
    scopeFilter = "all";
    categoryFilter = null;
    focusedLegId = null;
    persistSession({ scopeFilter: "all", categoryFilter: null, focusedLegId: null });
  }

  function selectAndFocusMarker(item: MapMarkerItem) {
    const wasCollapsed = panelCollapsed;
    selectedMarkerId = item.id;
    focusedLegId = null;
    if (wasCollapsed) {
      panelCollapsed = false;
      persistSession({ selectedMarkerId: item.id, focusedLegId: null, panelCollapsed: false });
      queueMicrotask(() => measureMapRect());
    } else {
      persistSession({ selectedMarkerId: item.id, focusedLegId: null });
    }
    void vault.services.maps?.focusNativeMapMarker?.(
      item.id,
      item.location.latitude,
      item.location.longitude,
      !prefersReducedMotion(),
    );
  }

  function handleSelectLeg(leg: TravelLeg) {
    const legId = makeMapRouteLegId(leg.dayId, leg.fromEntryId, leg.toEntryId);
    const patch: {
      selectedMarkerId: null;
      focusedLegId: string;
      routesEnabledInDay?: boolean;
      routesEnabledInAll?: boolean;
    } = {
      selectedMarkerId: null,
      focusedLegId: legId,
    };

    if (!leg.isSameSpot && !routesUserEnabled && !projection.routesPausedByCategoryFilter) {
      if (isDayScope) {
        routesEnabledInDay = true;
        patch.routesEnabledInDay = true;
      } else if (scopeFilter === "all") {
        routesEnabledInAll = true;
        patch.routesEnabledInAll = true;
      }
    }

    selectedMarkerId = null;
    focusedLegId = legId;
    persistSession(patch);

    const legRegion = computeMapBoundingRegion([leg.origin, leg.destination]);
    if (legRegion) {
      void vault.services.maps?.fitNativeMap?.(legRegion, !prefersReducedMotion());
    }
  }

  function handleStubSelectLeg(legId: string) {
    const found = projection.routeLegs.find((item) => item.id === legId);
    if (found) {
      handleSelectLeg(found.leg);
    }
  }

  function handleStubSelectMarker(markerId: string) {
    const item = projection.markers.find((m) => m.id === markerId);
    if (item) {
      selectAndFocusMarker(item);
    } else {
      const wasCollapsed = panelCollapsed;
      selectedMarkerId = markerId;
      focusedLegId = null;
      if (wasCollapsed) {
        panelCollapsed = false;
        persistSession({ selectedMarkerId: markerId, focusedLegId: null, panelCollapsed: false });
        queueMicrotask(() => measureMapRect());
      } else {
        persistSession({ selectedMarkerId: markerId, focusedLegId: null });
      }
    }
  }

  function clearSelection() {
    selectedMarkerId = null;
    focusedLegId = null;
    persistSession({ selectedMarkerId: null, focusedLegId: null });
  }

  function handleBackgroundClick() {
    clearSelection();
  }

  function handleInspectorScheduled(_dayId: string, markerId: string) {
    if (scopeFilter === "unscheduled") {
      scopeFilter = "all";
      selectedMarkerId = markerId;
      persistSession({ scopeFilter: "all", selectedMarkerId: markerId });
    }
  }

  function handleListKeyDown(event: KeyboardEvent, index: number) {
    const items = projection.markers;
    if (items.length === 0) return;

    if (event.key === "ArrowDown") {
      event.preventDefault();
      const next = items[(index + 1) % items.length];
      listRowEls[next.id]?.focus();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      const prev = items[(index - 1 + items.length) % items.length];
      listRowEls[prev.id]?.focus();
    } else if (event.key === "Home") {
      event.preventDefault();
      listRowEls[items[0].id]?.focus();
    } else if (event.key === "End") {
      event.preventDefault();
      listRowEls[items[items.length - 1].id]?.focus();
    } else if (event.key === "Enter") {
      event.preventDefault();
      const current = items[index];
      if (current) selectAndFocusMarker(current);
    } else if (event.key === "Escape") {
      event.preventDefault();
      clearSelection();
    }
  }

  let isNativeSurface = $derived(Boolean(vault.services.maps?.nativeMapSupported));
</script>

<div class="flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden bg-[var(--surface-canvas)]">
  {#if projection.allLocatedCount === 0}
    <div
      data-testid="map-empty-trip"
      class="flex-1 flex flex-col items-center justify-center p-8 text-center"
      style="background-image: radial-gradient(var(--canvas-dot) 1px, transparent 1px); background-size: 20px 20px;"
    >
      <div
        class="w-12 h-12 rounded-2xl bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-ink)] flex items-center justify-center shadow-[var(--shadow-xs)]"
      >
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-6 h-6"
        >
          <path d="M12 21s-6-5.2-6-10a6 6 0 1 1 12 0c0 4.8-6 10-6 10z" />
          <circle cx="12" cy="11" r="2.25" />
        </svg>
      </div>
      <h2 class="mt-4 text-base font-semibold tracking-[-0.015em] text-[var(--ink-primary)]">
        No Locations on this Trip yet
      </h2>
      <p class="mt-1.5 text-xs text-[var(--ink-secondary)] max-w-sm leading-relaxed">
        Attach a Location to any Card on the Canvas or any Schedule Entry to see your Trip plotted on the Map.
      </p>
      <button
        type="button"
        onclick={() => vault.setActiveTab("canvas")}
        class="tp-btn tp-btn-primary mt-5 px-4 py-2 text-xs"
      >
        Go to Canvas
      </button>
    </div>
  {:else}
    <MapToolbar
      {panelCollapsed}
      onTogglePanel={handleTogglePanel}
      scheduleDays={vault.scheduleDays}
      categories={vault.categories}
      {scopeFilter}
      onScopeChange={handleScopeChange}
      {categoryFilter}
      onCategoryChange={handleCategoryChange}
      scopeItemCount={projection.scopeItems.length}
      categoryCounts={projection.categoryCounts}
      uncategorizedCount={projection.uncategorizedCount}
      routesEnabled={routesUserEnabled}
      {routesDisabled}
      {routesTooltip}
      onToggleRoutes={handleToggleRoutes}
      {mapStyle}
      onMapStyleChange={handleMapStyleChange}
      canFitAll={projection.markers.length > 0}
      onFitAll={handleFitAll}
    />

    <div class="flex-1 flex min-w-0 min-h-0 overflow-hidden">
      {#if !panelCollapsed}
        <aside
          aria-label="Map locations panel"
          class="w-[300px] shrink-0 border-r border-[var(--border-subtle)] bg-[var(--surface-sidebar)] flex flex-col min-h-0 select-none"
        >
          {#if selectedItem}
            <MapInspector
              item={selectedItem}
              {scopeLabel}
              listCount={projection.markers.length}
              {scopeFilter}
              onBack={clearSelection}
              onScheduled={handleInspectorScheduled}
            />
          {:else}
            <div class="px-3.5 py-2.5 border-b border-[var(--border-subtle)] flex items-center justify-between gap-2 shrink-0">
              <span
                data-testid="map-panel-summary"
                class="text-xs font-semibold text-[var(--ink-primary)] tabular-nums truncate"
              >
                {#if isDayScope}
                  {projection.dayStops.length}
                  {projection.dayStops.length === 1 ? "stop" : "stops"}{#if dayHeaderSummaryText}{" "}<span class="font-medium text-[var(--ink-secondary)]">· {dayHeaderSummaryText}</span>{/if}
                {:else}
                  {projection.markers.length}
                  {projection.markers.length === 1 ? "location" : "locations"}
                {/if}
              </span>
              {#if scopeFilter !== "all" || categoryFilter !== null}
                <button
                  type="button"
                  onclick={handleResetFilters}
                  class="text-[11px] font-medium text-[var(--accent-ink)] hover:underline shrink-0"
                >
                  Reset
                </button>
              {/if}
            </div>

            <div class="flex-1 overflow-y-auto p-2 space-y-1">
              {#if projection.markers.length === 0}
                <div data-testid="map-empty-filter" class="px-3 py-8 text-center">
                  <p class="text-xs font-medium text-[var(--ink-secondary)]">
                    No locations match this filter
                  </p>
                  <p class="mt-1 text-[11px] text-[var(--ink-muted)] leading-relaxed">
                    Try another Day or Category, or clear filters to see every location on this Trip.
                  </p>
                  <button
                    type="button"
                    onclick={handleResetFilters}
                    class="tp-btn tp-btn-secondary mt-3 px-3 py-1.5 text-xs"
                  >
                    Show All
                  </button>
                </div>
              {:else if isDayScope}
                <MapDayStopList
                  stops={projection.dayStops}
                  dayTravelSummary={projection.dayTravelSummary}
                  distanceUnit={vault.distanceUnit}
                  routesPausedByCategoryFilter={projection.routesPausedByCategoryFilter}
                  {selectedMarkerId}
                  {focusedLegId}
                  onSelectStop={selectAndFocusMarker}
                  onSelectLeg={handleSelectLeg}
                  onClearSelection={handleBackgroundClick}
                />
              {:else}
                <div role="listbox" aria-label="Located items" class="space-y-1">
                  {#each projection.markers as item, index (item.id)}
                    {@const isSelected = selectedMarkerId === item.id}
                    {@const dotClass = item.categoryColor
                      ? getCategoryColorStyle(item.categoryColor).dotClass
                      : "bg-stone-500"}
                    <button
                      bind:this={listRowEls[item.id]}
                      type="button"
                      role="option"
                      aria-selected={isSelected}
                      onclick={() => selectAndFocusMarker(item)}
                      onkeydown={(e) => handleListKeyDown(e, index)}
                      class="w-full text-left px-2.5 py-2 rounded-lg border transition-[background-color,border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {isSelected
                        ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] shadow-[var(--shadow-xs)]'
                        : 'bg-[var(--surface-elevated)]/70 border-transparent hover:bg-[var(--surface-hover)]'}"
                    >
                      <div class="flex items-start justify-between gap-2">
                        <div class="flex items-center gap-2 min-w-0">
                          {#if item.glyphText}
                            <span
                              class="min-w-4 h-4 px-1 rounded-full text-[10px] font-semibold text-white inline-flex items-center justify-center shrink-0 tabular-nums {dotClass}"
                            >
                              {item.glyphText}
                            </span>
                          {:else}
                            <span
                              class="w-2 h-2 rounded-full shrink-0 {dotClass}"
                              aria-hidden="true"
                            ></span>
                          {/if}
                          <span
                            class="text-xs font-medium truncate {isSelected
                              ? 'text-[var(--accent-ink)]'
                              : 'text-[var(--ink-primary)]'}"
                          >
                            {item.title}
                          </span>
                        </div>

                        {#if item.dayBadge}
                          <span
                            class="text-[10px] font-medium tabular-nums px-1.5 py-0.5 rounded-full shrink-0 {isSelected
                              ? 'bg-[var(--surface-elevated)] text-[var(--accent-ink)] border border-[var(--accent-border)]'
                              : 'bg-[var(--surface-hover)] text-[var(--ink-secondary)]'}"
                          >
                            {item.dayBadge}
                          </span>
                        {:else}
                          <span
                            class="text-[10px] font-medium px-1.5 py-0.5 rounded-full shrink-0 bg-[var(--surface-toolbar)] border border-[var(--border-subtle)] text-[var(--ink-muted)]"
                          >
                            Unscheduled
                          </span>
                        {/if}
                      </div>

                      {#if item.location.address || item.location.name !== item.title}
                        <p class="mt-0.5 pl-4 text-[11px] text-[var(--ink-muted)] truncate">
                          {item.location.address ?? item.location.name}
                        </p>
                      {/if}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>

            {#if projection.unlocatedCount > 0}
              <div
                data-testid="map-unlocated-footer"
                class="px-3.5 py-2.5 border-t border-[var(--border-subtle)] text-[11px] text-[var(--ink-muted)] tabular-nums shrink-0"
              >
                {projection.unlocatedCount}
                {projection.unlocatedCount === 1 ? "item has" : "items have"} no Location
              </div>
            {/if}
          {/if}
        </aside>
      {/if}

      <div
        bind:this={mapHostEl}
        data-testid="map-surface-host"
        class="flex-1 relative min-w-0 min-h-0 bg-[var(--surface-canvas)] overflow-hidden"
      >
        {#if !isNativeSurface && !modalOpen}
          <MapStubSurface
            markers={projection.markers}
            routeLegs={projection.routeLegs}
            {mapStyle}
            {selectedMarkerId}
            onSelectMarker={handleStubSelectMarker}
            onSelectLeg={handleStubSelectLeg}
            onBackgroundClick={handleBackgroundClick}
          />
        {/if}
      </div>
    </div>
  {/if}
</div>
