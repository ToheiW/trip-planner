<script lang="ts">
  import { onDestroy } from "svelte";
  import type {
    Location,
    LocationSearchRegion,
    LocationSearchResult,
  } from "../domain/types";
  import {
    buildAppleMapsUrl,
    parseCoordinatesOrMapUrl,
    validateLocation,
    type ParsedCoordinates,
  } from "../domain/location";
  import { useVault } from "../state/vaultContext";
  import type { VaultState } from "../state/VaultState.svelte";
  import TravelModeIcon from "./TravelModeIcon.svelte";

  interface Props {
    value: Location | null;
    onChange: (location: Location | null) => void;
    onSearch?: (
      query: string,
      region?: LocationSearchRegion | null,
    ) => Promise<LocationSearchResult[]>;
    onOpenExternalUrl?: (url: string) => Promise<void> | void;
    onShowOnMap?: () => void;
    region?: LocationSearchRegion | null;
    placeholder?: string;
    disabled?: boolean;
    autofocus?: boolean;
    compact?: boolean;
    inputId?: string;
  }

  let {
    value,
    onChange,
    onSearch,
    onOpenExternalUrl,
    onShowOnMap,
    region = undefined,
    placeholder = "Search place or paste lat, lng…",
    disabled = false,
    autofocus = false,
    compact = false,
    inputId = undefined,
  }: Props = $props();

  let contextVault: VaultState | null = null;
  try {
    contextVault = useVault();
  } catch {
    contextVault = null;
  }

  const instanceId = `loc-search-${Math.random().toString(36).slice(2, 9)}`;
  const listboxId = `${instanceId}-listbox`;

  let query = $state("");
  let results = $state<LocationSearchResult[]>([]);
  let isOpen = $state(false);
  let loading = $state(false);
  let searchError = $state<string | null>(null);
  let activeIndex = $state(-1);
  let hasSearched = $state(false);

  let labelDraft = $state("");
  let labelError = $state<string | null>(null);
  let searchInputEl = $state<HTMLInputElement | null>(null);

  let debounceTimer: ReturnType<typeof setTimeout> | null = null;
  let searchSeq = 0;

  let parsedCoords = $derived<ParsedCoordinates | null>(
    parseCoordinatesOrMapUrl(query),
  );

  type OptionItem =
    | { kind: "coords"; parsed: ParsedCoordinates }
    | { kind: "result"; result: LocationSearchResult };

  let options = $derived.by((): OptionItem[] => {
    const items: OptionItem[] = [];
    if (parsedCoords) {
      items.push({ kind: "coords", parsed: parsedCoords });
    }
    for (const result of results) {
      items.push({ kind: "result", result });
    }
    return items;
  });

  $effect(() => {
    labelDraft = value?.name ?? "";
    labelError = null;
  });

  $effect(() => {
    if (autofocus && searchInputEl) {
      searchInputEl.focus();
    }
  });

  onDestroy(() => {
    searchSeq += 1;
    if (debounceTimer) clearTimeout(debounceTimer);
  });

  function resolveEffectiveRegion(): LocationSearchRegion | null {
    if (region !== undefined) return region;
    return contextVault?.tripLocationRegion ?? null;
  }

  function runSearch(rawQuery: string): void {
    if (debounceTimer) {
      clearTimeout(debounceTimer);
      debounceTimer = null;
    }

    const trimmed = rawQuery.trim();
    if (!trimmed) {
      searchSeq += 1;
      results = [];
      loading = false;
      searchError = null;
      hasSearched = false;
      isOpen = false;
      activeIndex = -1;
      return;
    }

    isOpen = true;
    searchError = null;

    // If user pasted raw coordinates or a map URL, show the coordinate option immediately
    // without waiting on MapKit.
    if (parseCoordinatesOrMapUrl(trimmed)) {
      searchSeq += 1;
      results = [];
      loading = false;
      hasSearched = false;
      activeIndex = 0;
      return;
    }

    const searchFn =
      onSearch ??
      (contextVault
        ? (q: string, r?: LocationSearchRegion | null) =>
            contextVault!.searchLocations(q, r)
        : null);

    if (!searchFn) {
      results = [];
      loading = false;
      hasSearched = true;
      return;
    }

    loading = true;
    const seq = ++searchSeq;
    debounceTimer = setTimeout(() => {
      debounceTimer = null;
      void searchFn(trimmed, resolveEffectiveRegion())
        .then((found) => {
          if (seq !== searchSeq) return;
          results = found;
          loading = false;
          hasSearched = true;
          searchError = null;
          activeIndex = found.length > 0 ? 0 : -1;
        })
        .catch((err) => {
          if (seq !== searchSeq) return;
          results = [];
          loading = false;
          hasSearched = true;
          searchError =
            err instanceof Error
              ? err.message
              : "Location search unavailable — you can still paste lat, lng coordinates";
          activeIndex = -1;
        });
    }, 250);
  }

  function handleQueryInput(event: Event): void {
    const target = event.currentTarget as HTMLInputElement;
    query = target.value;
    runSearch(query);
  }

  function selectOption(option: OptionItem): void {
    if (option.kind === "coords") {
      const { latitude, longitude, labelHint } = option.parsed;
      const defaultName =
        labelHint ||
        `${latitude.toFixed(4)}, ${longitude.toFixed(4)}`;
      onChange({
        name: defaultName,
        address: null,
        latitude,
        longitude,
      });
    } else {
      onChange({
        name: option.result.name,
        address: option.result.address,
        latitude: option.result.latitude,
        longitude: option.result.longitude,
      });
    }
    query = "";
    results = [];
    isOpen = false;
    loading = false;
    searchError = null;
    hasSearched = false;
    activeIndex = -1;
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (!isOpen && event.key === "ArrowDown" && options.length > 0) {
      event.preventDefault();
      isOpen = true;
      activeIndex = 0;
      return;
    }
    if (!isOpen) return;

    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (options.length > 0) {
        activeIndex = (activeIndex + 1) % options.length;
      }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (options.length > 0) {
        activeIndex = activeIndex <= 0 ? options.length - 1 : activeIndex - 1;
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (activeIndex >= 0 && activeIndex < options.length) {
        selectOption(options[activeIndex]);
      }
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      isOpen = false;
      activeIndex = -1;
    }
  }

  function commitLabelDraft(): void {
    if (!value) return;
    const trimmed = labelDraft.trim();
    if (!trimmed) {
      labelError = "Location name cannot be empty";
      return;
    }
    labelError = null;
    if (trimmed === value.name) return;
    const validated = validateLocation({ ...value, name: trimmed });
    if (!validated.ok) {
      labelError = validated.error;
      return;
    }
    onChange(validated.value);
  }

  function handleLabelKeydown(event: KeyboardEvent): void {
    if (event.key === "Enter") {
      event.preventDefault();
      commitLabelDraft();
    }
  }

  function handleOpenInMaps(): void {
    if (!value) return;
    const url = buildAppleMapsUrl(value);
    if (onOpenExternalUrl) {
      void onOpenExternalUrl(url);
    } else if (contextVault) {
      void contextVault.openExternalUrl(url);
    } else if (typeof window !== "undefined") {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  }

  function handleClear(): void {
    labelError = null;
    onChange(null);
  }

  function optionId(index: number): string {
    return `${instanceId}-opt-${index}`;
  }

  let activeOptionId = $derived(
    isOpen && activeIndex >= 0 && activeIndex < options.length
      ? optionId(activeIndex)
      : undefined,
  );
</script>

<div class="flex flex-col gap-2">
  <div class="relative">
    <div class="relative flex items-center">
      <span
        class="pointer-events-none absolute left-2.5 flex items-center text-[var(--ink-muted)]"
      >
        <TravelModeIcon kind="pin" size={14} />
      </span>
      <input
        bind:this={searchInputEl}
        id={inputId}
        type="text"
        role="combobox"
        autocomplete="off"
        spellcheck="false"
        aria-expanded={isOpen}
        aria-controls={listboxId}
        aria-autocomplete="list"
        aria-activedescendant={activeOptionId}
        {placeholder}
        {disabled}
        value={query}
        oninput={handleQueryInput}
        onkeydown={handleKeydown}
        onfocus={() => {
          if (query.trim().length > 0) isOpen = true;
        }}
        onblur={() => {
          isOpen = false;
          activeIndex = -1;
        }}
        class="tp-input pl-8 pr-2.5 {compact ? 'py-1 text-xs' : 'py-1.5 text-xs'}"
      />
    </div>

    {#if isOpen}
      <div
        id={listboxId}
        role="listbox"
        aria-label="Location search results"
        class="mt-1 max-h-56 overflow-y-auto rounded-[var(--tp-radius-md)] border border-[var(--border-default)] bg-[var(--surface-elevated)] p-1 shadow-[var(--shadow-popover)]"
      >
        {#if loading}
          <div class="flex flex-col gap-1.5 p-1.5" aria-busy="true">
            <div class="tp-skeleton h-7 w-full"></div>
            <div class="tp-skeleton h-7 w-5/6"></div>
            <div class="tp-skeleton h-7 w-3/4"></div>
          </div>
        {:else if options.length > 0}
          {#each options as option, index}
            {@const selected = index === activeIndex}
            <button
              id={optionId(index)}
              type="button"
              role="option"
              aria-selected={selected}
              onmouseenter={() => {
                activeIndex = index;
              }}
              onmousedown={(e) => {
                e.preventDefault();
              }}
              onclick={() => selectOption(option)}
              class="flex w-full items-start gap-2 rounded-[var(--tp-radius-sm)] px-2 py-1.5 text-left transition-colors duration-150 {selected
                ? 'bg-[var(--accent-soft)] text-[var(--accent-ink)]'
                : 'text-[var(--ink-primary)] hover:bg-[var(--surface-hover)]'}"
            >
              <span class="mt-0.5 shrink-0 text-[var(--ink-muted)]">
                <TravelModeIcon kind="pin" size={13} />
              </span>
              <span class="min-w-0 flex-1">
                {#if option.kind === "coords"}
                  <span class="block truncate text-xs font-medium tabular-nums">
                    Use coordinates ({option.parsed.latitude.toFixed(4)}, {option.parsed.longitude.toFixed(4)})
                  </span>
                  {#if option.parsed.labelHint}
                    <span class="block truncate text-[11px] text-[var(--ink-muted)]">
                      Label: {option.parsed.labelHint}
                    </span>
                  {/if}
                {:else}
                  <span class="block truncate text-xs font-medium">
                    {option.result.name}
                  </span>
                  {#if option.result.address}
                    <span class="block truncate text-[11px] text-[var(--ink-muted)]">
                      {option.result.address}
                    </span>
                  {/if}
                {/if}
              </span>
            </button>
          {/each}
        {:else if searchError}
          <div
            role="alert"
            class="rounded-[var(--tp-radius-sm)] bg-[var(--danger-soft)] px-2.5 py-2 text-[11px] text-[var(--danger-ink)]"
          >
            {searchError}
          </div>
        {:else if hasSearched}
          <div class="px-2.5 py-2 text-[11px] text-[var(--ink-muted)]">
            No places found — try a broader query or paste lat, lng
          </div>
        {/if}
      </div>
    {/if}
  </div>

  {#if value}
    <div
      class="flex flex-col gap-1.5 rounded-[var(--tp-radius-md)] border border-[var(--border-subtle)] bg-[var(--surface-toolbar)] p-2"
    >
      <div class="flex items-center gap-1.5">
        <input
          type="text"
          aria-label="Location display name"
          value={labelDraft}
          {disabled}
          oninput={(e) => {
            labelDraft = (e.currentTarget as HTMLInputElement).value;
            if (labelError && labelDraft.trim()) labelError = null;
          }}
          onblur={commitLabelDraft}
          onkeydown={handleLabelKeydown}
          class="tp-input flex-1 px-2 py-1 text-xs font-medium"
        />
        <button
          type="button"
          onclick={handleOpenInMaps}
          {disabled}
          title="Open in Apple Maps"
          aria-label="Open in Maps"
          class="tp-btn tp-btn-ghost inline-flex shrink-0 items-center gap-1 rounded-[var(--tp-radius-sm)] px-1.5 py-1 text-[11px]"
        >
          <TravelModeIcon kind="external-link" size={12} />
          <span>Maps</span>
        </button>
        <button
          type="button"
          onclick={handleClear}
          {disabled}
          class="tp-btn tp-btn-danger-quiet shrink-0 rounded-[var(--tp-radius-sm)] px-1.5 py-1 text-[11px]"
        >
          Clear
        </button>
      </div>

      {#if labelError}
        <p role="alert" class="text-[11px] text-[var(--danger-ink)]">
          {labelError}
        </p>
      {/if}

      <div class="flex items-center justify-between gap-1.5 pt-0.5">
        <div class="flex flex-col gap-0.5 text-[11px] text-[var(--ink-muted)] min-w-0">
          {#if value.address}
            <span class="truncate">{value.address}</span>
          {/if}
          <span class="tabular-nums">
            {value.latitude.toFixed(5)}, {value.longitude.toFixed(5)}
          </span>
        </div>
        {#if onShowOnMap}
          <button
            type="button"
            onclick={onShowOnMap}
            {disabled}
            title="Show on Map"
            class="tp-btn tp-btn-secondary inline-flex shrink-0 items-center gap-1 rounded-[var(--tp-radius-sm)] h-6 px-2 text-[11px]"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              class="w-3 h-3 shrink-0"
            >
              <path d="M2 3.5l4-1.5 4 1.5 4-1.5v10.5l-4 1.5-4-1.5-4 1.5V3.5z" />
              <line x1="6" y1="2" x2="6" y2="12.5" />
              <line x1="10" y1="3.5" x2="10" y2="14" />
            </svg>
            <span>Show on Map</span>
          </button>
        {/if}
      </div>
    </div>
  {/if}
</div>
