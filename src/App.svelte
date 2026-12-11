<script lang="ts">
  import { onMount, tick } from "svelte";
  import type { FrontendServices } from "./lib/platform/adapter";
  import type { DistanceUnit, TravelMode, TrimDaysMode } from "./lib/domain/types";
  import {
    DEFAULT_DISTANCE_UNIT,
    DEFAULT_TRAVEL_MODE,
    TRAVEL_MODES,
    TRAVEL_MODE_LABELS,
  } from "./lib/domain/location";
  import {
    CURATED_CURRENCIES,
    DEFAULT_TRIP_CURRENCY,
    formatMinorToInputValue,
    getCurrencySymbol,
    normalizeCurrencyCode,
    parseMajorAmountToMinor,
  } from "./lib/domain/budget";
  import Canvas from "./lib/components/Canvas.svelte";
  import MapView from "./lib/components/MapView.svelte";
  import ScheduleBoard from "./lib/components/ScheduleBoard.svelte";
  import type { WorkspaceTab } from "./lib/domain/types";
  import { VaultState } from "./lib/state/VaultState.svelte";
  import { setVaultContext } from "./lib/state/vaultContext";

  let { adapter }: { adapter: FrontendServices } = $props();
  // svelte-ignore state_referenced_locally
  const vault = setVaultContext(new VaultState(adapter));

  let sidebarCollapsed = $state(false);

  const CUSTOM_CURRENCY_OPTION = "__custom__";

  let tripModalMode = $state<"create" | "edit" | null>(null);
  let formTitle = $state("");
  let formStartDate = $state("");
  let formDays = $state(3);
  let formCurrencyChoice = $state(DEFAULT_TRIP_CURRENCY);
  let formCustomCurrency = $state("");
  let formBudget = $state("");
  let formTravelMode = $state<TravelMode>(DEFAULT_TRAVEL_MODE);
  let formDistanceUnit = $state<DistanceUnit>(DEFAULT_DISTANCE_UNIT);
  let formError = $state<string | null>(null);
  let submitting = $state(false);

  let showDeleteConfirm = $state(false);
  let deleting = $state(false);

  let pendingTrimConfirm = $state<{
    id: string;
    title: string;
    startDate: string | null;
    dayCount: number;
    currency: string;
    budgetMinor: number | null;
    defaultTravelMode: TravelMode;
    distanceUnit: DistanceUnit;
    trimmedDayCount: number;
    trimmedEntriesCount: number;
  } | null>(null);
  let trimAction = $state<TrimDaysMode | null>(null);
  let trimming = $derived(trimAction !== null);

  let anyModalOpen = $derived(
    tripModalMode !== null ||
      (showDeleteConfirm && vault.activeTrip !== null) ||
      pendingTrimConfirm !== null
  );
  let activeModalBusy = $derived(submitting || deleting || trimming);

  let totalScheduledEntries = $derived(
    vault.scheduleDays.reduce(
      (sum, day) =>
        sum + day.sections.reduce((secSum, sec) => secSum + sec.entries.length, 0),
      0
    )
  );

  let canvasTabEl = $state<HTMLButtonElement | null>(null);
  let scheduleTabEl = $state<HTMLButtonElement | null>(null);
  let mapTabEl = $state<HTMLButtonElement | null>(null);

  const WORKSPACE_TABS: readonly WorkspaceTab[] = ["canvas", "schedule", "map"];

  function handleWorkspaceTabKeyDown(event: KeyboardEvent) {
    if (
      event.key === "ArrowLeft" ||
      event.key === "ArrowRight" ||
      event.key === "Home" ||
      event.key === "End"
    ) {
      event.preventDefault();
      let nextTab: WorkspaceTab;
      if (event.key === "Home") {
        nextTab = "canvas";
      } else if (event.key === "End") {
        nextTab = "map";
      } else {
        const currentIndex = WORKSPACE_TABS.indexOf(vault.activeTab);
        const delta = event.key === "ArrowRight" ? 1 : -1;
        nextTab =
          WORKSPACE_TABS[
            (currentIndex + delta + WORKSPACE_TABS.length) % WORKSPACE_TABS.length
          ];
      }
      vault.setActiveTab(nextTab);
      queueMicrotask(() => {
        if (nextTab === "canvas") canvasTabEl?.focus();
        else if (nextTab === "schedule") scheduleTabEl?.focus();
        else mapTabEl?.focus();
      });
    }
  }

  let activeDialogEl = $state<HTMLElement | null>(null);
  let titleInputEl = $state<HTMLInputElement | null>(null);
  let customCurrencyInputEl = $state<HTMLInputElement | null>(null);
  let budgetInputEl = $state<HTMLInputElement | null>(null);
  let deleteCancelBtnEl = $state<HTMLButtonElement | null>(null);
  let trimCancelBtnEl = $state<HTMLButtonElement | null>(null);
  let previouslyFocusedEl: HTMLElement | null = null;

  const FOCUSABLE_SELECTOR =
    'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';

  function parseIsoDateUtc(isoDate: string): Date | null {
    const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(isoDate.trim());
    if (!match) return null;
    const year = Number(match[1]);
    const month = Number(match[2]);
    const day = Number(match[3]);
    const date = new Date(Date.UTC(year, month - 1, day));
    if (
      Number.isNaN(date.getTime()) ||
      date.getUTCFullYear() !== year ||
      date.getUTCMonth() !== month - 1 ||
      date.getUTCDate() !== day
    ) {
      return null;
    }
    return date;
  }

  function formatTripStartDate(isoDate: string): string {
    const date = parseIsoDateUtc(isoDate);
    if (!date) return isoDate;
    return new Intl.DateTimeFormat("en-US", {
      month: "short",
      day: "numeric",
      year: "numeric",
      timeZone: "UTC",
    }).format(date);
  }

  function formatTripDateRange(startDate: string, dayCount: number): string | null {
    const parsedDays = Math.trunc(Number(dayCount));
    if (!Number.isFinite(parsedDays) || parsedDays < 1 || parsedDays > 60) {
      return null;
    }
    const dayUnit = parsedDays === 1 ? "day" : "days";
    if (!startDate.trim()) {
      return `Flexible dates · ${parsedDays} ${dayUnit}`;
    }
    const start = parseIsoDateUtc(startDate);
    if (!start) return null;
    const end = new Date(start.getTime() + (parsedDays - 1) * 86_400_000);
    const sameYear = start.getUTCFullYear() === end.getUTCFullYear();
    const startFmt = new Intl.DateTimeFormat("en-US", {
      month: "short",
      day: "numeric",
      ...(sameYear ? {} : { year: "numeric" }),
      timeZone: "UTC",
    }).format(start);
    const endFmt = new Intl.DateTimeFormat("en-US", {
      month: "short",
      day: "numeric",
      year: "numeric",
      timeZone: "UTC",
    }).format(end);
    if (parsedDays === 1) {
      return `${endFmt} · 1 day`;
    }
    return `${startFmt} – ${endFmt} · ${parsedDays} ${dayUnit}`;
  }

  let tripFormPreview = $derived(formatTripDateRange(formStartDate, formDays));
  let isReducingTripDays = $derived(
    tripModalMode === "edit" &&
      vault.activeTrip !== null &&
      Number.isFinite(Number(formDays)) &&
      Number(formDays) >= 1 &&
      Number(formDays) < vault.activeTrip.dayCount
  );

  function isCuratedCurrency(code: string): boolean {
    return CURATED_CURRENCIES.some((option) => option.code === code);
  }

  let effectiveFormCurrency = $derived(
    formCurrencyChoice === CUSTOM_CURRENCY_OPTION
      ? normalizeCurrencyCode(formCustomCurrency)
      : formCurrencyChoice
  );

  let activeCurrencyPrefix = $derived.by(() => {
    if (effectiveFormCurrency) {
      return getCurrencySymbol(effectiveFormCurrency).trim();
    }
    const rawCustom = formCustomCurrency.trim().toUpperCase();
    return rawCustom || getCurrencySymbol(DEFAULT_TRIP_CURRENCY).trim();
  });

  let tripHasExistingAmounts = $derived.by(() => {
    if (tripModalMode !== "edit" || !vault.activeTrip) return false;
    if (
      vault.activeTrip.budgetMinor !== null &&
      vault.activeTrip.budgetMinor !== undefined
    ) {
      return true;
    }
    if (
      vault.cards.some(
        (card) => card.priceMinMinor !== null && card.priceMinMinor !== undefined
      )
    ) {
      return true;
    }
    return vault.scheduleDays.some((day) =>
      day.sections.some((section) =>
        section.entries.some(
          (entry) =>
            entry.priceMinMinor !== null && entry.priceMinMinor !== undefined
        )
      )
    );
  });

  let showCurrencyRelabelNotice = $derived(
    tripModalMode === "edit" &&
      vault.activeTrip !== null &&
      tripHasExistingAmounts &&
      effectiveFormCurrency !== null &&
      effectiveFormCurrency !== vault.activeTrip.currency
  );

  function captureFocusOrigin() {
    if (document.activeElement instanceof HTMLElement) {
      previouslyFocusedEl = document.activeElement;
    }
  }

  function restoreFocusOrigin() {
    const target = previouslyFocusedEl;
    previouslyFocusedEl = null;
    if (target) {
      queueMicrotask(() => {
        if (target.isConnected) target.focus();
      });
    }
  }

  function closeActiveModal() {
    if (activeModalBusy) return;
    tripModalMode = null;
    showDeleteConfirm = false;
    pendingTrimConfirm = null;
    restoreFocusOrigin();
  }

  function isEditableElement(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    const tag = target.tagName;
    return (
      tag === "INPUT" ||
      tag === "TEXTAREA" ||
      tag === "SELECT" ||
      target.isContentEditable
    );
  }

  // Modal focus entry, Tab focus trap, Escape dismiss, and Canvas shortcut isolation
  $effect(() => {
    if (!anyModalOpen) return;

    const currentMode = tripModalMode;
    const currentDelete = showDeleteConfirm;
    const currentTrim = pendingTrimConfirm;

    void tick().then(() => {
      if (currentMode !== null && titleInputEl) {
        titleInputEl.focus();
      } else if (currentDelete && deleteCancelBtnEl) {
        deleteCancelBtnEl.focus();
      } else if (currentTrim !== null && trimCancelBtnEl) {
        trimCancelBtnEl.focus();
      } else {
        activeDialogEl?.focus();
      }
    });

    const handleModalKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        closeActiveModal();
        return;
      }

      if (event.key === "Tab" && activeDialogEl) {
        const focusables = Array.from(
          activeDialogEl.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)
        );
        if (focusables.length === 0) {
          event.preventDefault();
          return;
        }
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        const activeEl = document.activeElement as HTMLElement | null;
        const inside = activeEl !== null && activeDialogEl.contains(activeEl);

        if (event.shiftKey) {
          if (!inside || activeEl === first || activeEl === activeDialogEl) {
            event.preventDefault();
            last.focus();
          }
        } else {
          if (!inside || activeEl === last) {
            event.preventDefault();
            first.focus();
          }
        }
        return;
      }

      if (!(event.target instanceof Node && activeDialogEl?.contains(event.target))) {
        event.stopPropagation();
      }
    };

    window.addEventListener("keydown", handleModalKeyDown, true);
    return () => {
      window.removeEventListener("keydown", handleModalKeyDown, true);
    };
  });

  // Shell keyboard accelerators: Cmd/Ctrl+\ (sidebar), Cmd/Ctrl+1/2/3 (tabs), Cmd/Ctrl+. (cycle tabs)
  $effect(() => {
    const handleShellShortcut = (event: KeyboardEvent) => {
      if (anyModalOpen) return;
      if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) return;
      if (isEditableElement(event.target) || isEditableElement(document.activeElement)) {
        return;
      }

      if (event.key === "\\") {
        event.preventDefault();
        sidebarCollapsed = !sidebarCollapsed;
      } else if (vault.activeTrip && event.key === "1") {
        event.preventDefault();
        vault.setActiveTab("canvas");
      } else if (vault.activeTrip && event.key === "2") {
        event.preventDefault();
        vault.setActiveTab("schedule");
      } else if (vault.activeTrip && event.key === "3") {
        event.preventDefault();
        vault.setActiveTab("map");
      } else if (event.key === "." && vault.activeTrip) {
        event.preventDefault();
        vault.toggleActiveTab();
      }
    };

    window.addEventListener("keydown", handleShellShortcut);
    return () => {
      window.removeEventListener("keydown", handleShellShortcut);
    };
  });

  onMount(() => {
    void vault.load().catch(vault.reportError.bind(vault));
    return () => vault.dispose();
  });

  function openCreateModal() {
    captureFocusOrigin();
    formTitle = "";
    formStartDate = "";
    formDays = 3;
    formCurrencyChoice = DEFAULT_TRIP_CURRENCY;
    formCustomCurrency = "";
    formBudget = "";
    formTravelMode = DEFAULT_TRAVEL_MODE;
    formDistanceUnit = DEFAULT_DISTANCE_UNIT;
    formError = null;
    tripModalMode = "create";
  }

  function openEditModal() {
    if (!vault.activeTrip) return;
    captureFocusOrigin();
    formTitle = vault.activeTrip.title;
    formStartDate = vault.activeTrip.startDate ?? "";
    formDays = vault.activeTrip.dayCount;
    const currentCurrency =
      normalizeCurrencyCode(vault.activeTrip.currency) ?? DEFAULT_TRIP_CURRENCY;
    if (isCuratedCurrency(currentCurrency)) {
      formCurrencyChoice = currentCurrency;
      formCustomCurrency = "";
    } else {
      formCurrencyChoice = CUSTOM_CURRENCY_OPTION;
      formCustomCurrency = currentCurrency;
    }
    formBudget =
      vault.activeTrip.budgetMinor !== null &&
      vault.activeTrip.budgetMinor !== undefined
        ? formatMinorToInputValue(vault.activeTrip.budgetMinor)
        : "";
    formTravelMode = vault.activeTrip.defaultTravelMode ?? DEFAULT_TRAVEL_MODE;
    formDistanceUnit = vault.activeTrip.distanceUnit ?? DEFAULT_DISTANCE_UNIT;
    formError = null;
    tripModalMode = "edit";
  }

  function openDeleteConfirmModal() {
    if (!vault.activeTrip) return;
    captureFocusOrigin();
    showDeleteConfirm = true;
  }

  async function handleTripFormSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!tripModalMode || submitting) return;

    const trimmedTitle = formTitle.trim();
    if (!trimmedTitle) {
      formError = "Enter a Trip title to continue.";
      titleInputEl?.focus();
      return;
    }

    const resolvedCurrency =
      formCurrencyChoice === CUSTOM_CURRENCY_OPTION
        ? normalizeCurrencyCode(formCustomCurrency)
        : formCurrencyChoice;
    if (!resolvedCurrency) {
      formError = "Enter a 3-letter ISO currency code (for example, NZD).";
      customCurrencyInputEl?.focus();
      return;
    }

    let resolvedBudgetMinor: number | null = null;
    if (formBudget.trim() !== "") {
      const parsedBudget = parseMajorAmountToMinor(formBudget);
      if (!parsedBudget.ok) {
        formError = parsedBudget.error;
        budgetInputEl?.focus();
        return;
      }
      resolvedBudgetMinor = parsedBudget.value;
    }

    formError = null;
    submitting = true;
    try {
      if (tripModalMode === "create") {
        await vault.createTrip({
          title: trimmedTitle,
          startDate: formStartDate.trim() || null,
          dayCount: Number(formDays),
          currency: resolvedCurrency,
          budgetMinor: resolvedBudgetMinor,
          defaultTravelMode: formTravelMode,
          distanceUnit: formDistanceUnit,
        });
      } else if (tripModalMode === "edit" && vault.activeTrip) {
        const result = await vault.updateTrip({
          id: vault.activeTrip.id,
          title: trimmedTitle,
          startDate: formStartDate.trim() || null,
          dayCount: Number(formDays),
          currency: resolvedCurrency,
          budgetMinor: resolvedBudgetMinor,
          defaultTravelMode: formTravelMode,
          distanceUnit: formDistanceUnit,
        });
        if (result.status === "needs_trim_confirmation") {
          pendingTrimConfirm = {
            id: vault.activeTrip.id,
            title: trimmedTitle,
            startDate: formStartDate.trim() || null,
            dayCount: Number(formDays),
            currency: resolvedCurrency,
            budgetMinor: resolvedBudgetMinor,
            defaultTravelMode: formTravelMode,
            distanceUnit: formDistanceUnit,
            trimmedDayCount: result.trimmedDayCount,
            trimmedEntriesCount: result.affectedEntryCount,
          };
          tripModalMode = null;
          return;
        }
      }
      tripModalMode = null;
      restoreFocusOrigin();
    } catch (err) {
      formError = err instanceof Error ? err.message : String(err);
    } finally {
      submitting = false;
    }
  }

  async function handleConfirmTrim(trimMode: TrimDaysMode) {
    if (!pendingTrimConfirm || trimming) return;
    trimAction = trimMode;
    try {
      await vault.updateTrip({
        id: pendingTrimConfirm.id,
        title: pendingTrimConfirm.title,
        startDate: pendingTrimConfirm.startDate,
        dayCount: pendingTrimConfirm.dayCount,
        currency: pendingTrimConfirm.currency,
        budgetMinor: pendingTrimConfirm.budgetMinor,
        defaultTravelMode: pendingTrimConfirm.defaultTravelMode,
        distanceUnit: pendingTrimConfirm.distanceUnit,
        trimMode,
      });
      pendingTrimConfirm = null;
      restoreFocusOrigin();
    } catch (err) {
      vault.reportError(err);
      pendingTrimConfirm = null;
      restoreFocusOrigin();
    } finally {
      trimAction = null;
    }
  }

  async function handleConfirmDelete() {
    if (!vault.activeTrip || deleting) return;
    deleting = true;
    try {
      await vault.deleteTrip(vault.activeTrip.id);
      showDeleteConfirm = false;
      restoreFocusOrigin();
    } catch (err) {
      vault.reportError(err);
      showDeleteConfirm = false;
      restoreFocusOrigin();
    } finally {
      deleting = false;
    }
  }

  function handleChromeKeyDown(e: KeyboardEvent) {
    if (
      e.code === "Space" ||
      e.key === " " ||
      e.key === "Backspace" ||
      e.key === "Delete" ||
      ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "v")
    ) {
      e.stopPropagation();
    }
  }
</script>

<div
  class="h-screen w-screen flex bg-[var(--surface-canvas)] text-[var(--ink-primary)] overflow-hidden"
  inert={anyModalOpen || undefined}
>
  {#if !sidebarCollapsed}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <aside
      aria-label="Trips"
      onkeydown={handleChromeKeyDown}
      class="w-64 shrink-0 border-r border-[var(--border-subtle)] bg-[var(--surface-sidebar)] flex flex-col select-none"
    >
      <div class="h-14 px-3.5 border-b border-[var(--border-subtle)] flex items-center justify-between gap-2 shrink-0">
        <div class="flex items-center gap-2 min-w-0">
          <svg
            viewBox="0 0 20 20"
            fill="none"
            stroke="currentColor"
            stroke-width="1.6"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-[18px] h-[18px] text-[var(--accent)] shrink-0"
          >
            <circle cx="10" cy="10" r="7.5" />
            <polygon points="13.2,6.8 11.4,11.4 6.8,13.2 8.6,8.6" />
          </svg>
          <span class="text-sm font-semibold tracking-tight text-[var(--ink-primary)] truncate">
            Trips
          </span>
          {#if vault.trips.length > 0}
            <span
              class="text-[11px] font-medium tabular-nums text-[var(--ink-muted)] bg-[var(--surface-hover)] px-1.5 py-0.5 rounded-full shrink-0"
            >
              {vault.trips.length}
            </span>
          {/if}
        </div>

        <div class="flex items-center gap-1 shrink-0">
          <button
            type="button"
            onclick={openCreateModal}
            class="tp-btn tp-btn-primary h-7 px-2.5 text-xs"
          >
            + New Trip
          </button>
          <button
            type="button"
            onclick={() => (sidebarCollapsed = true)}
            aria-label="Collapse Trips sidebar"
            title="Collapse sidebar (⌘\)"
            class="tp-btn tp-btn-ghost w-7 h-7 p-0"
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
              <polyline points="10.5,6.25 8.75,8 10.5,9.75" />
            </svg>
          </button>
        </div>
      </div>

      <nav class="flex-1 overflow-y-auto p-2 space-y-1" aria-label="Trips">
        {#if !vault.loading && vault.trips.length === 0}
          <div class="px-3 py-8 text-center">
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
              <path d="M12 21s-6-5.2-6-10a6 6 0 1 1 12 0c0 4.8-6 10-6 10z" />
              <circle cx="12" cy="11" r="2.25" />
            </svg>
            <p class="mt-2.5 text-xs font-medium text-[var(--ink-secondary)]">No Trips yet</p>
            <p class="mt-1 text-[11px] text-[var(--ink-muted)] leading-relaxed">
              Create a Trip above to start collecting ideas.
            </p>
          </div>
        {:else}
          {#each vault.trips as trip (trip.id)}
            {@const isActive = trip.id === vault.activeTripId}
            <button
              type="button"
              onclick={() => void vault.selectTrip(trip.id).catch(vault.reportError.bind(vault))}
              aria-current={isActive ? "page" : undefined}
              class="w-full text-left px-3 py-2 rounded-lg text-sm border transition-colors duration-150 cursor-pointer {isActive
                ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-ink)] font-medium shadow-[var(--shadow-xs)]'
                : 'border-transparent text-[var(--ink-primary)] hover:bg-[var(--surface-hover)]'}"
            >
              <div class="truncate" title={trip.title}>{trip.title}</div>
              <div
                class="text-xs tabular-nums mt-0.5 truncate {isActive
                  ? 'text-[var(--accent-ink-muted)]'
                  : 'text-[var(--ink-muted)]'}"
              >
                {trip.dayCount} {trip.dayCount === 1 ? "day" : "days"}{trip.startDate
                  ? ` · ${formatTripStartDate(trip.startDate)}`
                  : " · Flexible"}
              </div>
            </button>
          {/each}
        {/if}
      </nav>

      <div class="px-3.5 py-3 border-t border-[var(--border-subtle)] bg-[var(--surface-sidebar)] shrink-0">
        <div class="flex items-center gap-1.5">
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-3.5 h-3.5 text-[var(--ink-muted)] shrink-0"
          >
            <path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h2.6l1.4 1.5h5A1.5 1.5 0 0 1 14 6v5.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5v-7z" />
          </svg>
          <span class="text-xs font-medium text-[var(--ink-secondary)]">Vault</span>
        </div>
        <div
          class="mt-1 font-mono text-[11px] text-[var(--ink-muted)] truncate select-text"
          title={vault.vaultPath || undefined}
        >
          {vault.vaultPath || "Initializing…"}
        </div>
      </div>
    </aside>
  {/if}

  <main class="flex-1 flex flex-col min-w-0">
    {#if vault.errorMessage}
      <div
        role="alert"
        aria-live="assertive"
        class="px-5 py-2.5 bg-[var(--danger-soft)] border-b border-[var(--danger-border)] text-xs text-[var(--danger-ink)] flex items-center justify-between gap-3 shrink-0"
      >
        <div class="flex items-center gap-2 min-w-0">
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.6"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-4 h-4 shrink-0 text-[var(--danger)]"
          >
            <circle cx="8" cy="8" r="6.25" />
            <line x1="8" y1="5" x2="8" y2="8.5" />
            <circle cx="8" cy="11" r="0.6" fill="currentColor" stroke="none" />
          </svg>
          <span class="select-text leading-relaxed break-words">{vault.errorMessage}</span>
        </div>
        <button
          type="button"
          aria-label="Clear error"
          onclick={() => vault.clearError()}
          class="w-7 h-7 -mr-1 inline-flex items-center justify-center rounded-md text-[var(--danger-ink)] hover:bg-[var(--danger-border)]/50 transition-colors shrink-0 cursor-pointer"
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
            <path d="M4 4l8 8M12 4l-8 8" />
          </svg>
        </button>
      </div>
    {/if}

    {#if vault.loading}
      <div role="status" aria-live="polite" class="flex-1 flex flex-col min-h-0">
        <div class="h-14 px-5 border-b border-[var(--border-subtle)] bg-[var(--surface-elevated)] flex items-center justify-between shrink-0">
          <div class="space-y-1.5">
            <div class="tp-skeleton h-4 w-44"></div>
            <div class="tp-skeleton h-3 w-28"></div>
          </div>
          <div class="flex items-center gap-2">
            <div class="tp-skeleton h-7 w-20"></div>
            <div class="tp-skeleton h-7 w-20"></div>
          </div>
        </div>
        <div
          class="flex-1 flex flex-col items-center justify-center p-8 gap-6"
          style="background-image: radial-gradient(var(--canvas-dot) 1px, transparent 1px); background-size: 20px 20px;"
        >
          <div class="flex items-start gap-4">
            <div class="tp-skeleton w-52 h-36 rounded-xl border border-[var(--border-subtle)]"></div>
            <div class="tp-skeleton w-52 h-28 rounded-xl border border-[var(--border-subtle)] mt-4"></div>
          </div>
          <span class="text-xs font-medium text-[var(--ink-muted)]">Loading Vault…</span>
        </div>
      </div>
    {:else if vault.activeTrip}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <header
        onkeydown={handleChromeKeyDown}
        class="h-14 px-5 border-b border-[var(--border-subtle)] bg-[var(--surface-elevated)] grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center shrink-0 gap-4 select-none"
      >
        <div class="flex items-center gap-3 min-w-0">
          {#if sidebarCollapsed}
            <button
              type="button"
              onclick={() => (sidebarCollapsed = false)}
              aria-label="Expand Trips sidebar"
              title="Show Trips sidebar (⌘\)"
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
                <polyline points="8.75,6.25 10.5,8 8.75,9.75" />
              </svg>
            </button>
          {/if}

          <div class="min-w-0">
            <h1
              class="text-[17px] leading-snug font-semibold tracking-[-0.015em] text-[var(--ink-primary)] truncate"
              title={vault.activeTrip.title}
            >
              {vault.activeTrip.title}
            </h1>
            <p class="text-xs text-[var(--ink-muted)] tabular-nums mt-0.5 truncate">
              {vault.activeTrip.dayCount} {vault.activeTrip.dayCount === 1 ? "day" : "days"}{vault.activeTrip.startDate
                ? ` · Starts ${formatTripStartDate(vault.activeTrip.startDate)}`
                : " · Flexible dates"}
            </p>
          </div>
        </div>

        <div
          role="tablist"
          aria-label="Trip workspace views"
          class="inline-flex items-center gap-0.5 p-0.5 rounded-lg bg-[var(--surface-hover)] border border-[var(--border-subtle)] shrink-0"
        >
          <button
            bind:this={canvasTabEl}
            id="workspace-tab-canvas"
            type="button"
            role="tab"
            aria-selected={vault.activeTab === "canvas"}
            aria-controls="workspace-panel-canvas"
            tabindex={vault.activeTab === "canvas" ? 0 : -1}
            title="Canvas (⌘1)"
            onclick={() => vault.setActiveTab("canvas")}
            onkeydown={handleWorkspaceTabKeyDown}
            class="inline-flex items-center gap-1.5 h-7 px-3 rounded-md text-xs transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {vault.activeTab === 'canvas'
              ? 'bg-[var(--surface-elevated)] text-[var(--ink-primary)] font-semibold shadow-[var(--shadow-xs)]'
              : 'text-[var(--ink-secondary)] font-medium hover:text-[var(--ink-primary)]'}"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              class="w-3.5 h-3.5 shrink-0 {vault.activeTab === 'canvas' ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'}"
            >
              <rect x="2" y="2.5" width="5" height="5" rx="1" />
              <rect x="9" y="2.5" width="5" height="4" rx="1" />
              <rect x="2" y="9.5" width="5" height="4" rx="1" />
              <rect x="9" y="8.5" width="5" height="5" rx="1" />
            </svg>
            <span>Canvas</span>
          </button>

          <button
            bind:this={scheduleTabEl}
            id="workspace-tab-schedule"
            type="button"
            role="tab"
            aria-selected={vault.activeTab === "schedule"}
            aria-controls="workspace-panel-schedule"
            tabindex={vault.activeTab === "schedule" ? 0 : -1}
            title="Schedule (⌘2)"
            onclick={() => vault.setActiveTab("schedule")}
            onkeydown={handleWorkspaceTabKeyDown}
            class="inline-flex items-center gap-1.5 h-7 px-3 rounded-md text-xs transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {vault.activeTab === 'schedule'
              ? 'bg-[var(--surface-elevated)] text-[var(--ink-primary)] font-semibold shadow-[var(--shadow-xs)]'
              : 'text-[var(--ink-secondary)] font-medium hover:text-[var(--ink-primary)]'}"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              class="w-3.5 h-3.5 shrink-0 {vault.activeTab === 'schedule' ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'}"
            >
              <rect x="2" y="3" width="12" height="10.5" rx="1.75" />
              <line x1="2" y1="6.5" x2="14" y2="6.5" />
              <line x1="5.25" y1="1.75" x2="5.25" y2="4" />
              <line x1="10.75" y1="1.75" x2="10.75" y2="4" />
            </svg>
            <span>Schedule</span>
            {#if totalScheduledEntries > 0}
              <span
                class="text-[11px] font-medium tabular-nums px-1.5 py-0.25 rounded-full {vault.activeTab === 'schedule'
                  ? 'bg-[var(--accent-soft)] text-[var(--accent-ink)]'
                  : 'bg-[var(--surface-active)] text-[var(--ink-secondary)]'}"
              >
                {totalScheduledEntries}
              </span>
            {/if}
          </button>

          <button
            bind:this={mapTabEl}
            id="workspace-tab-map"
            type="button"
            role="tab"
            aria-selected={vault.activeTab === "map"}
            aria-controls="workspace-panel-map"
            tabindex={vault.activeTab === "map" ? 0 : -1}
            title="Map (⌘3)"
            onclick={() => vault.setActiveTab("map")}
            onkeydown={handleWorkspaceTabKeyDown}
            class="inline-flex items-center gap-1.5 h-7 px-3 rounded-md text-xs transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {vault.activeTab === 'map'
              ? 'bg-[var(--surface-elevated)] text-[var(--ink-primary)] font-semibold shadow-[var(--shadow-xs)]'
              : 'text-[var(--ink-secondary)] font-medium hover:text-[var(--ink-primary)]'}"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              class="w-3.5 h-3.5 shrink-0 {vault.activeTab === 'map' ? 'text-[var(--accent)]' : 'text-[var(--ink-muted)]'}"
            >
              <polygon points="1.75,3.5 5.75,2.25 10.25,3.75 14.25,2.5 14.25,12.5 10.25,13.75 5.75,12.25 1.75,13.5" />
              <line x1="5.75" y1="2.25" x2="5.75" y2="12.25" />
              <line x1="10.25" y1="3.75" x2="10.25" y2="13.75" />
            </svg>
            <span>Map</span>
          </button>
        </div>

        <div class="flex items-center justify-end gap-2 shrink-0">
          <button
            type="button"
            onclick={openEditModal}
            class="tp-btn tp-btn-secondary h-8 px-3 text-xs"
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
              <path d="M11.2 2.8a1.5 1.5 0 0 1 2.1 2.1L5.8 12.4 2.5 13.5l1.1-3.3 7.6-7.4z" />
            </svg>
            Edit Trip
          </button>

          <button
            type="button"
            onclick={openDeleteConfirmModal}
            class="tp-btn tp-btn-danger-quiet h-8 px-2.5 text-xs ml-0.5"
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
              <path d="M2.75 4.25h10.5M6 4.25V3a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1v1.25M4.25 4.25l.65 8.5a1.25 1.25 0 0 0 1.25 1.15h3.7a1.25 1.25 0 0 0 1.25-1.15l.65-8.5" />
            </svg>
            Delete Trip
          </button>
        </div>
      </header>

      {#if vault.activeTab === "canvas"}
        <div
          id="workspace-panel-canvas"
          role="tabpanel"
          aria-labelledby="workspace-tab-canvas"
          class="flex-1 flex min-h-0 overflow-hidden"
        >
          <Canvas />
        </div>
      {:else if vault.activeTab === "schedule"}
        <div
          id="workspace-panel-schedule"
          role="tabpanel"
          aria-labelledby="workspace-tab-schedule"
          class="flex-1 flex min-h-0 overflow-hidden"
        >
          <ScheduleBoard />
        </div>
      {:else}
        <div
          id="workspace-panel-map"
          role="tabpanel"
          aria-labelledby="workspace-tab-map"
          class="flex-1 flex min-h-0 overflow-hidden"
        >
          <MapView modalOpen={anyModalOpen} {sidebarCollapsed} />
        </div>
      {/if}
    {:else}
      <div
        class="relative flex-1 flex flex-col items-center justify-center p-8 text-center"
        style="background-image: radial-gradient(var(--canvas-dot) 1px, transparent 1px); background-size: 20px 20px;"
      >
        {#if sidebarCollapsed}
          <button
            type="button"
            onclick={() => (sidebarCollapsed = false)}
            aria-label="Expand Trips sidebar"
            title="Show Trips sidebar (⌘\)"
            class="tp-btn tp-btn-secondary w-[30px] h-[30px] p-0 absolute top-3.5 left-4"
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
              <polyline points="8.75,6.25 10.5,8 8.75,9.75" />
            </svg>
          </button>
        {/if}

        <div class="max-w-lg w-full flex flex-col items-center">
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
              <circle cx="12" cy="12" r="9" />
              <polygon points="16.2,7.8 14,14 7.8,16.2 10,10" />
            </svg>
          </div>

          <h2 class="mt-5 text-xl font-semibold tracking-[-0.02em] text-[var(--ink-primary)]">
            Welcome to Trip Planner
          </h2>
          <p class="text-sm text-[var(--ink-secondary)] mt-2 max-w-md leading-relaxed">
            Turn scattered travel inspiration into a day-by-day itinerary—all stored locally in your Vault.
          </p>

          <button
            type="button"
            onclick={openCreateModal}
            class="tp-btn tp-btn-primary mt-6 px-4 py-2.5 text-sm"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              aria-hidden="true"
              class="w-4 h-4 shrink-0"
            >
              <path d="M8 3.25v9.5M3.25 8h9.5" />
            </svg>
            Create First Trip
          </button>

          <div class="mt-10 pt-6 border-t border-[var(--border-subtle)] grid grid-cols-3 gap-5 text-left w-full">
            <div>
              <div class="flex items-center gap-1.5 text-xs font-semibold text-[var(--ink-primary)]">
                <svg
                  viewBox="0 0 16 16"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                  class="w-4 h-4 text-[var(--accent)] shrink-0"
                >
                  <rect x="2" y="2.5" width="5" height="5" rx="1" />
                  <rect x="9" y="2.5" width="5" height="4" rx="1" />
                  <rect x="2" y="9.5" width="5" height="4" rx="1" />
                  <rect x="9" y="8.5" width="5" height="5" rx="1" />
                </svg>
                Canvas
              </div>
              <p class="mt-1 text-xs text-[var(--ink-muted)] leading-relaxed">
                Collect images, links, and notes into color-coded Groups.
              </p>
            </div>

            <div>
              <div class="flex items-center gap-1.5 text-xs font-semibold text-[var(--ink-primary)]">
                <svg
                  viewBox="0 0 16 16"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                  class="w-4 h-4 text-[var(--accent)] shrink-0"
                >
                  <rect x="2" y="3" width="12" height="10.5" rx="1.75" />
                  <line x1="2" y1="6.5" x2="14" y2="6.5" />
                  <line x1="5.25" y1="1.75" x2="5.25" y2="4" />
                  <line x1="10.75" y1="1.75" x2="10.75" y2="4" />
                </svg>
                Schedule
              </div>
              <p class="mt-1 text-xs text-[var(--ink-muted)] leading-relaxed">
                Drag Cards onto days and custom Sections.
              </p>
            </div>

            <div>
              <div class="flex items-center gap-1.5 text-xs font-semibold text-[var(--ink-primary)]">
                <svg
                  viewBox="0 0 16 16"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                  class="w-4 h-4 text-[var(--accent)] shrink-0"
                >
                  <path d="M8 2.5v7.5M5.25 5.25L8 2.5l2.75 2.75" />
                  <path d="M3 10.5v2a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1v-2" />
                </svg>
                Itinerary
              </div>
              <p class="mt-1 text-xs text-[var(--ink-muted)] leading-relaxed">
                Export offline HTML or print-ready PDF anytime.
              </p>
            </div>
          </div>
        </div>
      </div>
    {/if}
  </main>
</div>

{#if tripModalMode}
  <div
    bind:this={activeDialogEl}
    tabindex="-1"
    class="tp-modal-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="trip-modal-heading"
    onkeydown={(e) => e.stopPropagation()}
    onpointerdown={(e) => {
      if (e.target === e.currentTarget && !activeModalBusy) closeActiveModal();
    }}
  >
    <form
      onsubmit={handleTripFormSubmit}
      class="tp-modal-panel w-full max-w-md p-5 space-y-4"
    >
      <div class="flex items-center justify-between gap-3">
        <h2 id="trip-modal-heading" class="text-base font-semibold text-[var(--ink-primary)]">
          {tripModalMode === "create" ? "New Trip" : "Edit Trip"}
        </h2>
        <button
          type="button"
          aria-label="Close dialog"
          disabled={submitting}
          onclick={closeActiveModal}
          class="tp-btn tp-btn-ghost w-7 h-7 p-0 -mr-1"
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
            <path d="M4 4l8 8M12 4l-8 8" />
          </svg>
        </button>
      </div>

      {#if formError}
        <div
          id="trip-form-error"
          role="alert"
          class="flex items-start gap-2 text-xs text-[var(--danger-ink)] bg-[var(--danger-soft)] border border-[var(--danger-border)] rounded-lg px-3 py-2"
        >
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.6"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-3.5 h-3.5 shrink-0 mt-0.5 text-[var(--danger)]"
          >
            <circle cx="8" cy="8" r="6.25" />
            <line x1="8" y1="5" x2="8" y2="8.5" />
            <circle cx="8" cy="11" r="0.6" fill="currentColor" stroke="none" />
          </svg>
          <span class="select-text leading-relaxed">{formError}</span>
        </div>
      {/if}

      <div class="space-y-1.5">
        <label for="trip-form-title" class="block text-xs font-medium text-[var(--ink-secondary)]">
          Trip Title
        </label>
        <input
          bind:this={titleInputEl}
          id="trip-form-title"
          type="text"
          bind:value={formTitle}
          oninput={() => {
            if (formError) formError = null;
          }}
          placeholder="e.g. Siquijor Island"
          required
          aria-invalid={formError ? "true" : undefined}
          aria-describedby={formError ? "trip-form-error" : undefined}
          class="tp-input px-3 py-2 text-sm"
        />
      </div>

      <div class="grid grid-cols-2 gap-3">
        <div class="space-y-1.5">
          <label for="trip-form-start" class="block text-xs font-medium text-[var(--ink-secondary)]">
            Start Date (optional)
          </label>
          <input
            id="trip-form-start"
            type="date"
            bind:value={formStartDate}
            class="tp-input px-3 py-2 text-sm tabular-nums"
          />
          <p class="text-[11px] text-[var(--ink-muted)]">Leave blank for flexible dates</p>
        </div>

        <div class="space-y-1.5">
          <label for="trip-form-days" class="block text-xs font-medium text-[var(--ink-secondary)]">
            Days
          </label>
          <input
            id="trip-form-days"
            type="number"
            min="1"
            max="60"
            bind:value={formDays}
            class="tp-input px-3 py-2 text-sm tabular-nums"
          />
          <p class="text-[11px] text-[var(--ink-muted)] tabular-nums">1–60 days</p>
        </div>
      </div>

      <div class="grid grid-cols-2 gap-3">
        <div class="space-y-1.5">
          <label for="trip-form-currency" class="block text-xs font-medium text-[var(--ink-secondary)]">
            Currency
          </label>
          <select
            id="trip-form-currency"
            bind:value={formCurrencyChoice}
            onchange={() => {
              if (formError) formError = null;
              if (formCurrencyChoice === CUSTOM_CURRENCY_OPTION) {
                void tick().then(() => customCurrencyInputEl?.focus());
              }
            }}
            class="tp-input px-2.5 py-2 text-sm"
          >
            {#each CURATED_CURRENCIES as option (option.code)}
              <option value={option.code}>
                {option.code} ({option.symbol.trim()}) — {option.name}
              </option>
            {/each}
            <option value={CUSTOM_CURRENCY_OPTION}>Custom ISO…</option>
          </select>
          {#if formCurrencyChoice === CUSTOM_CURRENCY_OPTION}
            <input
              bind:this={customCurrencyInputEl}
              id="trip-form-custom-currency"
              type="text"
              aria-label="Custom ISO currency code"
              maxlength="3"
              value={formCustomCurrency}
              oninput={(e) => {
                formCustomCurrency = (e.currentTarget as HTMLInputElement).value.toUpperCase();
                if (formError) formError = null;
              }}
              placeholder="e.g. NZD"
              class="tp-input px-3 py-1.5 text-sm uppercase tracking-wider tabular-nums"
            />
          {/if}
        </div>

        <div class="space-y-1.5">
          <label for="trip-form-budget" class="block text-xs font-medium text-[var(--ink-secondary)]">
            Budget (optional)
          </label>
          <div class="flex items-center rounded-[var(--tp-radius-md)] border border-[var(--border-default)] bg-[var(--surface-elevated)] hover:border-[var(--border-strong)] focus-within:border-[var(--accent)] focus-within:shadow-[0_0_0_3px_var(--accent-ring)] transition-[border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)]">
            <span
              aria-hidden="true"
              class="pl-3 pr-1.5 text-xs font-medium text-[var(--ink-muted)] tabular-nums select-none shrink-0"
            >
              {activeCurrencyPrefix}
            </span>
            <input
              bind:this={budgetInputEl}
              id="trip-form-budget"
              type="text"
              inputmode="decimal"
              bind:value={formBudget}
              oninput={() => {
                if (formError) formError = null;
              }}
              placeholder="No limit"
              class="w-full min-w-0 bg-transparent pr-3 py-2 text-sm text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] tabular-nums focus:outline-none"
            />
          </div>
          <p class="text-[11px] text-[var(--ink-muted)]">Optional spending cap</p>
        </div>
      </div>

      <div class="grid grid-cols-2 gap-3">
        <div class="space-y-1.5">
          <label for="trip-form-travel-mode" class="block text-xs font-medium text-[var(--ink-secondary)]">
            Default Travel Mode
          </label>
          <select
            id="trip-form-travel-mode"
            bind:value={formTravelMode}
            onchange={() => {
              if (formError) formError = null;
            }}
            class="tp-input px-2.5 py-2 text-sm"
          >
            {#each TRAVEL_MODES as mode (mode)}
              <option value={mode}>{TRAVEL_MODE_LABELS[mode]}</option>
            {/each}
          </select>
        </div>

        <div class="space-y-1.5">
          <span id="trip-form-distance-unit-label" class="block text-xs font-medium text-[var(--ink-secondary)]">
            Distance Unit
          </span>
          <div
            role="group"
            aria-labelledby="trip-form-distance-unit-label"
            class="grid grid-cols-2 gap-0.5 p-0.5 rounded-lg bg-[var(--surface-hover)] border border-[var(--border-subtle)]"
          >
            <button
              type="button"
              aria-pressed={formDistanceUnit === "km"}
              onclick={() => {
                formDistanceUnit = "km";
                if (formError) formError = null;
              }}
              class="h-8 px-2 rounded-md text-xs transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {formDistanceUnit === 'km'
                ? 'bg-[var(--surface-elevated)] text-[var(--ink-primary)] font-semibold shadow-[var(--shadow-xs)]'
                : 'text-[var(--ink-secondary)] font-medium hover:text-[var(--ink-primary)]'}"
            >
              Kilometers (km)
            </button>
            <button
              type="button"
              aria-pressed={formDistanceUnit === "mi"}
              onclick={() => {
                formDistanceUnit = "mi";
                if (formError) formError = null;
              }}
              class="h-8 px-2 rounded-md text-xs transition-[background-color,color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {formDistanceUnit === 'mi'
                ? 'bg-[var(--surface-elevated)] text-[var(--ink-primary)] font-semibold shadow-[var(--shadow-xs)]'
                : 'text-[var(--ink-secondary)] font-medium hover:text-[var(--ink-primary)]'}"
            >
              Miles (mi)
            </button>
          </div>
        </div>
      </div>

      {#if showCurrencyRelabelNotice}
        <div
          role="status"
          class="bg-[var(--warning-soft)] border border-[var(--warning-border)] text-[var(--warning-ink)] text-xs rounded-lg px-3 py-2 leading-relaxed"
        >
          Changing currency updates display labels only — existing numbers are not converted.
        </div>
      {/if}

      {#if tripFormPreview}
        <div
          class="flex items-center gap-2 px-3 py-2 rounded-lg bg-[var(--surface-sidebar)] border border-[var(--border-subtle)] text-xs text-[var(--ink-secondary)] tabular-nums"
        >
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-3.5 h-3.5 text-[var(--accent)] shrink-0"
          >
            <rect x="2" y="3" width="12" height="10.5" rx="1.75" />
            <line x1="2" y1="6.5" x2="14" y2="6.5" />
            <line x1="5.25" y1="1.75" x2="5.25" y2="4" />
            <line x1="10.75" y1="1.75" x2="10.75" y2="4" />
          </svg>
          <span>{tripFormPreview}</span>
        </div>
      {/if}

      {#if isReducingTripDays && vault.activeTrip}
        <div
          class="bg-[var(--warning-soft)] border border-[var(--warning-border)] text-[var(--warning-ink)] text-xs rounded-lg px-3 py-2 leading-relaxed"
        >
          Reducing from {vault.activeTrip.dayCount} to {formDays}
          {Number(formDays) === 1 ? "day" : "days"}. Any scheduled entries on removed days will prompt before saving.
        </div>
      {/if}

      <div class="flex justify-end gap-2 pt-2">
        <button
          type="button"
          disabled={submitting}
          onclick={closeActiveModal}
          class="tp-btn tp-btn-secondary px-3 py-1.5 text-sm"
        >
          Cancel
        </button>
        <button
          type="submit"
          disabled={submitting}
          aria-busy={submitting}
          class="tp-btn tp-btn-primary px-3.5 py-1.5 text-sm"
        >
          {#if submitting}
            {tripModalMode === "create" ? "Creating…" : "Saving…"}
          {:else}
            {tripModalMode === "create" ? "Create Trip" : "Save Changes"}
          {/if}
        </button>
      </div>
    </form>
  </div>
{/if}

{#if showDeleteConfirm && vault.activeTrip}
  <div
    bind:this={activeDialogEl}
    tabindex="-1"
    class="tp-modal-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="delete-trip-heading"
    aria-describedby="delete-trip-description"
    onkeydown={(e) => e.stopPropagation()}
    onpointerdown={(e) => {
      if (e.target === e.currentTarget && !activeModalBusy) closeActiveModal();
    }}
  >
    <div class="tp-modal-panel w-full max-w-md p-5 space-y-4">
      <div class="flex items-start justify-between gap-3">
        <div class="flex items-center gap-3 min-w-0">
          <div
            class="w-9 h-9 rounded-full bg-[var(--danger-soft)] text-[var(--danger)] border border-[var(--danger-border)] flex items-center justify-center shrink-0"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              class="w-4 h-4"
            >
              <path d="M2.75 4.25h10.5M6 4.25V3a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1v1.25M4.25 4.25l.65 8.5a1.25 1.25 0 0 0 1.25 1.15h3.7a1.25 1.25 0 0 0 1.25-1.15l.65-8.5" />
            </svg>
          </div>
          <h2 id="delete-trip-heading" class="text-base font-semibold text-[var(--ink-primary)]">
            Delete Trip
          </h2>
        </div>

        <button
          type="button"
          aria-label="Close dialog"
          disabled={deleting}
          onclick={closeActiveModal}
          class="tp-btn tp-btn-ghost w-7 h-7 p-0 -mr-1 shrink-0"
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
            <path d="M4 4l8 8M12 4l-8 8" />
          </svg>
        </button>
      </div>

      <p id="delete-trip-description" class="text-sm text-[var(--ink-secondary)] leading-relaxed">
        Delete <span class="font-medium text-[var(--ink-primary)] break-words">"{vault.activeTrip.title}"</span>? This will permanently remove the Trip, its Schedule, and all saved media from your Vault.
      </p>

      <div class="flex justify-end gap-2 pt-2">
        <button
          bind:this={deleteCancelBtnEl}
          type="button"
          disabled={deleting}
          onclick={closeActiveModal}
          class="tp-btn tp-btn-secondary px-3 py-1.5 text-sm"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={handleConfirmDelete}
          disabled={deleting}
          aria-busy={deleting}
          class="tp-btn tp-btn-danger-solid px-3.5 py-1.5 text-sm"
        >
          {deleting ? "Deleting…" : "Confirm Delete"}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if pendingTrimConfirm}
  <div
    bind:this={activeDialogEl}
    tabindex="-1"
    class="tp-modal-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="trim-days-heading"
    aria-describedby="trim-days-description"
    onkeydown={(e) => e.stopPropagation()}
    onpointerdown={(e) => {
      if (e.target === e.currentTarget && !activeModalBusy) closeActiveModal();
    }}
  >
    <div class="tp-modal-panel w-full max-w-md p-5 space-y-4">
      <div class="flex items-start justify-between gap-3">
        <div class="flex items-center gap-3 min-w-0">
          <div
            class="w-9 h-9 rounded-full bg-[var(--warning-soft)] text-[var(--warning-ink)] border border-[var(--warning-border)] flex items-center justify-center shrink-0"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              class="w-4 h-4"
            >
              <path d="M7.14 2.75 1.9 11.8a1 1 0 0 0 .86 1.5h10.48a1 1 0 0 0 .86-1.5L8.86 2.75a1 1 0 0 0-1.72 0z" />
              <line x1="8" y1="6.25" x2="8" y2="9.25" />
              <circle cx="8" cy="11.25" r="0.6" fill="currentColor" stroke="none" />
            </svg>
          </div>
          <h2 id="trim-days-heading" class="text-base font-semibold text-[var(--ink-primary)]">
            Trim Trip Days
          </h2>
        </div>

        <button
          type="button"
          aria-label="Close dialog"
          disabled={trimming}
          onclick={closeActiveModal}
          class="tp-btn tp-btn-ghost w-7 h-7 p-0 -mr-1 shrink-0"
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
            <path d="M4 4l8 8M12 4l-8 8" />
          </svg>
        </button>
      </div>

      <p id="trim-days-description" class="text-sm text-[var(--ink-secondary)] leading-relaxed">
        Shortening this Trip removes {pendingTrimConfirm.trimmedDayCount}
        {pendingTrimConfirm.trimmedDayCount === 1 ? "day" : "days"} containing
        <span class="font-medium text-[var(--ink-primary)] tabular-nums">
          {pendingTrimConfirm.trimmedEntriesCount}
          {pendingTrimConfirm.trimmedEntriesCount === 1
            ? "Schedule Entry"
            : "Schedule Entries"}
        </span>.
        Would you like to move them into Day {pendingTrimConfirm.dayCount}'s All-Day Section or delete them?
      </p>

      <div class="flex flex-col gap-2 pt-1">
        <button
          type="button"
          onclick={() => handleConfirmTrim("move_to_last_day_all_day")}
          disabled={trimming}
          aria-busy={trimAction === "move_to_last_day_all_day"}
          class="tp-btn tp-btn-primary w-full px-3.5 py-2 text-sm"
        >
          {trimAction === "move_to_last_day_all_day" ? "Moving…" : "Move to Last Day's All-Day"}
        </button>
        <button
          type="button"
          onclick={() => handleConfirmTrim("delete_entries")}
          disabled={trimming}
          aria-busy={trimAction === "delete_entries"}
          class="tp-btn tp-btn-danger-outline w-full px-3.5 py-2 text-sm"
        >
          {trimAction === "delete_entries" ? "Deleting…" : "Delete Entries"}
        </button>
        <div class="pt-1 border-t border-[var(--border-subtle)]">
          <button
            bind:this={trimCancelBtnEl}
            type="button"
            onclick={closeActiveModal}
            disabled={trimming}
            class="tp-btn tp-btn-ghost w-full px-3.5 py-2 text-sm"
          >
            Cancel
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
