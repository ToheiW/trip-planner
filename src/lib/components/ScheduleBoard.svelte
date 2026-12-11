<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type {
    Card,
    DayTravelSummary,
    Location,
    RoutePairQuery,
    ScheduleDay,
    ScheduleEntry,
    Section,
    TravelLeg,
    TravelMode,
  } from "../domain/types";
  import {
    DEFAULT_TRIP_CURRENCY,
    formatMinorAmount,
    formatMinorToInputValue,
    formatPriceRange,
    getCurrencySymbol,
    parseMajorAmountToMinor,
    resolveEffectiveEntryPrice,
    type BudgetRollup,
    type BudgetStatus,
    type EffectiveEntryPrice,
  } from "../domain/budget";
  import {
    buildAppleMapsUrl,
    formatDistance,
    formatDuration,
    formatRouteLabel,
    TRAVEL_MODE_LABELS,
    TRAVEL_MODES,
  } from "../domain/location";
  import { formatDayTabLabel } from "../domain/scheduleFormat";
  import { getCategoryColorStyle } from "../domain/categories";
  import { useVault } from "../state/vaultContext";
  import LocationSearchInput from "./LocationSearchInput.svelte";
  import ScheduleCardsTray from "./ScheduleCardsTray.svelte";
  import TravelModeIcon from "./TravelModeIcon.svelte";

  const QUICK_PICK_SECTIONS = ["Morning", "Afternoon", "Evening"] as const;

  const vault = useVault();

  let trip = $derived(vault.activeTrip);
  let currency = $derived(trip?.currency ?? DEFAULT_TRIP_CURRENCY);
  let currencySymbol = $derived(getCurrencySymbol(currency));
  let days = $derived(vault.scheduleDays);
  let categories = $derived(vault.categories);
  let highlightedEntryId = $derived(vault.highlightedEntryId);
  let categoryMap = $derived(vault.categoryMap);
  let cardById = $derived(new Map(vault.cards.map((c) => [c.id, c])));
  let budgetSummary = $derived(vault.budgetSummary);
  let dayBudgetMap = $derived(vault.dayBudgetMap);
  let sectionBudgetMap = $derived(vault.sectionBudgetMap);
  let overallTotalLabel = $derived(formatRollupLabel(budgetSummary.total));
  let defaultTravelMode = $derived(vault.defaultTravelMode);
  let distanceUnit = $derived(vault.distanceUnit);
  let dayTravelSummaryMap = $derived(vault.dayTravelSummaryMap);
  let scheduleTravelLegsMap = $derived(vault.scheduleTravelLegsMap);

  let totalTripEntries = $derived(
    days.reduce(
      (sum, d) =>
        sum + d.sections.reduce((secSum, s) => secSum + s.entries.length, 0),
      0
    )
  );
  let totalSectionsCount = $derived(
    days.reduce((sum, d) => sum + d.sections.length, 0)
  );
  let unscheduledCardCount = $derived(
    vault.cards.filter((card) => !vault.cardScheduleMap.has(card.id)).length
  );

  let trayOpen = $state(true);
  let trayQuickScheduleOpen = $state(false);

  let boardError = $state<string | null>(null);
  let formError = $state<string | null>(null);
  let busyAction = $state<string | null>(null);

  // Inline section/entry forms
  let addingSectionDayId = $state<string | null>(null);
  let newSectionName = $state("");
  let editingSectionId = $state<string | null>(null);
  let editingSectionName = $state("");
  let confirmDeleteSectionId = $state<string | null>(null);

  let addingEntrySectionId = $state<string | null>(null);
  let newEntryTitle = $state("");
  let newEntryNotes = $state("");
  let newEntryPriceMin = $state("");
  let newEntryPriceMax = $state("");
  let newEntryCategoryId = $state("");
  let newEntryLocation = $state<Location | null>(null);

  let editingEntryId = $state<string | null>(null);
  let editingEntryIsLinked = $state(false);
  let editingEntryFocusTarget = $state<"default" | "price">("default");
  let editEntryTitle = $state("");
  let editEntryNotes = $state("");
  let editEntryPriceMin = $state("");
  let editEntryPriceMax = $state("");
  let editEntryCategoryId = $state("");
  let editEntryLocation = $state<Location | null>(null);
  let editEntryInitialPriceMin = $state<number | null>(null);
  let editEntryInitialPriceMax = $state<number | null>(null);
  let editEntryInitialCategoryId = $state<string | null>(null);
  let editEntryInitialLocation = $state<Location | null>(null);
  let editEntryHasOverride = $state(false);
  let editEntryLinkedCardPriceLabel = $state<string | null>(null);
  let formErrorField = $state<"title" | "price" | "section" | null>(null);

  // Travel mode switcher & per-leg override popover state
  let savingTravelMode = $state(false);
  let legPickerEntryId = $state<string | null>(null);
  let legPickerPosition = $state<{ top: number; left: number } | null>(null);
  let legPickerEl = $state<HTMLDivElement | null>(null);
  let legPickerTriggerEl: HTMLButtonElement | null = null;
  let updatingLegEntryId = $state<string | null>(null);
  let activePickerLeg = $derived(
    legPickerEntryId ? scheduleTravelLegsMap.get(legPickerEntryId) ?? null : null
  );

  let expandedNoteIds = $state<Record<string, boolean>>({});
  let failedImagePaths = $state<Record<string, boolean>>({});

  // Drag & drop state
  let draggedTrayCardId = $state<string | null>(null);
  let draggedEntryId = $state<string | null>(null);
  let draggedDayId = $state<string | null>(null);
  let dropTargetSectionId = $state<string | null>(null);
  let dropTargetEntryId = $state<string | null>(null);
  let dropTargetDayId = $state<string | null>(null);

  // Budget & Category breakdown popover state
  let showBudgetDialog = $state(false);
  let budgetInput = $state("");
  let budgetError = $state<string | null>(null);
  let savingBudget = $state(false);

  // Export Itinerary popover state
  let showExportDialog = $state(false);
  let includeBackupIdeas = $state(false);
  let includeBudget = $state(false);
  let exportingFormat = $state<"html" | "pdf" | null>(null);
  let exportError = $state<string | null>(null);
  let exportSuccessMessage = $state<string | null>(null);

  let boardScrollEl = $state<HTMLDivElement | null>(null);
  let budgetAnchorEl = $state<HTMLDivElement | null>(null);
  let budgetTriggerEl = $state<HTMLButtonElement | null>(null);
  let budgetDialogEl = $state<HTMLDivElement | null>(null);
  let exportAnchorEl = $state<HTMLDivElement | null>(null);
  let exportTriggerEl = $state<HTMLButtonElement | null>(null);
  let exportDialogEl = $state<HTMLDivElement | null>(null);
  let exportSuccessTimer: ReturnType<typeof setTimeout> | null = null;

  function autofocus(node: HTMLElement, enabled = true) {
    if (!enabled) return;
    queueMicrotask(() => {
      if (node.isConnected) {
        node.focus();
      }
    });
  }

  function formatError(err: unknown): string {
    return err instanceof Error ? err.message : String(err);
  }

  function closeInlineEditors() {
    addingSectionDayId = null;
    newSectionName = "";
    editingSectionId = null;
    editingSectionName = "";
    confirmDeleteSectionId = null;
    addingEntrySectionId = null;
    newEntryTitle = "";
    newEntryNotes = "";
    newEntryPriceMin = "";
    newEntryPriceMax = "";
    newEntryCategoryId = "";
    newEntryLocation = null;
    editingEntryId = null;
    editingEntryFocusTarget = "default";
    editEntryTitle = "";
    editEntryNotes = "";
    editEntryPriceMin = "";
    editEntryPriceMax = "";
    editEntryCategoryId = "";
    editEntryLocation = null;
    editEntryInitialPriceMin = null;
    editEntryInitialPriceMax = null;
    editEntryInitialCategoryId = null;
    editEntryInitialLocation = null;
    editEntryHasOverride = false;
    editEntryLinkedCardPriceLabel = null;
    formError = null;
    formErrorField = null;
  }

  function locationsEqual(a: Location | null, b: Location | null): boolean {
    if (a === b) return true;
    if (!a || !b) return false;
    return (
      a.name === b.name &&
      (a.address ?? null) === (b.address ?? null) &&
      a.latitude === b.latitude &&
      a.longitude === b.longitude
    );
  }

  function formatDayTravelText(summary: DayTravelSummary): string {
    if (summary.totalDistanceMeters === 0 && !summary.hasEstimates) {
      return "Same spot";
    }
    const dist = formatDistance(summary.totalDistanceMeters, distanceUnit);
    if (!summary.hasEstimates) {
      return `${formatDuration(summary.totalDurationSeconds)} · ${dist}`;
    }
    if (summary.routedLegCount > 0) {
      return `${formatDuration(summary.totalDurationSeconds)} · ~${dist}`;
    }
    return `~${dist}`;
  }

  function formatDayTravelAriaLabel(summary: DayTravelSummary): string {
    const base = formatDayTravelText(summary);
    const legsLabel = `${summary.legCount} travel ${summary.legCount === 1 ? "leg" : "legs"}`;
    if (summary.hasEstimates) {
      return `Daily travel total (${legsLabel}, includes ${summary.estimatedLegCount} straight-line ${summary.estimatedLegCount === 1 ? "estimate" : "estimates"}): ${base}`;
    }
    return `Daily travel total (${legsLabel}): ${base}`;
  }

  function formatLegAriaLabel(leg: TravelLeg, label: string): string {
    const modeLabel = TRAVEL_MODE_LABELS[leg.travelMode];
    const overrideSuffix = leg.isModeOverride ? " (custom mode)" : "";
    const estimateSuffix = leg.isEstimate ? ", straight-line estimate" : "";
    return `Travel leg from ${leg.fromTitle} to ${leg.toTitle}: ${label} by ${modeLabel}${overrideSuffix}${estimateSuffix}. Click to change mode`;
  }

  function formatLegTooltip(leg: TravelLeg): string {
    const parts: string[] = [];
    if (leg.crossesSection) {
      parts.push(`From ${leg.fromTitle}`);
    }
    if (leg.isEstimate) {
      parts.push("Straight-line estimate — route loading or unavailable");
    } else if (leg.isModeOverride) {
      parts.push(`Custom mode: ${TRAVEL_MODE_LABELS[leg.travelMode]}`);
    }
    parts.push("Click to change travel mode");
    return parts.join(" · ");
  }

  function updateLegPickerPosition(trigger: HTMLButtonElement) {
    const rect = trigger.getBoundingClientRect();
    const popoverWidth = 204;
    const popoverMaxHeight = 200;
    const viewportW = typeof window !== "undefined" ? window.innerWidth : 1200;
    const viewportH = typeof window !== "undefined" ? window.innerHeight : 800;

    if (rect.width === 0 && rect.height === 0) {
      legPickerPosition = { top: 140, left: 320 };
      return;
    }

    const centeredLeft = rect.left + rect.width / 2 - popoverWidth / 2;
    const left = Math.min(
      Math.max(12, centeredLeft),
      Math.max(12, viewportW - popoverWidth - 12)
    );
    const fitsBelow = rect.bottom + 6 + popoverMaxHeight <= viewportH;
    const top = fitsBelow
      ? rect.bottom + 6
      : Math.max(12, rect.top - popoverMaxHeight - 6);
    legPickerPosition = { top, left };
  }

  function openLegPicker(entryId: string, trigger: HTMLButtonElement) {
    if (legPickerEntryId === entryId) {
      closeLegPicker(false);
      return;
    }
    closeBudgetDialog(false);
    closeExportDialog(false);
    legPickerTriggerEl = trigger;
    legPickerEntryId = entryId;
    updateLegPickerPosition(trigger);
  }

  function closeLegPicker(restoreFocus = false) {
    const trigger = legPickerTriggerEl;
    legPickerEntryId = null;
    legPickerPosition = null;
    legPickerTriggerEl = null;
    if (restoreFocus) {
      queueMicrotask(() => trigger?.focus());
    }
  }

  async function handleSelectLegMode(entryId: string, mode: TravelMode | null) {
    if (updatingLegEntryId) return;
    updatingLegEntryId = entryId;
    boardError = null;
    try {
      await vault.updateScheduleEntryTravelMode(entryId, mode);
      closeLegPicker(true);
    } catch (err) {
      boardError = formatError(err);
    } finally {
      updatingLegEntryId = null;
    }
  }

  async function handleSetDefaultTravelMode(mode: TravelMode) {
    if (!trip || savingTravelMode || defaultTravelMode === mode) return;
    savingTravelMode = true;
    boardError = null;
    try {
      await vault.setTripDefaultTravelMode(mode);
    } catch (err) {
      boardError = formatError(err);
    } finally {
      savingTravelMode = false;
    }
  }

  function formatRollupLabel(rollup: BudgetRollup): string | null {
    if (rollup.pricedCount === 0) return null;
    return formatPriceRange(rollup.minMinor, rollup.maxMinor, currency);
  }

  function getEffectiveEntryPrice(entry: ScheduleEntry, linkedCard: Card | null): EffectiveEntryPrice {
    return resolveEffectiveEntryPrice(linkedCard ? { ...entry, linkedCard } : entry);
  }

  function getLinkedCardPriceLabel(linkedCard: Card | null): string | null {
    if (
      !linkedCard ||
      linkedCard.priceMinMinor === null ||
      linkedCard.priceMinMinor === undefined ||
      linkedCard.priceMaxMinor === null ||
      linkedCard.priceMaxMinor === undefined
    ) {
      return null;
    }
    return formatPriceRange(linkedCard.priceMinMinor, linkedCard.priceMaxMinor, currency);
  }

  function formatEntryPriceAriaLabel(
    range: { minMinor: number; maxMinor: number },
    isOverride: boolean,
  ): string {
    const prefix = isOverride ? "Override price" : "Price";
    if (range.minMinor === 0 && range.maxMinor === 0) {
      return `${prefix}: Free`;
    }
    if (range.minMinor === range.maxMinor) {
      return `${prefix}: ${formatMinorAmount(range.minMinor, currency)}`;
    }
    return `${prefix}: ${formatMinorAmount(range.minMinor, currency)} to ${formatMinorAmount(range.maxMinor, currency)}`;
  }

  function formatBudgetStatusText(status: BudgetStatus): string {
    if (status.kind === "within") {
      if (status.remainingMinMinor === status.remainingMaxMinor) {
        return `${formatMinorAmount(status.remainingMinMinor, currency)} left`;
      }
      return `${formatMinorAmount(status.remainingMinMinor, currency)}–${formatMinorAmount(status.remainingMaxMinor, currency)} left`;
    }
    if (status.kind === "straddling") {
      return `up to ${formatMinorAmount(status.overageMaxMinor, currency)} over`;
    }
    if (status.overageMinMinor === status.overageMaxMinor) {
      return `${formatMinorAmount(status.overageMinMinor, currency)} over`;
    }
    return `${formatMinorAmount(status.overageMinMinor, currency)}–${formatMinorAmount(status.overageMaxMinor, currency)} over`;
  }

  function getBudgetFillPercent(total: BudgetRollup, budgetMinor: number): number {
    if (budgetMinor <= 0) return total.maxMinor > 0 ? 100 : 0;
    if (total.maxMinor <= 0) return 0;
    return Math.min(100, Math.max(4, Math.round((total.maxMinor / budgetMinor) * 100)));
  }

  function parsePriceInputs(
    minRaw: string,
    maxRaw: string,
  ):
    | { ok: true; minMinor: number | null; maxMinor: number | null }
    | { ok: false; error: string } {
    const minTrimmed = minRaw.trim();
    const maxTrimmed = maxRaw.trim();
    if (!minTrimmed && !maxTrimmed) {
      return { ok: true, minMinor: null, maxMinor: null };
    }
    if (!minTrimmed && maxTrimmed) {
      return { ok: false, error: "Enter a minimum price before setting a maximum." };
    }
    const minParsed = parseMajorAmountToMinor(minTrimmed);
    if (!minParsed.ok) {
      return { ok: false, error: minParsed.error };
    }
    if (!maxTrimmed) {
      return { ok: true, minMinor: minParsed.value, maxMinor: minParsed.value };
    }
    const maxParsed = parseMajorAmountToMinor(maxTrimmed);
    if (!maxParsed.ok) {
      return { ok: false, error: maxParsed.error };
    }
    if (maxParsed.value < minParsed.value) {
      return { ok: false, error: "Maximum price cannot be less than minimum price." };
    }
    return { ok: true, minMinor: minParsed.value, maxMinor: maxParsed.value };
  }

  function openBudgetDialog(trigger?: HTMLButtonElement) {
    if (trigger) {
      budgetTriggerEl = trigger;
    }
    closeExportDialog(false);
    closeLegPicker(false);
    budgetInput =
      trip?.budgetMinor !== null && trip?.budgetMinor !== undefined
        ? formatMinorToInputValue(trip.budgetMinor)
        : "";
    budgetError = null;
    showBudgetDialog = true;
  }

  function toggleBudgetDialog(trigger: HTMLButtonElement) {
    if (showBudgetDialog) {
      closeBudgetDialog(false);
    } else {
      openBudgetDialog(trigger);
    }
  }

  function closeBudgetDialog(restoreFocus = true, force = false) {
    if (!force && savingBudget) return;
    showBudgetDialog = false;
    budgetError = null;
    if (restoreFocus) {
      queueMicrotask(() => {
        if (budgetTriggerEl?.isConnected) {
          budgetTriggerEl.focus();
        } else {
          budgetAnchorEl?.querySelector<HTMLButtonElement>("button")?.focus();
        }
      });
    }
  }

  function hasCustomSections(day: ScheduleDay): boolean {
    return !(day.sections.length === 1 && day.sections[0].isDefaultAllDay);
  }

  function getDefaultSection(day: ScheduleDay): Section | null {
    return day.sections.find((s) => s.isDefaultAllDay) ?? day.sections[0] ?? null;
  }

  function getDayEntryCount(day: ScheduleDay): number {
    return day.sections.reduce((sum, s) => sum + s.entries.length, 0);
  }

  function splitDayLabel(label: string): { primary: string; dateSuffix: string | null } {
    const idx = label.indexOf(" · ");
    if (idx === -1) return { primary: label, dateSuffix: null };
    return { primary: label.slice(0, idx), dateSuffix: label.slice(idx + 3) };
  }

  function getAvailableQuickPicks(day: ScheduleDay): string[] {
    const existing = new Set(day.sections.map((s) => s.name.trim().toLowerCase()));
    return QUICK_PICK_SECTIONS.filter((name) => !existing.has(name.toLowerCase()));
  }

  function resolveLinkedCard(entry: ScheduleEntry): Card | null {
    if (!entry.cardId) return null;
    return cardById.get(entry.cardId) ?? entry.linkedCard ?? null;
  }

  function getEntryDisplayTitle(entry: ScheduleEntry): string {
    if (entry.cardId) {
      const linked = resolveLinkedCard(entry);
      return linked?.title?.trim() || linked?.sourceUrl?.trim() || "Untitled Card";
    }
    return entry.title ?? "";
  }

  function formatSourceUrlLabel(url: string): string {
    try {
      return new URL(url).hostname.replace(/^www\./, "");
    } catch {
      return url;
    }
  }

  function isLongNote(notes: string): boolean {
    return notes.length > 140 || notes.includes("\n\n");
  }

  function toggleExpandedNote(entryId: string) {
    expandedNoteIds[entryId] = !expandedNoteIds[entryId];
  }

  function setExportSuccess(message: string) {
    if (exportSuccessTimer) {
      clearTimeout(exportSuccessTimer);
      exportSuccessTimer = null;
    }
    exportSuccessMessage = message;
    exportSuccessTimer = setTimeout(() => {
      exportSuccessMessage = null;
      exportSuccessTimer = null;
    }, 4000);
  }

  function closeExportDialog(restoreFocus = true, force = false) {
    if (!force && exportingFormat !== null) return;
    showExportDialog = false;
    exportError = null;
    if (restoreFocus) {
      queueMicrotask(() => exportTriggerEl?.focus());
    }
  }

  // Reset transient Schedule UI state when switching Trips
  let lastTripId: string | null = untrack(() => vault.activeTripId);
  $effect(() => {
    const currentTripId = vault.activeTripId;
    if (currentTripId === lastTripId) return;
    lastTripId = currentTripId;
    untrack(() => {
      closeInlineEditors();
      clearDragState();
      closeBudgetDialog(false, true);
      closeExportDialog(false, true);
      closeLegPicker(false);
      boardError = null;
      exportSuccessMessage = null;
      if (exportSuccessTimer) {
        clearTimeout(exportSuccessTimer);
        exportSuccessTimer = null;
      }
      expandedNoteIds = {};
      failedImagePaths = {};
      trayQuickScheduleOpen = false;
    });
  });

  // Defer external Vault reloads while any inline editor, drag, budget popover, leg mode popover, or quick-schedule popover is active
  $effect(() => {
    const isBusy =
      addingSectionDayId !== null ||
      editingSectionId !== null ||
      confirmDeleteSectionId !== null ||
      addingEntrySectionId !== null ||
      editingEntryId !== null ||
      draggedTrayCardId !== null ||
      draggedEntryId !== null ||
      draggedDayId !== null ||
      trayQuickScheduleOpen ||
      showBudgetDialog ||
      legPickerEntryId !== null;
    untrack(() => vault.setInlineEditing("schedule", isBusy));
  });

  // Queue MapKit route resolutions for uncached Schedule Travel Legs on load or schedule changes
  $effect(() => {
    const queries: RoutePairQuery[] = [];
    for (const leg of scheduleTravelLegsMap.values()) {
      if (leg.isSameSpot || !leg.isEstimate) continue;
      queries.push({
        originLat: leg.origin.latitude,
        originLng: leg.origin.longitude,
        destLat: leg.destination.latitude,
        destLng: leg.destination.longitude,
        travelMode: leg.travelMode,
      });
    }
    if (queries.length > 0) {
      untrack(() =>
        vault.queueRouteResolutions(queries, {
          priority: "normal",
          debounceMs: 50,
        })
      );
    }
  });

  // Clear stale leg mode picker if its leg disappears externally
  $effect(() => {
    if (legPickerEntryId !== null && activePickerLeg === null) {
      closeLegPicker(false);
    }
  });

  // Leg mode picker Escape, outside-click dismissal, reposition on scroll/resize, and initial focus
  $effect(() => {
    if (!legPickerEntryId) return;

    queueMicrotask(() => {
      const firstFocusable = legPickerEl?.querySelector<HTMLElement>(
        "button:not([disabled])"
      );
      firstFocusable?.focus();
    });

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        closeLegPicker(true);
      }
    };

    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (!target) return;
      if (legPickerEl?.contains(target) || legPickerTriggerEl?.contains(target)) {
        return;
      }
      closeLegPicker(false);
    };

    const handleReposition = () => {
      if (!legPickerTriggerEl || !legPickerTriggerEl.isConnected) {
        closeLegPicker(false);
        return;
      }
      updateLegPickerPosition(legPickerTriggerEl);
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

  // Dismiss active inline Schedule editors on Escape even if focus moved outside the inner container
  $effect(() => {
    const hasInlineOpen =
      addingSectionDayId !== null ||
      editingSectionId !== null ||
      confirmDeleteSectionId !== null ||
      addingEntrySectionId !== null ||
      editingEntryId !== null;
    if (!hasInlineOpen || showExportDialog || showBudgetDialog || legPickerEntryId !== null) return;

    const handleInlineEscape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      closeInlineEditors();
    };

    window.addEventListener("keydown", handleInlineEscape);
    return () => {
      window.removeEventListener("keydown", handleInlineEscape);
    };
  });

  // Scroll highlighted entry into view when jumped from Canvas Card badge
  $effect(() => {
    if (!highlightedEntryId || !boardScrollEl) return;
    const target = boardScrollEl.querySelector<HTMLElement>('[data-highlighted="true"]');
    if (target && typeof target.scrollIntoView === "function") {
      const prefersReducedMotion =
        typeof window !== "undefined" &&
        typeof window.matchMedia === "function" &&
        window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      target.scrollIntoView({
        behavior: prefersReducedMotion ? "auto" : "smooth",
        block: "center",
        inline: "center",
      });
    }
  });

  // Budget popover Escape & outside-click dismissal + initial focus
  $effect(() => {
    if (!showBudgetDialog) return;
    queueMicrotask(() => {
      const input = budgetDialogEl?.querySelector<HTMLElement>("input");
      const firstFocusable =
        input ?? budgetDialogEl?.querySelector<HTMLElement>("button:not([disabled])");
      firstFocusable?.focus();
    });

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        closeBudgetDialog(true);
      }
    };

    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (budgetAnchorEl && target && !budgetAnchorEl.contains(target)) {
        closeBudgetDialog(false);
      }
    };

    window.addEventListener("keydown", handleKeyDown, true);
    window.addEventListener("pointerdown", handlePointerDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown, true);
      window.removeEventListener("pointerdown", handlePointerDown);
    };
  });

  // Export popover Escape & outside-click dismissal + initial focus
  $effect(() => {
    if (!showExportDialog) return;
    queueMicrotask(() => {
      const firstFocusable = exportDialogEl?.querySelector<HTMLElement>(
        "input, button:not([disabled])"
      );
      firstFocusable?.focus();
    });

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        closeExportDialog(true);
      }
    };

    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (exportAnchorEl && target && !exportAnchorEl.contains(target)) {
        closeExportDialog(false);
      }
    };

    window.addEventListener("keydown", handleKeyDown, true);
    window.addEventListener("pointerdown", handlePointerDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown, true);
      window.removeEventListener("pointerdown", handlePointerDown);
    };
  });

  onMount(() => {
    return () => {
      if (exportSuccessTimer) {
        clearTimeout(exportSuccessTimer);
        exportSuccessTimer = null;
      }
      untrack(() => vault.setInlineEditing("schedule", false));
    };
  });

  // Budget handlers
  async function handleSaveBudget() {
    if (!trip || savingBudget) return;
    const trimmed = budgetInput.trim();
    let nextBudgetMinor: number | null = null;
    if (trimmed) {
      const parsed = parseMajorAmountToMinor(trimmed);
      if (!parsed.ok) {
        budgetError = parsed.error;
        return;
      }
      nextBudgetMinor = parsed.value;
    }
    savingBudget = true;
    budgetError = null;
    boardError = null;
    try {
      await vault.updateTrip({
        id: trip.id,
        title: trip.title,
        startDate: trip.startDate,
        dayCount: trip.dayCount,
        currency: trip.currency,
        budgetMinor: nextBudgetMinor,
        defaultTravelMode: trip.defaultTravelMode,
        distanceUnit: trip.distanceUnit,
      });
      budgetInput =
        nextBudgetMinor !== null ? formatMinorToInputValue(nextBudgetMinor) : "";
    } catch (err) {
      budgetError = formatError(err);
    } finally {
      savingBudget = false;
    }
  }

  async function handleClearBudget() {
    if (!trip || savingBudget) return;
    savingBudget = true;
    budgetError = null;
    boardError = null;
    try {
      await vault.updateTrip({
        id: trip.id,
        title: trip.title,
        startDate: trip.startDate,
        dayCount: trip.dayCount,
        currency: trip.currency,
        budgetMinor: null,
        defaultTravelMode: trip.defaultTravelMode,
        distanceUnit: trip.distanceUnit,
      });
      budgetInput = "";
    } catch (err) {
      budgetError = formatError(err);
    } finally {
      savingBudget = false;
    }
  }

  // Export handlers
  async function handleExport(format: "html" | "pdf") {
    exportingFormat = format;
    exportError = null;
    try {
      if (format === "html") {
        const savedPath = await vault.saveItineraryHtml(includeBackupIdeas, includeBudget);
        if (!savedPath) return;
        const filename = savedPath.split(/[\\/]/).pop() ?? "itinerary.html";
        setExportSuccess(`Saved ${filename}`);
        closeExportDialog(true, true);
      } else {
        await vault.printItineraryPdf(includeBackupIdeas, includeBudget);
        setExportSuccess("Print dialog opened for PDF Itinerary");
        closeExportDialog(true, true);
      }
    } catch (err) {
      exportError = formatError(err);
    } finally {
      exportingFormat = null;
    }
  }

  // Day operations
  async function handleAddDay() {
    if (!trip || busyAction) return;
    boardError = null;
    busyAction = "add-day";
    try {
      await vault.addDay(trip.id);
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleMoveDay(fromIdx: number, direction: -1 | 1) {
    if (!trip || busyAction) return;
    const toIdx = fromIdx + direction;
    if (toIdx < 0 || toIdx >= days.length) return;
    const dayId = days[fromIdx].id;
    const reorderedIds = days.map((d) => d.id);
    const [moved] = reorderedIds.splice(fromIdx, 1);
    reorderedIds.splice(toIdx, 0, moved);
    boardError = null;
    busyAction = `move-day:${dayId}`;
    try {
      await vault.reorderDays(trip.id, reorderedIds);
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  function handleDayHeaderKeyDown(event: KeyboardEvent, dayIdx: number) {
    if (event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
      event.preventDefault();
      void handleMoveDay(dayIdx, event.key === "ArrowLeft" ? -1 : 1);
    }
  }

  // Section operations
  function openAddSection(dayId: string) {
    closeInlineEditors();
    addingSectionDayId = dayId;
    newSectionName = "";
  }

  async function handleCreateSection(dayId: string, name: string) {
    if (busyAction) return;
    const trimmed = name.trim();
    if (!trimmed) {
      formError = "Enter a section name.";
      return;
    }
    boardError = null;
    formError = null;
    busyAction = `create-section:${dayId}`;
    try {
      await vault.createSection(dayId, trimmed);
      addingSectionDayId = null;
      newSectionName = "";
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  function startRenameSection(section: Section) {
    closeInlineEditors();
    editingSectionId = section.id;
    editingSectionName = section.name;
  }

  async function submitRenameSection(sectionId: string) {
    if (busyAction) return;
    const trimmed = editingSectionName.trim();
    if (!trimmed) {
      formError = "Section name cannot be empty.";
      return;
    }
    boardError = null;
    formError = null;
    busyAction = `rename-section:${sectionId}`;
    try {
      await vault.renameSection(sectionId, trimmed);
      editingSectionId = null;
      editingSectionName = "";
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleMoveSection(
    day: ScheduleDay,
    sectionIndex: number,
    direction: -1 | 1
  ) {
    if (busyAction) return;
    const targetIndex = sectionIndex + direction;
    if (targetIndex < 1 || targetIndex >= day.sections.length) return;
    const section = day.sections[sectionIndex];
    const ids = day.sections.map((s) => s.id);
    const [moved] = ids.splice(sectionIndex, 1);
    ids.splice(targetIndex, 0, moved);
    boardError = null;
    busyAction = `move-section:${section.id}`;
    try {
      await vault.reorderSections(day.id, ids);
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  function requestDeleteSection(section: Section) {
    if (busyAction) return;
    if (section.entries.length > 0) {
      closeInlineEditors();
      confirmDeleteSectionId = section.id;
    } else {
      void handleDeleteSection(section.id);
    }
  }

  async function handleDeleteSection(sectionId: string) {
    if (busyAction) return;
    boardError = null;
    busyAction = `delete-section:${sectionId}`;
    try {
      await vault.deleteSection(sectionId);
      if (confirmDeleteSectionId === sectionId) {
        confirmDeleteSectionId = null;
      }
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  // Entry operations
  function openAddEntry(sectionId: string) {
    closeInlineEditors();
    addingEntrySectionId = sectionId;
    newEntryTitle = "";
    newEntryNotes = "";
    newEntryPriceMin = "";
    newEntryPriceMax = "";
    newEntryCategoryId = "";
    newEntryLocation = null;
  }

  async function submitAddEntry(sectionId: string) {
    if (busyAction) return;
    const trimmedTitle = newEntryTitle.trim();
    if (!trimmedTitle) {
      formError = "Enter a title for this Schedule Entry.";
      formErrorField = "title";
      return;
    }
    const parsedPrice = parsePriceInputs(newEntryPriceMin, newEntryPriceMax);
    if (!parsedPrice.ok) {
      formError = parsedPrice.error;
      formErrorField = "price";
      return;
    }
    boardError = null;
    formError = null;
    formErrorField = null;
    busyAction = "add-entry";
    try {
      const payload: Parameters<typeof vault.createStandaloneEntry>[0] = {
        sectionId,
        title: trimmedTitle,
        notes: newEntryNotes.trim() || null,
      };
      if (parsedPrice.minMinor !== null && parsedPrice.maxMinor !== null) {
        payload.priceMinMinor = parsedPrice.minMinor;
        payload.priceMaxMinor = parsedPrice.maxMinor;
      }
      if (newEntryCategoryId) {
        payload.categoryId = newEntryCategoryId;
      }
      if (newEntryLocation) {
        payload.location = {
          name: newEntryLocation.name,
          address: newEntryLocation.address ?? null,
          latitude: newEntryLocation.latitude,
          longitude: newEntryLocation.longitude,
        };
      }
      await vault.createStandaloneEntry(payload);
      addingEntrySectionId = null;
      newEntryTitle = "";
      newEntryNotes = "";
      newEntryPriceMin = "";
      newEntryPriceMax = "";
      newEntryCategoryId = "";
      newEntryLocation = null;
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  function startEditEntry(entry: ScheduleEntry, focusTarget: "default" | "price" = "default") {
    closeInlineEditors();
    const linkedCard = resolveLinkedCard(entry);
    const hasOwnPrice =
      entry.priceMinMinor !== null &&
      entry.priceMinMinor !== undefined &&
      entry.priceMaxMinor !== null &&
      entry.priceMaxMinor !== undefined;
    editingEntryId = entry.id;
    editingEntryIsLinked = entry.cardId !== null;
    editingEntryFocusTarget = focusTarget;
    editEntryTitle = entry.title ?? "";
    editEntryNotes = entry.notes ?? "";
    editEntryInitialPriceMin = hasOwnPrice ? entry.priceMinMinor! : null;
    editEntryInitialPriceMax = hasOwnPrice ? entry.priceMaxMinor! : null;
    editEntryInitialCategoryId = entry.cardId === null ? (entry.categoryId ?? null) : null;
    editEntryInitialLocation =
      entry.cardId === null && entry.location ? { ...entry.location } : null;
    editEntryPriceMin = hasOwnPrice ? formatMinorToInputValue(entry.priceMinMinor!) : "";
    editEntryPriceMax =
      hasOwnPrice && entry.priceMaxMinor !== entry.priceMinMinor
        ? formatMinorToInputValue(entry.priceMaxMinor!)
        : "";
    editEntryCategoryId = entry.cardId === null ? (entry.categoryId ?? "") : "";
    editEntryLocation =
      entry.cardId === null && entry.location ? { ...entry.location } : null;
    editEntryHasOverride = entry.cardId !== null && hasOwnPrice;
    editEntryLinkedCardPriceLabel = getLinkedCardPriceLabel(linkedCard);
  }

  async function submitEditEntry(entryId: string) {
    if (busyAction) return;
    if (!editingEntryIsLinked && !editEntryTitle.trim()) {
      formError = "Entry title cannot be empty.";
      formErrorField = "title";
      return;
    }
    const parsedPrice = parsePriceInputs(editEntryPriceMin, editEntryPriceMax);
    if (!parsedPrice.ok) {
      formError = parsedPrice.error;
      formErrorField = "price";
      return;
    }
    boardError = null;
    formError = null;
    formErrorField = null;
    busyAction = "edit-entry";
    try {
      const payload: Parameters<typeof vault.updateScheduleEntry>[0] = {
        id: entryId,
        title: editingEntryIsLinked ? null : editEntryTitle.trim(),
        notes: editEntryNotes.trim() || null,
      };
      const priceChanged =
        parsedPrice.minMinor !== editEntryInitialPriceMin ||
        parsedPrice.maxMinor !== editEntryInitialPriceMax;
      if (priceChanged) {
        payload.priceMinMinor = parsedPrice.minMinor;
        payload.priceMaxMinor = parsedPrice.maxMinor;
      }
      if (!editingEntryIsLinked) {
        const nextCategoryId = editEntryCategoryId || null;
        if (nextCategoryId !== editEntryInitialCategoryId) {
          payload.categoryId = nextCategoryId;
        }
        if (!locationsEqual(editEntryLocation, editEntryInitialLocation)) {
          payload.location = editEntryLocation
            ? {
                name: editEntryLocation.name,
                address: editEntryLocation.address ?? null,
                latitude: editEntryLocation.latitude,
                longitude: editEntryLocation.longitude,
              }
            : null;
        }
      }
      await vault.updateScheduleEntry(payload);
      closeInlineEditors();
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleResetEntryPriceToCard(entryId: string) {
    if (busyAction || !editingEntryIsLinked) return;
    boardError = null;
    formError = null;
    formErrorField = null;
    busyAction = "edit-entry";
    try {
      await vault.updateScheduleEntry({
        id: entryId,
        title: null,
        notes: editEntryNotes.trim() || null,
        priceMinMinor: null,
        priceMaxMinor: null,
      });
      closeInlineEditors();
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleDeleteEntry(entryId: string) {
    if (busyAction) return;
    boardError = null;
    busyAction = `delete-entry:${entryId}`;
    try {
      await vault.deleteScheduleEntry(entryId);
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleMoveEntryInSection(
    entryId: string,
    section: Section,
    entryIndex: number,
    direction: -1 | 1
  ) {
    if (busyAction) return;
    const targetIndex = entryIndex + direction;
    if (targetIndex < 0 || targetIndex >= section.entries.length) return;
    boardError = null;
    busyAction = `move-entry:${entryId}`;
    try {
      await vault.moveScheduleEntry({
        entryId,
        targetSectionId: section.id,
        targetIndex,
      });
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleQuickMoveEntry(entryId: string, targetSectionId: string) {
    if (!targetSectionId || busyAction) return;
    let targetLen = 0;
    for (const day of days) {
      const sec = day.sections.find((s) => s.id === targetSectionId);
      if (sec) {
        targetLen = sec.entries.length;
        break;
      }
    }
    boardError = null;
    busyAction = `move-entry:${entryId}`;
    try {
      await vault.moveScheduleEntry({
        entryId,
        targetSectionId,
        targetIndex: targetLen,
      });
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleOpenExternalUrl(url: string) {
    boardError = null;
    try {
      await vault.openExternalUrl(url);
    } catch (err) {
      boardError = formatError(err);
    }
  }

  // Drag & drop handlers
  function clearDragState() {
    draggedTrayCardId = null;
    draggedEntryId = null;
    draggedDayId = null;
    dropTargetSectionId = null;
    dropTargetEntryId = null;
    dropTargetDayId = null;
  }

  function handleDayDragStart(event: DragEvent, dayId: string) {
    draggedDayId = dayId;
    draggedEntryId = null;
    draggedTrayCardId = null;
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("application/x-trip-day", dayId);
    }
  }

  function handleEntryDragStart(event: DragEvent, entryId: string) {
    event.stopPropagation();
    draggedEntryId = entryId;
    draggedDayId = null;
    draggedTrayCardId = null;
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("application/x-trip-entry", entryId);
      event.dataTransfer.setData("text/plain", entryId);
    }
  }

  function isDayDrag(event: DragEvent): boolean {
    return Boolean(
      draggedDayId ||
        Array.from(event.dataTransfer?.types ?? []).includes("application/x-trip-day")
    );
  }

  async function handleDropOnDayColumn(event: DragEvent, targetDay: ScheduleDay) {
    const sourceDayId =
      draggedDayId ||
      event.dataTransfer?.getData("application/x-trip-day") ||
      null;
    if (!sourceDayId) return;
    event.preventDefault();
    event.stopPropagation();
    clearDragState();
    if (!trip) return;
    const fromIdx = days.findIndex((d) => d.id === sourceDayId);
    const toIdx = days.findIndex((d) => d.id === targetDay.id);
    if (fromIdx === -1 || toIdx === -1 || fromIdx === toIdx) return;
    const reorderedIds = days.map((d) => d.id);
    const [moved] = reorderedIds.splice(fromIdx, 1);
    reorderedIds.splice(toIdx, 0, moved);
    boardError = null;
    try {
      await vault.reorderDays(trip.id, reorderedIds);
    } catch (err) {
      boardError = formatError(err);
    }
  }

  async function handleDropOnSection(event: DragEvent, section: Section) {
    if (isDayDrag(event)) return;
    event.preventDefault();
    event.stopPropagation();

    const trayCardId =
      draggedTrayCardId ||
      event.dataTransfer?.getData("application/x-trip-card") ||
      null;
    if (trayCardId) {
      clearDragState();
      boardError = null;
      try {
        await vault.createLinkedEntry({ sectionId: section.id, cardId: trayCardId });
      } catch (err) {
        boardError = formatError(err);
      }
      return;
    }

    const entryId =
      draggedEntryId ||
      event.dataTransfer?.getData("application/x-trip-entry") ||
      event.dataTransfer?.getData("text/plain") ||
      null;
    clearDragState();
    if (!entryId) return;
    boardError = null;
    try {
      await vault.moveScheduleEntry({
        entryId,
        targetSectionId: section.id,
        targetIndex: section.entries.length,
      });
    } catch (err) {
      boardError = formatError(err);
    }
  }

  async function handleDropOnEntry(
    event: DragEvent,
    targetSectionId: string,
    targetIndex: number
  ) {
    if (isDayDrag(event)) return;
    event.preventDefault();
    event.stopPropagation();

    const trayCardId =
      draggedTrayCardId ||
      event.dataTransfer?.getData("application/x-trip-card") ||
      null;
    if (trayCardId) {
      clearDragState();
      boardError = null;
      try {
        await vault.createLinkedEntry(
          { sectionId: targetSectionId, cardId: trayCardId },
          targetIndex
        );
      } catch (err) {
        boardError = formatError(err);
      }
      return;
    }

    const entryId =
      draggedEntryId ||
      event.dataTransfer?.getData("application/x-trip-entry") ||
      event.dataTransfer?.getData("text/plain") ||
      null;
    clearDragState();
    if (!entryId) return;
    boardError = null;
    try {
      await vault.moveScheduleEntry({
        entryId,
        targetSectionId,
        targetIndex,
      });
    } catch (err) {
      boardError = formatError(err);
    }
  }

  function handleTextareaShortcut(event: KeyboardEvent, submit: () => void) {
    if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
      event.preventDefault();
      submit();
    }
  }

  function handleBoardKeyDown(event: KeyboardEvent) {
    if (
      event.key === "Escape" &&
      !event.defaultPrevented &&
      !showExportDialog &&
      !showBudgetDialog &&
      legPickerEntryId === null
    ) {
      const hasInlineOpen =
        addingSectionDayId !== null ||
        editingSectionId !== null ||
        addingEntrySectionId !== null ||
        editingEntryId !== null ||
        confirmDeleteSectionId !== null;
      if (hasInlineOpen) {
        event.preventDefault();
        event.stopPropagation();
        closeInlineEditors();
      }
    }
  }
</script>

{#snippet entryMoveControls(entry: ScheduleEntry, entryIndex: number, section: Section, displayTitle: string)}
  <div class="flex items-center gap-1">
    {#if section.entries.length > 1}
      <button
        type="button"
        aria-label={`Move entry ${displayTitle} up`}
        title="Move up"
        disabled={entryIndex === 0 || busyAction !== null}
        onclick={() => void handleMoveEntryInSection(entry.id, section, entryIndex, -1)}
        class="tp-btn tp-btn-ghost w-6 h-6 p-0"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-3 h-3"
        >
          <path d="M4 9.75l4-4 4 4" />
        </svg>
      </button>
      <button
        type="button"
        aria-label={`Move entry ${displayTitle} down`}
        title="Move down"
        disabled={entryIndex >= section.entries.length - 1 || busyAction !== null}
        onclick={() => void handleMoveEntryInSection(entry.id, section, entryIndex, 1)}
        class="tp-btn tp-btn-ghost w-6 h-6 p-0"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-3 h-3"
        >
          <path d="M4 6.25l4 4 4-4" />
        </svg>
      </button>
    {/if}

    {#if totalSectionsCount > 1}
      <select
        aria-label={`Move entry ${displayTitle} to`}
        disabled={busyAction !== null}
        value=""
        onchange={(e) => {
          const target = e.currentTarget.value;
          e.currentTarget.value = "";
          void handleQuickMoveEntry(entry.id, target);
        }}
        class="h-6 max-w-[104px] text-[11px] text-[var(--ink-secondary)] bg-[var(--surface-panel)] hover:bg-[var(--surface-hover)] border border-[var(--border-subtle)] rounded-md px-1.5 disabled:opacity-40 cursor-pointer"
      >
        <option value="" disabled>Move…</option>
        {#each days as d, dIdx (d.id)}
          {@const otherSections = d.sections.filter((s) => s.id !== section.id)}
          {#if otherSections.length > 0}
            <optgroup label={formatDayTabLabel(dIdx, trip?.startDate ?? null)}>
              {#each otherSections as s (s.id)}
                <option value={s.id}>{s.name}</option>
              {/each}
            </optgroup>
          {/if}
        {/each}
      </select>
    {/if}
  </div>
{/snippet}

{#snippet travelLegConnector(leg: TravelLeg)}
  {@const label = formatRouteLabel(
    leg.distanceMeters,
    leg.durationSeconds,
    distanceUnit,
    leg.isEstimate,
    leg.isSameSpot
  )}
  {@const isResolving =
    leg.isEstimate &&
    !leg.isSameSpot &&
    vault.isRouteResolving(leg.origin, leg.destination, leg.travelMode)}
  {@const isPickerOpen = legPickerEntryId === leg.toEntryId}
  <li
    data-travel-leg-for={leg.toEntryId}
    class="list-none relative flex flex-col items-center py-0.5 select-none"
  >
    <span
      aria-hidden="true"
      class="pointer-events-none absolute top-0 bottom-0 left-1/2 -translate-x-1/2 w-px bg-[var(--border-default)]"
    ></span>
    <div class="relative z-10 flex items-center gap-1.5 max-w-full">
      {#if leg.crossesSection}
        <span
          class="text-[10px] text-[var(--ink-muted)] bg-[var(--surface-panel)] px-1 rounded truncate max-w-[110px]"
          title={`From ${leg.fromTitle}`}
        >
          From {leg.fromTitle}
        </span>
      {/if}
      <button
        type="button"
        data-testid="travel-leg"
        data-leg-to-entry-id={leg.toEntryId}
        data-leg-mode={leg.travelMode}
        data-leg-override={leg.isModeOverride ? "true" : undefined}
        data-leg-estimate={leg.isEstimate ? "true" : undefined}
        data-leg-cross-section={leg.crossesSection ? "true" : undefined}
        aria-label={formatLegAriaLabel(leg, label)}
        aria-expanded={isPickerOpen}
        aria-haspopup="dialog"
        title={formatLegTooltip(leg)}
        onclick={(e) => openLegPicker(leg.toEntryId, e.currentTarget)}
        class="inline-flex items-center gap-1 h-5 px-2 rounded-full border text-[11px] font-medium tabular-nums transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {leg.isModeOverride
          ? leg.isEstimate
            ? 'bg-[var(--accent-soft)] border-dashed border-[var(--accent-border)] text-[var(--accent-ink)] hover:border-[var(--accent)]'
            : 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-ink)] hover:border-[var(--accent)]'
          : leg.isEstimate
            ? 'bg-[var(--surface-elevated)]/95 border-dashed border-[var(--border-strong)] text-[var(--ink-secondary)] hover:border-[var(--ink-muted)] hover:text-[var(--ink-primary)]'
            : 'bg-[var(--surface-elevated)] border-[var(--border-default)] text-[var(--ink-primary)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)]/60'}"
      >
        <TravelModeIcon
          kind={leg.isSameSpot ? "pin" : leg.travelMode}
          size={12}
          class="shrink-0 {isResolving ? 'tp-leg-pulse' : ''}"
        />
        <span>{label}</span>
      </button>
    </div>
  </li>
{/snippet}

{#snippet entryItem(entry: ScheduleEntry, entryIndex: number, section: Section)}
  {@const linkedCard = resolveLinkedCard(entry)}
  {@const isLinked = entry.cardId !== null}
  {@const displayTitle = getEntryDisplayTitle(entry)}
  {@const effectiveCategoryId = isLinked ? (linkedCard?.categoryId ?? null) : (entry.categoryId ?? null)}
  {@const category = effectiveCategoryId ? categoryMap.get(effectiveCategoryId) ?? null : null}
  {@const effectiveLocation = isLinked ? (linkedCard?.location ?? null) : (entry.location ?? null)}
  {@const incomingLeg = scheduleTravelLegsMap.get(entry.id) ?? null}
  {@const effectivePrice = getEffectiveEntryPrice(entry, linkedCard)}
  {@const priceLabel = effectivePrice.range
    ? formatPriceRange(effectivePrice.range.minMinor, effectivePrice.range.maxMinor, currency)
    : null}
  {@const isFreePrice =
    effectivePrice.range !== null &&
    effectivePrice.range.minMinor === 0 &&
    effectivePrice.range.maxMinor === 0}
  {@const linkedCardPriceLabel = isLinked ? getLinkedCardPriceLabel(linkedCard) : null}
  {@const overrideTitle = effectivePrice.isOverride
    ? linkedCardPriceLabel
      ? `Entry price override (Card price: ${linkedCardPriceLabel})`
      : "Entry price override (Card is unpriced)"
    : undefined}
  {@const isHighlighted = highlightedEntryId === entry.id}
  {@const hasPhoto = Boolean(linkedCard?.imagePath) && !failedImagePaths[linkedCard?.imagePath ?? ""]}
  {@const linkedNotes = linkedCard?.notes?.trim() || null}
  {@const noteIsExpandable = linkedNotes ? isLongNote(linkedNotes) : false}
  {@const noteIsExpanded = Boolean(expandedNoteIds[entry.id])}
  {#if incomingLeg}
    {@render travelLegConnector(incomingLeg)}
  {/if}
  <li
    data-entry-id={entry.id}
    data-entry-kind={isLinked ? "linked" : "standalone"}
    data-highlighted={isHighlighted ? "true" : undefined}
    draggable={editingEntryId !== entry.id}
    ondragstart={(e) => handleEntryDragStart(e, entry.id)}
    ondragend={clearDragState}
    ondragover={(e) => {
      if (isDayDrag(e)) return;
      e.preventDefault();
      e.stopPropagation();
      dropTargetEntryId = entry.id;
      dropTargetSectionId = section.id;
    }}
    ondragleave={(e) => {
      if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
      if (dropTargetEntryId === entry.id) dropTargetEntryId = null;
    }}
    ondrop={(e) => void handleDropOnEntry(e, section.id, entryIndex)}
    class="group relative transition-[box-shadow,border-color,transform] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {isLinked
      ? 'rounded-xl bg-[var(--surface-elevated)] border shadow-[var(--shadow-card)] hover:shadow-[var(--shadow-card-hover)] overflow-hidden'
      : 'rounded-lg bg-[var(--surface-elevated)]/95 border shadow-[var(--shadow-xs)] hover:border-[var(--border-strong)]'} {isHighlighted
      ? 'border-[var(--accent)] ring-2 ring-[var(--accent)]'
      : dropTargetEntryId === entry.id
        ? 'border-[var(--accent)] ring-2 ring-[var(--accent-ring)]'
        : 'border-[var(--border-subtle)]'}"
  >
    {#if editingEntryId === entry.id}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void submitEditEntry(entry.id);
        }}
        class="p-3 space-y-2"
      >
        {#if !editingEntryIsLinked}
          <input
            use:autofocus={editingEntryFocusTarget === "default"}
            type="text"
            aria-label="Edit entry title"
            aria-invalid={formErrorField === "title" ? "true" : undefined}
            bind:value={editEntryTitle}
            oninput={() => {
              formError = null;
              formErrorField = null;
            }}
            class="tp-input px-2.5 py-1.5 text-xs"
          />
        {:else}
          <p class="text-xs font-semibold text-[var(--ink-primary)] truncate">
            {displayTitle}
          </p>
        {/if}

        <textarea
          use:autofocus={editingEntryIsLinked && editingEntryFocusTarget === "default"}
          rows="2"
          aria-label="Edit entry notes"
          bind:value={editEntryNotes}
          placeholder="Add schedule notes (e.g. booking time, confirmation #)…"
          onkeydown={(e) =>
            handleTextareaShortcut(e, () => void submitEditEntry(entry.id))}
          class="tp-input resize-none px-2.5 py-1.5 text-xs"
        ></textarea>

        {#if !editingEntryIsLinked && categories.length > 0}
          <select
            aria-label="Entry category"
            bind:value={editEntryCategoryId}
            class="tp-input h-7 px-2 text-xs"
          >
            <option value="">No category</option>
            {#each categories as cat (cat.id)}
              <option value={cat.id}>{cat.name}</option>
            {/each}
          </select>
        {/if}

        {#if !editingEntryIsLinked}
          <LocationSearchInput
            value={editEntryLocation}
            onChange={(loc) => {
              editEntryLocation = loc;
            }}
            compact
          />
        {:else if linkedCard?.location}
          <div
            data-testid="edit-linked-location"
            class="flex items-center justify-between gap-1.5 rounded-md border border-[var(--border-subtle)] bg-[var(--surface-toolbar)] px-2 py-1.5 text-[11px] text-[var(--ink-secondary)]"
          >
            <div class="flex items-center gap-1.5 min-w-0">
              <TravelModeIcon
                kind="pin"
                size={12}
                class="shrink-0 text-[var(--ink-muted)]"
              />
              <span class="truncate font-medium text-[var(--ink-primary)]">
                {linkedCard.location.name}
              </span>
              <span class="text-[var(--ink-muted)] shrink-0">· from Card</span>
            </div>
            <div class="flex items-center gap-0.5 shrink-0">
              <button
                type="button"
                aria-label={`Show ${linkedCard.location.name} on Map`}
                title="Show on Map"
                onclick={() =>
                  vault.jumpToMapMarker(`card:${linkedCard.id}`, { scopeFilter: section.dayId })}
                class="tp-btn tp-btn-ghost h-5 px-1 text-[11px] shrink-0"
              >
                <svg
                  viewBox="0 0 16 16"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                  class="w-3 h-3"
                >
                  <path d="M2 3.5l4-1.5 4 1.5 4-1.5v10.5l-4 1.5-4-1.5-4 1.5V3.5z" />
                  <line x1="6" y1="2" x2="6" y2="12.5" />
                  <line x1="10" y1="3.5" x2="10" y2="14" />
                </svg>
              </button>
              <button
                type="button"
                aria-label={`Open ${linkedCard.location.name} in Maps`}
                title="Open in Apple Maps"
                onclick={() =>
                  void handleOpenExternalUrl(buildAppleMapsUrl(linkedCard.location!))}
                class="tp-btn tp-btn-ghost h-5 px-1 text-[11px] shrink-0"
              >
                <TravelModeIcon kind="external-link" size={11} />
              </button>
            </div>
          </div>
        {/if}

        <div class="space-y-1.5 pt-0.5">
          <div class="grid grid-cols-2 gap-1.5">
            <div
              class="flex items-center h-7 rounded-[var(--tp-radius-md)] border bg-[var(--surface-elevated)] focus-within:border-[var(--accent)] focus-within:shadow-[0_0_0_3px_var(--accent-ring)] transition-[border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {formErrorField === 'price'
                ? 'border-[var(--danger)]'
                : 'border-[var(--border-default)] hover:border-[var(--border-strong)]'}"
            >
              <span
                aria-hidden="true"
                class="pl-2 pr-1 text-[11px] text-[var(--ink-muted)] tabular-nums select-none shrink-0"
              >
                {currencySymbol.trim()}
              </span>
              <input
                use:autofocus={editingEntryFocusTarget === "price"}
                type="text"
                inputmode="decimal"
                aria-label="Minimum price"
                aria-invalid={formErrorField === "price" ? "true" : undefined}
                bind:value={editEntryPriceMin}
                oninput={() => {
                  formError = null;
                  formErrorField = null;
                }}
                placeholder="Min"
                class="w-full min-w-0 h-full bg-transparent pr-2 text-xs text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none tabular-nums"
              />
            </div>
            <div
              class="flex items-center h-7 rounded-[var(--tp-radius-md)] border bg-[var(--surface-elevated)] focus-within:border-[var(--accent)] focus-within:shadow-[0_0_0_3px_var(--accent-ring)] transition-[border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {formErrorField === 'price'
                ? 'border-[var(--danger)]'
                : 'border-[var(--border-default)] hover:border-[var(--border-strong)]'}"
            >
              <span
                aria-hidden="true"
                class="pl-2 pr-1 text-[11px] text-[var(--ink-muted)] tabular-nums select-none shrink-0"
              >
                {currencySymbol.trim()}
              </span>
              <input
                type="text"
                inputmode="decimal"
                aria-label="Maximum price"
                aria-invalid={formErrorField === "price" ? "true" : undefined}
                bind:value={editEntryPriceMax}
                oninput={() => {
                  formError = null;
                  formErrorField = null;
                }}
                placeholder="Max (opt.)"
                class="w-full min-w-0 h-full bg-transparent pr-2 text-xs text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none tabular-nums"
              />
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              onclick={() => {
                editEntryPriceMin = "0";
                editEntryPriceMax = "";
                formError = null;
                formErrorField = null;
              }}
              class="tp-btn tp-btn-secondary h-6 px-2 text-[11px]"
            >
              Free
            </button>
            {#if editEntryPriceMin || editEntryPriceMax}
              <button
                type="button"
                onclick={() => {
                  editEntryPriceMin = "";
                  editEntryPriceMax = "";
                  formError = null;
                  formErrorField = null;
                }}
                class="tp-btn tp-btn-ghost h-6 px-2 text-[11px]"
              >
                Clear
              </button>
            {/if}
            {#if editingEntryIsLinked && editEntryHasOverride}
              <button
                type="button"
                disabled={busyAction !== null}
                onclick={() => void handleResetEntryPriceToCard(entry.id)}
                class="tp-btn tp-btn-ghost h-6 px-2 text-[11px] text-[var(--accent-ink)] hover:bg-[var(--accent-soft)]"
              >
                Reset to Card price
              </button>
            {/if}
          </div>

          {#if editingEntryIsLinked && !editEntryHasOverride && editEntryLinkedCardPriceLabel}
            <p class="text-[11px] text-[var(--ink-muted)] tabular-nums">
              Inherits Card price ({editEntryLinkedCardPriceLabel}). Enter amounts to override.
            </p>
          {/if}
        </div>

        {#if formError}
          <p role="alert" class="text-xs text-[var(--danger-ink)]">{formError}</p>
        {/if}

        <div class="flex items-center justify-end gap-1.5">
          <button
            type="button"
            onclick={() => closeInlineEditors()}
            class="tp-btn tp-btn-ghost h-7 px-2.5 text-xs"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={busyAction !== null}
            class="tp-btn tp-btn-primary h-7 px-2.5 text-xs"
          >
            {busyAction === "edit-entry" ? "Saving…" : "Save"}
          </button>
        </div>
      </form>
    {:else if isLinked}
      {#if hasPhoto && linkedCard?.imagePath}
        <div
          class="w-full h-28 overflow-hidden border-b border-[var(--border-subtle)] {linkedCard.imageFit === 'fit'
            ? 'bg-[var(--surface-hover)]'
            : 'bg-[var(--surface-canvas)]'}"
        >
          <img
            src={vault.resolveImageSrc(linkedCard.imagePath)}
            alt={displayTitle}
            draggable="false"
            onerror={() => {
              if (linkedCard.imagePath) failedImagePaths[linkedCard.imagePath] = true;
            }}
            class="w-full h-full {linkedCard.imageFit === 'fit' ? 'object-contain' : 'object-cover'}"
          />
        </div>
      {/if}

      <div class="p-3 space-y-2">
        <div class="space-y-1.5">
          <div class="flex items-start justify-between gap-2">
            <h4 class="text-[13px] font-semibold text-[var(--ink-primary)] leading-snug break-words min-w-0">
              {displayTitle}
            </h4>
            <span
              class="text-[var(--ink-muted)] opacity-0 group-hover:opacity-60 transition-opacity shrink-0 mt-0.5 cursor-grab"
              aria-hidden="true"
            >
              <svg viewBox="0 0 16 16" fill="currentColor" class="w-3.5 h-3.5">
                <circle cx="5.5" cy="4.5" r="1.1" />
                <circle cx="10.5" cy="4.5" r="1.1" />
                <circle cx="5.5" cy="8" r="1.1" />
                <circle cx="10.5" cy="8" r="1.1" />
                <circle cx="5.5" cy="11.5" r="1.1" />
                <circle cx="10.5" cy="11.5" r="1.1" />
              </svg>
            </span>
          </div>

          {#if category || priceLabel}
            <div class="flex flex-wrap items-center gap-1.5">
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

              {#if priceLabel && effectivePrice.range}
                <button
                  type="button"
                  data-testid="entry-price-pill"
                  data-price-override={effectivePrice.isOverride ? "true" : undefined}
                  aria-label={formatEntryPriceAriaLabel(effectivePrice.range, effectivePrice.isOverride)}
                  title={overrideTitle ?? "Edit price"}
                  onclick={() => startEditEntry(entry, "price")}
                  class="inline-flex items-center gap-1 h-5 px-2 rounded-full border text-[11px] font-medium tabular-nums transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {effectivePrice.isOverride
                    ? 'bg-[var(--accent-soft)]/60 border-[var(--accent-border)] text-[var(--accent-ink)] hover:bg-[var(--accent-soft)]'
                    : isFreePrice
                      ? 'bg-[var(--surface-hover)] border-[var(--border-default)] text-[var(--ink-secondary)] hover:border-[var(--border-strong)]'
                      : 'bg-[var(--surface-hover)] border-[var(--border-default)] text-[var(--ink-primary)] hover:border-[var(--border-strong)]'}"
                >
                  {#if effectivePrice.isOverride}
                    <svg
                      viewBox="0 0 16 16"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="1.6"
                      stroke-linecap="round"
                      stroke-linejoin="round"
                      aria-hidden="true"
                      class="w-2.5 h-2.5 shrink-0"
                    >
                      <path d="M11.2 2.8a1.5 1.5 0 0 1 2.1 2.1L5.8 12.4 2.5 13.5l1.1-3.3 7.6-7.4z" />
                    </svg>
                  {/if}
                  <span>{priceLabel}</span>
                </button>
              {:else}
                <button
                  type="button"
                  aria-label={`Add price to ${displayTitle}`}
                  onclick={() => startEditEntry(entry, "price")}
                  class="inline-flex items-center h-5 px-1.5 rounded-full border border-dashed border-[var(--border-default)] text-[11px] font-medium text-[var(--ink-muted)] hover:text-[var(--ink-primary)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)] opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 transition-opacity duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer"
                >
                  + Price
                </button>
              {/if}
            </div>
          {/if}

          {#if effectiveLocation}
            <div
              data-testid="entry-location"
              class="flex items-center justify-between gap-1.5 text-[11px] text-[var(--ink-secondary)] min-w-0"
            >
              <div
                class="flex items-center gap-1 min-w-0"
                title={effectiveLocation.address
                  ? `${effectiveLocation.name} — ${effectiveLocation.address}`
                  : effectiveLocation.name}
              >
                <TravelModeIcon
                  kind="pin"
                  size={12}
                  class="shrink-0 text-[var(--ink-muted)]"
                />
                <span class="truncate">{effectiveLocation.name}</span>
              </div>
              <div class="flex items-center gap-0.5 shrink-0 opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 focus-within:opacity-100 transition-opacity duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none">
                <button
                  type="button"
                  aria-label={`Show ${effectiveLocation.name} on Map`}
                  title="Show on Map"
                  onclick={() =>
                    vault.jumpToMapMarker(`card:${entry.cardId}`, { scopeFilter: section.dayId })}
                  class="tp-btn tp-btn-ghost h-5 px-1 text-[11px] text-[var(--ink-muted)] hover:text-[var(--accent-ink)] shrink-0"
                >
                  <svg
                    viewBox="0 0 16 16"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.5"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                    class="w-3 h-3"
                  >
                    <path d="M2 3.5l4-1.5 4 1.5 4-1.5v10.5l-4 1.5-4-1.5-4 1.5V3.5z" />
                    <line x1="6" y1="2" x2="6" y2="12.5" />
                    <line x1="10" y1="3.5" x2="10" y2="14" />
                  </svg>
                </button>
                <button
                  type="button"
                  aria-label={`Open ${effectiveLocation.name} in Maps`}
                  title="Open in Apple Maps"
                  onclick={() =>
                    void handleOpenExternalUrl(buildAppleMapsUrl(effectiveLocation))}
                  class="tp-btn tp-btn-ghost h-5 px-1 text-[11px] text-[var(--ink-muted)] hover:text-[var(--accent-ink)] shrink-0"
                >
                  <TravelModeIcon kind="external-link" size={11} />
                </button>
              </div>
            </div>
          {/if}

          {#if linkedCard?.sourceUrl}
            <button
              type="button"
              onclick={() => void handleOpenExternalUrl(linkedCard.sourceUrl!)}
              class="inline-flex items-center gap-1 text-xs text-[var(--accent-ink)] hover:underline max-w-full truncate cursor-pointer"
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
                <path d="M6.5 3.5H4a1.5 1.5 0 0 0-1.5 1.5v7A1.5 1.5 0 0 0 4 13.5h7a1.5 1.5 0 0 0 1.5-1.5V9.5" />
                <path d="M9.5 2.5h4v4" />
                <path d="M7.5 8.5l6-6" />
              </svg>
              <span class="truncate">{formatSourceUrlLabel(linkedCard.sourceUrl)}</span>
            </button>
          {/if}
        </div>

        {#if linkedNotes}
          <div>
            <p
              class="text-xs text-[var(--ink-secondary)] whitespace-pre-wrap break-words select-text leading-relaxed {noteIsExpandable && !noteIsExpanded ? 'line-clamp-3' : ''}"
            >
              {linkedNotes}
            </p>
            {#if noteIsExpandable}
              <button
                type="button"
                onclick={() => toggleExpandedNote(entry.id)}
                class="mt-0.5 text-xs font-medium text-[var(--accent-ink)] hover:underline cursor-pointer"
              >
                {noteIsExpanded ? "Show less" : "Show more"}
              </button>
            {/if}
          </div>
        {/if}

        {#if entry.notes}
          <div class="inline-flex items-start gap-1.5 max-w-full rounded-md bg-[var(--note-bg)] border border-[var(--note-border)] px-2 py-1 text-xs text-[var(--note-text)]">
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              class="w-3.5 h-3.5 shrink-0 mt-0.5 opacity-80"
            >
              <circle cx="8" cy="8" r="5.75" />
              <path d="M8 4.75V8l2.25 1.5" />
            </svg>
            <p class="whitespace-pre-wrap break-words select-text leading-snug">
              {entry.notes}
            </p>
          </div>
        {/if}

        <div class="pt-1.5 border-t border-[var(--border-subtle)]/80 flex items-center justify-between gap-1.5 flex-wrap opacity-85 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none">
          <div class="flex items-center gap-1">
            {#if entry.cardId}
              <button
                type="button"
                onclick={() => vault.jumpToCanvasCard(entry.cardId!)}
                class="tp-btn tp-btn-ghost h-6 px-1.5 text-[11px] text-[var(--accent-ink)] hover:bg-[var(--accent-soft)]"
              >
                Show on Canvas
              </button>
            {/if}
            {#if !category && !priceLabel}
              <button
                type="button"
                aria-label={`Add price to ${displayTitle}`}
                onclick={() => startEditEntry(entry, "price")}
                class="tp-btn tp-btn-ghost h-6 px-1.5 text-[11px] text-[var(--ink-muted)] hover:text-[var(--ink-primary)] opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 transition-opacity duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none"
              >
                + Price
              </button>
            {/if}
            <button
              type="button"
              aria-label={`Edit ${displayTitle}`}
              onclick={() => startEditEntry(entry)}
              class="tp-btn tp-btn-ghost h-6 px-1.5 text-[11px]"
            >
              Edit
            </button>
            <button
              type="button"
              aria-label={`Remove ${displayTitle}`}
              disabled={busyAction !== null}
              onclick={() => void handleDeleteEntry(entry.id)}
              class="tp-btn tp-btn-danger-quiet h-6 px-1.5 text-[11px]"
            >
              Remove
            </button>
          </div>

          {@render entryMoveControls(entry, entryIndex, section, displayTitle)}
        </div>
      </div>
    {:else}
      <div class="px-3 py-2.5 space-y-1.5">
        <div class="flex items-start justify-between gap-2">
          <h4 class="text-xs font-medium text-[var(--ink-primary)] leading-snug break-words min-w-0">
            {displayTitle}
          </h4>
          <span
            class="text-[var(--ink-muted)] opacity-0 group-hover:opacity-60 transition-opacity shrink-0 mt-0.5 cursor-grab"
            aria-hidden="true"
          >
            <svg viewBox="0 0 16 16" fill="currentColor" class="w-3.5 h-3.5">
              <circle cx="5.5" cy="4.5" r="1.1" />
              <circle cx="10.5" cy="4.5" r="1.1" />
              <circle cx="5.5" cy="8" r="1.1" />
              <circle cx="10.5" cy="8" r="1.1" />
              <circle cx="5.5" cy="11.5" r="1.1" />
              <circle cx="10.5" cy="11.5" r="1.1" />
            </svg>
          </span>
        </div>

        {#if category || priceLabel}
          <div class="flex flex-wrap items-center gap-1.5">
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

            {#if priceLabel && effectivePrice.range}
              <button
                type="button"
                data-testid="entry-price-pill"
                aria-label={formatEntryPriceAriaLabel(effectivePrice.range, false)}
                title="Edit price"
                onclick={() => startEditEntry(entry, "price")}
                class="inline-flex items-center h-5 px-2 rounded-full border border-[var(--border-default)] bg-[var(--surface-hover)] hover:border-[var(--border-strong)] text-[11px] font-medium tabular-nums transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {isFreePrice
                  ? 'text-[var(--ink-secondary)]'
                  : 'text-[var(--ink-primary)]'}"
              >
                {priceLabel}
              </button>
            {:else}
              <button
                type="button"
                aria-label={`Add price to ${displayTitle}`}
                onclick={() => startEditEntry(entry, "price")}
                class="inline-flex items-center h-5 px-1.5 rounded-full border border-dashed border-[var(--border-default)] text-[11px] font-medium text-[var(--ink-muted)] hover:text-[var(--ink-primary)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)] opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 transition-opacity duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer"
              >
                + Price
              </button>
            {/if}
          </div>
        {/if}

        {#if effectiveLocation}
          <div
            data-testid="entry-location"
            class="flex items-center justify-between gap-1.5 text-[11px] text-[var(--ink-secondary)] min-w-0"
          >
            <div
              class="flex items-center gap-1 min-w-0"
              title={effectiveLocation.address
                ? `${effectiveLocation.name} — ${effectiveLocation.address}`
                : effectiveLocation.name}
            >
              <TravelModeIcon
                kind="pin"
                size={12}
                class="shrink-0 text-[var(--ink-muted)]"
              />
              <span class="truncate">{effectiveLocation.name}</span>
            </div>
            <div class="flex items-center gap-0.5 shrink-0 opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 focus-within:opacity-100 transition-opacity duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none">
              <button
                type="button"
                aria-label={`Show ${effectiveLocation.name} on Map`}
                title="Show on Map"
                onclick={() =>
                  vault.jumpToMapMarker(`entry:${entry.id}`, { scopeFilter: section.dayId })}
                class="tp-btn tp-btn-ghost h-5 px-1 text-[11px] text-[var(--ink-muted)] hover:text-[var(--accent-ink)] shrink-0"
              >
                <svg
                  viewBox="0 0 16 16"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                  class="w-3 h-3"
                >
                  <path d="M2 3.5l4-1.5 4 1.5 4-1.5v10.5l-4 1.5-4-1.5-4 1.5V3.5z" />
                  <line x1="6" y1="2" x2="6" y2="12.5" />
                  <line x1="10" y1="3.5" x2="10" y2="14" />
                </svg>
              </button>
              <button
                type="button"
                aria-label={`Open ${effectiveLocation.name} in Maps`}
                title="Open in Apple Maps"
                onclick={() =>
                  void handleOpenExternalUrl(buildAppleMapsUrl(effectiveLocation))}
                class="tp-btn tp-btn-ghost h-5 px-1 text-[11px] text-[var(--ink-muted)] hover:text-[var(--accent-ink)] shrink-0"
              >
                <TravelModeIcon kind="external-link" size={11} />
              </button>
            </div>
          </div>
        {/if}

        {#if entry.notes}
          <p class="text-xs text-[var(--ink-secondary)] whitespace-pre-wrap break-words select-text leading-relaxed">
            {entry.notes}
          </p>
        {/if}

        <div class="pt-1 flex items-center justify-between gap-1.5 flex-wrap opacity-85 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none">
          <div class="flex items-center gap-1">
            {#if !category && !priceLabel}
              <button
                type="button"
                aria-label={`Add price to ${displayTitle}`}
                onclick={() => startEditEntry(entry, "price")}
                class="tp-btn tp-btn-ghost h-6 px-1.5 text-[11px] text-[var(--ink-muted)] hover:text-[var(--ink-primary)] opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 transition-opacity duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none"
              >
                + Price
              </button>
            {/if}
            <button
              type="button"
              aria-label={`Edit ${displayTitle}`}
              onclick={() => startEditEntry(entry)}
              class="tp-btn tp-btn-ghost h-6 px-1.5 text-[11px]"
            >
              Edit
            </button>
            <button
              type="button"
              aria-label={`Remove ${displayTitle}`}
              disabled={busyAction !== null}
              onclick={() => void handleDeleteEntry(entry.id)}
              class="tp-btn tp-btn-danger-quiet h-6 px-1.5 text-[11px]"
            >
              Remove
            </button>
          </div>

          {@render entryMoveControls(entry, entryIndex, section, displayTitle)}
        </div>
      </div>
    {/if}
  </li>
{/snippet}

{#snippet addEntryForm(section: Section)}
  <form
    onsubmit={(e) => {
      e.preventDefault();
      void submitAddEntry(section.id);
    }}
    class="rounded-lg border border-[var(--border-default)] bg-[var(--surface-elevated)] p-2.5 shadow-[var(--shadow-xs)] space-y-2"
  >
    <input
      use:autofocus
      type="text"
      aria-label="Entry title"
      aria-invalid={formErrorField === "title" ? "true" : undefined}
      bind:value={newEntryTitle}
      oninput={() => {
        formError = null;
        formErrorField = null;
      }}
      placeholder="e.g. Flight arrives 10:30am"
      class="tp-input px-2.5 py-1.5 text-xs"
    />
    <textarea
      rows="2"
      aria-label="Entry notes"
      bind:value={newEntryNotes}
      placeholder="Optional notes…"
      onkeydown={(e) =>
        handleTextareaShortcut(e, () => void submitAddEntry(section.id))}
      class="tp-input resize-none px-2.5 py-1.5 text-xs"
    ></textarea>
    {#if categories.length > 0}
      <select
        aria-label="Entry category"
        bind:value={newEntryCategoryId}
        class="tp-input h-7 px-2 text-xs"
      >
        <option value="">No category</option>
        {#each categories as cat (cat.id)}
          <option value={cat.id}>{cat.name}</option>
        {/each}
      </select>
    {/if}
    <LocationSearchInput
      value={newEntryLocation}
      onChange={(loc) => {
        newEntryLocation = loc;
      }}
      compact
    />
    <div class="space-y-1.5">
      <div class="grid grid-cols-2 gap-1.5">
        <div
          class="flex items-center h-7 rounded-[var(--tp-radius-md)] border bg-[var(--surface-elevated)] focus-within:border-[var(--accent)] focus-within:shadow-[0_0_0_3px_var(--accent-ring)] transition-[border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {formErrorField === 'price'
            ? 'border-[var(--danger)]'
            : 'border-[var(--border-default)] hover:border-[var(--border-strong)]'}"
        >
          <span
            aria-hidden="true"
            class="pl-2 pr-1 text-[11px] text-[var(--ink-muted)] tabular-nums select-none shrink-0"
          >
            {currencySymbol.trim()}
          </span>
          <input
            type="text"
            inputmode="decimal"
            aria-label="Minimum price"
            aria-invalid={formErrorField === "price" ? "true" : undefined}
            bind:value={newEntryPriceMin}
            oninput={() => {
              formError = null;
              formErrorField = null;
            }}
            placeholder="Min"
            class="w-full min-w-0 h-full bg-transparent pr-2 text-xs text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none tabular-nums"
          />
        </div>
        <div
          class="flex items-center h-7 rounded-[var(--tp-radius-md)] border bg-[var(--surface-elevated)] focus-within:border-[var(--accent)] focus-within:shadow-[0_0_0_3px_var(--accent-ring)] transition-[border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {formErrorField === 'price'
            ? 'border-[var(--danger)]'
            : 'border-[var(--border-default)] hover:border-[var(--border-strong)]'}"
        >
          <span
            aria-hidden="true"
            class="pl-2 pr-1 text-[11px] text-[var(--ink-muted)] tabular-nums select-none shrink-0"
          >
            {currencySymbol.trim()}
          </span>
          <input
            type="text"
            inputmode="decimal"
            aria-label="Maximum price"
            aria-invalid={formErrorField === "price" ? "true" : undefined}
            bind:value={newEntryPriceMax}
            oninput={() => {
              formError = null;
              formErrorField = null;
            }}
            placeholder="Max (opt.)"
            class="w-full min-w-0 h-full bg-transparent pr-2 text-xs text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none tabular-nums"
          />
        </div>
      </div>
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          onclick={() => {
            newEntryPriceMin = "0";
            newEntryPriceMax = "";
            formError = null;
            formErrorField = null;
          }}
          class="tp-btn tp-btn-secondary h-6 px-2 text-[11px]"
        >
          Free
        </button>
        {#if newEntryPriceMin || newEntryPriceMax}
          <button
            type="button"
            onclick={() => {
              newEntryPriceMin = "";
              newEntryPriceMax = "";
              formError = null;
              formErrorField = null;
            }}
            class="tp-btn tp-btn-ghost h-6 px-2 text-[11px]"
          >
            Clear
          </button>
        {/if}
      </div>
    </div>
    {#if formError}
      <p role="alert" class="text-xs text-[var(--danger-ink)]">{formError}</p>
    {/if}
    <div class="flex items-center justify-between gap-2">
      <span class="text-[11px] text-[var(--ink-muted)]">⌘/Ctrl+Enter</span>
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          onclick={() => closeInlineEditors()}
          class="tp-btn tp-btn-ghost h-7 px-2.5 text-xs"
        >
          Cancel
        </button>
        <button
          type="submit"
          disabled={busyAction !== null}
          class="tp-btn tp-btn-primary h-7 px-2.5 text-xs"
        >
          {busyAction === "add-entry" ? "Adding…" : "Add Entry"}
        </button>
      </div>
    </div>
  </form>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  onkeydown={handleBoardKeyDown}
  class="flex-1 flex flex-col min-w-0 min-h-0 bg-[var(--surface-canvas)]"
>
  <!-- Sub-header toolbar -->
  <div
    class="relative z-20 min-h-11 px-4 py-1.5 border-b border-[var(--border-subtle)] bg-[var(--surface-toolbar)] flex items-center justify-between gap-3 shrink-0 select-none"
  >
    <div class="flex items-center gap-2 min-w-0">
      <button
        type="button"
        aria-expanded={trayOpen}
        aria-controls="schedule-cards-tray"
        onclick={() => (trayOpen = !trayOpen)}
        class="tp-btn h-8 px-2.5 text-xs {trayOpen
          ? 'bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-ink)]'
          : 'tp-btn-secondary'}"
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
          <rect x="2" y="2.5" width="12" height="11" rx="2" />
          <line x1="6" y1="2.5" x2="6" y2="13.5" />
        </svg>
        <span>Cards</span>
        {#if unscheduledCardCount > 0}
          <span
            title="Unscheduled Cards"
            class="text-[11px] font-medium tabular-nums px-1.5 py-0.25 rounded-full {trayOpen
              ? 'bg-white/75 text-[var(--accent-ink)]'
              : 'bg-[var(--surface-hover)] text-[var(--ink-secondary)]'}"
          >
            {unscheduledCardCount}
          </span>
        {/if}
      </button>
    </div>

    <div
      bind:this={budgetAnchorEl}
      data-testid="schedule-summary"
      class="relative flex items-center gap-2.5 min-w-0"
    >
      <span class="text-xs font-medium text-[var(--ink-secondary)] tabular-nums shrink-0">
        {totalTripEntries} {totalTripEntries === 1 ? "entry" : "entries"} · {days.length} {days.length === 1 ? "day" : "days"}
      </span>

      <span class="h-3.5 w-px bg-[var(--border-default)] shrink-0" aria-hidden="true"></span>

      <div
        role="group"
        aria-label="Default travel mode"
        data-testid="schedule-travel-mode-switcher"
        class="inline-flex items-center gap-0.5 p-0.5 rounded-lg bg-[var(--surface-hover)] border border-[var(--border-subtle)] shrink-0"
      >
        {#each TRAVEL_MODES as mode (mode)}
          {@const active = defaultTravelMode === mode}
          <button
            type="button"
            aria-pressed={active}
            disabled={savingTravelMode || !trip}
            onclick={() => void handleSetDefaultTravelMode(mode)}
            class="inline-flex items-center gap-1 h-7 px-2 rounded-md text-xs font-medium border transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer disabled:opacity-60 {active
              ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-ink)]'
              : 'border-transparent text-[var(--ink-secondary)] hover:text-[var(--ink-primary)] hover:bg-[var(--surface-elevated)]/60'}"
          >
            <TravelModeIcon kind={mode} size={13} class="shrink-0" />
            <span>{TRAVEL_MODE_LABELS[mode]}</span>
          </button>
        {/each}
      </div>

      <span class="h-3.5 w-px bg-[var(--border-default)] shrink-0" aria-hidden="true"></span>

      {#if budgetSummary.budgetMinor !== null && budgetSummary.status !== null}
        {@const status = budgetSummary.status}
        {@const fillPercent = getBudgetFillPercent(budgetSummary.total, budgetSummary.budgetMinor)}
        {@const statusPillClass =
          status.kind === "within"
            ? "bg-[var(--success-soft)] border-[var(--success-border)] text-[var(--success-text)]"
            : status.kind === "straddling"
              ? "bg-[var(--warning-soft)] border-[var(--warning-border)] text-[var(--warning-ink)]"
              : "bg-[var(--danger-soft)] border-[var(--danger-border)] text-[var(--danger-ink)]"}
        {@const barTrackClass =
          status.kind === "within"
            ? "bg-emerald-950/10"
            : status.kind === "straddling"
              ? "bg-amber-950/10"
              : "bg-red-950/10"}
        {@const barFillClass =
          status.kind === "within"
            ? "bg-emerald-600"
            : status.kind === "straddling"
              ? "bg-amber-500"
              : "bg-red-600"}
        <button
          type="button"
          data-testid="budget-summary-trigger"
          aria-expanded={showBudgetDialog}
          aria-haspopup="dialog"
          onclick={(e) => toggleBudgetDialog(e.currentTarget)}
          class="inline-flex items-center gap-2 h-8 px-2.5 rounded-lg border transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {showBudgetDialog
            ? 'bg-[var(--surface-hover)] border-[var(--border-strong)]'
            : 'bg-[var(--surface-elevated)] border-[var(--border-subtle)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)]/60'}"
        >
          {#if overallTotalLabel}
            <span data-testid="schedule-total" class="text-xs font-semibold text-[var(--ink-primary)] tabular-nums">
              {overallTotalLabel}
            </span>
            {#if budgetSummary.total.unpricedCount > 0}
              <span class="text-[11px] text-[var(--ink-muted)] tabular-nums">
                · {budgetSummary.total.unpricedCount} unpriced
              </span>
            {/if}
          {:else}
            <span class="text-xs font-medium text-[var(--ink-secondary)] tabular-nums">
              Budget {formatMinorAmount(budgetSummary.budgetMinor, currency)}
            </span>
          {/if}

          <span
            data-testid="budget-status-pill"
            data-budget-status={status.kind}
            class="inline-flex items-center gap-1.5 h-5 px-2 rounded-full border text-[11px] font-medium tabular-nums shrink-0 {statusPillClass}"
          >
            <span>{formatBudgetStatusText(status)}</span>
          </span>

          <span
            aria-hidden="true"
            class="h-1.5 w-16 rounded-full overflow-hidden shrink-0 {barTrackClass}"
          >
            <span
              class="block h-full rounded-full transition-[width] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {barFillClass}"
              style="width: {fillPercent}%"
            ></span>
          </span>
        </button>
      {:else}
        <div class="flex items-center gap-1.5 min-w-0">
          {#if overallTotalLabel}
            <button
              type="button"
              data-testid="schedule-total"
              aria-expanded={showBudgetDialog}
              aria-haspopup="dialog"
              onclick={(e) => toggleBudgetDialog(e.currentTarget)}
              class="inline-flex items-center gap-1.5 h-7 px-2 rounded-lg text-xs tabular-nums transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer {showBudgetDialog
                ? 'bg-[var(--surface-hover)] text-[var(--ink-primary)]'
                : 'hover:bg-[var(--surface-hover)] text-[var(--ink-primary)]'}"
            >
              <span class="font-semibold">{overallTotalLabel}</span>
              {#if budgetSummary.total.unpricedCount > 0}
                <span class="text-[11px] text-[var(--ink-muted)]">
                  · {budgetSummary.total.unpricedCount} unpriced
                </span>
              {/if}
            </button>
          {/if}

          <button
            type="button"
            aria-expanded={showBudgetDialog}
            aria-haspopup="dialog"
            onclick={(e) => toggleBudgetDialog(e.currentTarget)}
            class="tp-btn tp-btn-ghost h-7 px-2 text-xs text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
          >
            Set budget
          </button>
        </div>
      {/if}

      {#if showBudgetDialog}
        <div
          bind:this={budgetDialogEl}
          role="dialog"
          aria-label="Trip Budget and Category Breakdown"
          class="absolute top-full left-1/2 -translate-x-1/2 mt-2 z-30 w-[340px] rounded-xl border border-[var(--border-subtle)] bg-[var(--surface-elevated)] p-3.5 shadow-[var(--shadow-popover)] space-y-3.5 text-left"
        >
          <div class="flex items-center justify-between gap-2">
            <div class="flex items-center gap-2 min-w-0">
              <h3 class="text-xs font-semibold text-[var(--ink-primary)]">
                Trip Budget
              </h3>
              <span class="inline-flex items-center h-5 px-1.5 rounded-md bg-[var(--surface-hover)] border border-[var(--border-subtle)] text-[11px] font-medium text-[var(--ink-secondary)] tabular-nums">
                {currency}
              </span>
            </div>
            <button
              type="button"
              disabled={savingBudget}
              onclick={() => closeBudgetDialog(true)}
              aria-label="Close budget breakdown"
              class="tp-btn tp-btn-ghost w-7 h-7 -mt-1 -mr-1 p-0 shrink-0"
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
                <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
              </svg>
            </button>
          </div>

          <form
            onsubmit={(e) => {
              e.preventDefault();
              void handleSaveBudget();
            }}
            class="space-y-2"
          >
            <div class="flex items-center gap-1.5">
              <div
                class="flex items-center flex-1 min-w-0 h-8 rounded-[var(--tp-radius-md)] border bg-[var(--surface-elevated)] focus-within:border-[var(--accent)] focus-within:shadow-[0_0_0_3px_var(--accent-ring)] transition-[border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {budgetError
                  ? 'border-[var(--danger)]'
                  : 'border-[var(--border-default)] hover:border-[var(--border-strong)]'}"
              >
                <span
                  aria-hidden="true"
                  class="pl-2.5 pr-1 text-xs text-[var(--ink-muted)] tabular-nums select-none shrink-0"
                >
                  {currencySymbol.trim()}
                </span>
                <input
                  type="text"
                  inputmode="decimal"
                  aria-label="Trip budget"
                  aria-invalid={budgetError ? "true" : undefined}
                  bind:value={budgetInput}
                  oninput={() => (budgetError = null)}
                  placeholder="No limit"
                  class="w-full min-w-0 h-full bg-transparent pr-2.5 text-xs text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none tabular-nums"
                />
              </div>
              <button
                type="submit"
                disabled={savingBudget || !trip}
                class="tp-btn tp-btn-primary h-8 px-3 text-xs shrink-0"
              >
                {savingBudget ? "Saving…" : "Save"}
              </button>
              {#if trip?.budgetMinor !== null && trip?.budgetMinor !== undefined}
                <button
                  type="button"
                  disabled={savingBudget}
                  onclick={() => void handleClearBudget()}
                  class="tp-btn tp-btn-ghost h-8 px-2 text-xs shrink-0"
                >
                  Clear
                </button>
              {/if}
            </div>

            {#if budgetError}
              <p role="alert" class="text-xs text-[var(--danger-ink)]">{budgetError}</p>
            {/if}

            <p class="text-[11px] text-[var(--ink-muted)]">
              Change Trip currency in Edit Trip.
            </p>
          </form>

          {#if budgetSummary.budgetMinor !== null && budgetSummary.status !== null}
            {@const status = budgetSummary.status}
            {@const summaryBoxClass =
              status.kind === "within"
                ? "bg-[var(--success-soft)] border-[var(--success-border)] text-[var(--success-text)]"
                : status.kind === "straddling"
                  ? "bg-[var(--warning-soft)] border-[var(--warning-border)] text-[var(--warning-ink)]"
                  : "bg-[var(--danger-soft)] border-[var(--danger-border)] text-[var(--danger-ink)]"}
            <div class="rounded-lg border px-2.5 py-2 text-xs tabular-nums flex items-center justify-between gap-2 {summaryBoxClass}">
              <span>
                Cap {formatMinorAmount(budgetSummary.budgetMinor, currency)}
              </span>
              <span class="font-semibold">
                {formatBudgetStatusText(status)}
              </span>
            </div>
          {/if}

          <div class="border-t border-[var(--border-subtle)] pt-3 space-y-2">
            <h4 class="text-xs font-semibold text-[var(--ink-primary)]">
              By Category
            </h4>

            {#if budgetSummary.categories.length === 0}
              <p class="text-xs text-[var(--ink-muted)]">
                No scheduled entries yet.
              </p>
            {:else}
              <ul class="space-y-1.5" aria-label="Category budget breakdown">
                {#each budgetSummary.categories as row (row.categoryId ?? "uncategorized")}
                  {@const rowTotal = formatRollupLabel(row.rollup)}
                  {@const dotClass = row.color
                    ? getCategoryColorStyle(row.color).dotClass
                    : "bg-[var(--border-strong)]"}
                  <li class="flex items-baseline justify-between gap-2 text-xs">
                    <div class="flex items-center gap-2 min-w-0">
                      <span
                        class="w-1.5 h-1.5 rounded-full shrink-0 {dotClass}"
                        aria-hidden="true"
                      ></span>
                      <span class="text-[var(--ink-primary)] truncate">
                        {row.categoryName}
                      </span>
                    </div>
                    <div class="flex items-baseline gap-1 shrink-0 tabular-nums">
                      {#if rowTotal}
                        <span class="font-medium text-[var(--ink-primary)]">
                          {rowTotal}
                        </span>
                      {/if}
                      {#if row.rollup.unpricedCount > 0}
                        <span class="text-[11px] text-[var(--ink-muted)]">
                          {#if rowTotal}· {/if}{row.rollup.unpricedCount} unpriced
                        </span>
                      {/if}
                    </div>
                  </li>
                {/each}
              </ul>

              <div class="border-t border-[var(--border-subtle)] pt-2 flex items-baseline justify-between gap-2 text-xs tabular-nums">
                <span class="font-semibold text-[var(--ink-primary)]">
                  Schedule total
                </span>
                <div class="flex items-baseline gap-1 shrink-0">
                  {#if overallTotalLabel}
                    <span class="font-semibold text-[var(--ink-primary)]">
                      {overallTotalLabel}
                    </span>
                  {/if}
                  {#if budgetSummary.total.unpricedCount > 0}
                    <span class="text-[11px] text-[var(--ink-muted)]">
                      {#if overallTotalLabel}· {/if}{budgetSummary.total.unpricedCount} unpriced
                    </span>
                  {/if}
                </div>
              </div>
            {/if}
          </div>
        </div>
      {/if}
    </div>

    <div bind:this={exportAnchorEl} class="relative flex items-center gap-2 shrink-0">
      {#if exportSuccessMessage}
        <div
          role="status"
          class="bg-[var(--success-soft)] border border-[var(--success-border)] text-[var(--success-text)] text-xs rounded-lg px-2.5 py-1 flex items-center gap-1.5 max-w-[240px]"
        >
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.75"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-3.5 h-3.5 shrink-0"
          >
            <path d="M3.5 8.5l3 3 6-6.5" />
          </svg>
          <span class="truncate">{exportSuccessMessage}</span>
          <button
            type="button"
            aria-label="Dismiss export status"
            onclick={() => (exportSuccessMessage = null)}
            class="w-5 h-5 -mr-1 inline-flex items-center justify-center rounded hover:bg-emerald-100 cursor-pointer shrink-0"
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
      {/if}

      <button
        bind:this={exportTriggerEl}
        type="button"
        disabled={showExportDialog && exportingFormat !== null}
        aria-expanded={showExportDialog}
        aria-haspopup="dialog"
        onclick={() => {
          if (showExportDialog) {
            closeExportDialog(false);
          } else {
            closeBudgetDialog(false);
            closeLegPicker(false);
            showExportDialog = true;
            exportError = null;
          }
        }}
        class="tp-btn h-8 px-3 text-xs {showExportDialog
          ? 'bg-[var(--surface-hover)] border border-[var(--border-strong)] text-[var(--ink-primary)]'
          : 'tp-btn-primary'}"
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
          <path d="M8 2.5v7.5M5.25 5.25L8 2.5l2.75 2.75" />
          <path d="M3 10.5v2a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1v-2" />
        </svg>
        <span>Export Itinerary</span>
      </button>

      {#if showExportDialog}
        <div
          bind:this={exportDialogEl}
          role="dialog"
          aria-label="Export Itinerary"
          class="absolute top-full right-0 mt-2 z-30 w-[296px] rounded-xl border border-[var(--border-subtle)] bg-[var(--surface-elevated)] p-3.5 shadow-[var(--shadow-popover)] space-y-3"
        >
          <div class="flex items-start justify-between gap-2">
            <div>
              <h3 class="text-xs font-semibold text-[var(--ink-primary)]">
                Export Itinerary
              </h3>
              <p class="text-xs text-[var(--ink-muted)] mt-0.5 leading-relaxed">
                Generate a standalone file to read offline or print.
              </p>
            </div>
            <button
              type="button"
              disabled={exportingFormat !== null}
              onclick={() => closeExportDialog(true)}
              aria-label="Close export options"
              class="tp-btn tp-btn-ghost w-7 h-7 -mt-1 -mr-1 p-0 shrink-0"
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
                <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
              </svg>
            </button>
          </div>

          <div class="space-y-2">
            <label class="flex items-center gap-2 text-xs text-[var(--ink-secondary)] cursor-pointer select-none">
              <input
                type="checkbox"
                bind:checked={includeBackupIdeas}
                class="rounded border-[var(--border-strong)] accent-[var(--accent)]"
              />
              <span>Include unscheduled backup ideas</span>
            </label>

            <label class="flex items-center gap-2 text-xs text-[var(--ink-secondary)] cursor-pointer select-none">
              <input
                type="checkbox"
                bind:checked={includeBudget}
                class="rounded border-[var(--border-strong)] accent-[var(--accent)]"
              />
              <span>Include prices &amp; budget</span>
            </label>
          </div>

          {#if exportError}
            <div
              role="alert"
              class="bg-[var(--danger-soft)] border border-[var(--danger-border)] text-[var(--danger-ink)] rounded-lg px-2.5 py-2 text-xs break-words"
            >
              {exportError}
            </div>
          {/if}

          <div class="grid grid-cols-2 gap-2">
            <button
              type="button"
              disabled={exportingFormat !== null}
              onclick={() => void handleExport("html")}
              class="tp-btn tp-btn-primary h-8 px-2.5 text-xs"
            >
              {exportingFormat === "html" ? "Exporting…" : "Offline HTML"}
            </button>
            <button
              type="button"
              disabled={exportingFormat !== null}
              onclick={() => void handleExport("pdf")}
              class="tp-btn tp-btn-secondary h-8 px-2.5 text-xs"
            >
              {exportingFormat === "pdf" ? "Preparing…" : "Print-Ready PDF"}
            </button>
          </div>
        </div>
      {/if}
    </div>
  </div>

  {#if boardError}
    <div
      role="alert"
      class="px-4 py-2 bg-[var(--danger-soft)] border-b border-[var(--danger-border)] text-xs text-[var(--danger-ink)] flex items-center justify-between gap-2 shrink-0"
    >
      <span class="break-words">{boardError}</span>
      <button
        type="button"
        aria-label="Dismiss schedule error"
        onclick={() => (boardError = null)}
        class="w-6 h-6 inline-flex items-center justify-center rounded hover:bg-[var(--danger-border)]/50 cursor-pointer shrink-0"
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
  {/if}

  <!-- Split body: collapsible Cards tray + horizontal multi-day board -->
  <div class="flex-1 flex min-h-0 overflow-hidden">
    {#if trayOpen}
      <ScheduleCardsTray
        onDragCardStart={(cardId) => {
          draggedTrayCardId = cardId;
          draggedEntryId = null;
          draggedDayId = null;
        }}
        onDragCardEnd={() => {
          clearDragState();
        }}
        onQuickScheduleStateChange={(open) => {
          trayQuickScheduleOpen = open;
        }}
        onError={(msg) => {
          boardError = msg;
        }}
      />
    {/if}

    <div
      bind:this={boardScrollEl}
      data-testid="schedule-board-columns"
      class="flex-1 overflow-x-auto overflow-y-hidden p-4 flex items-start gap-4 min-w-0"
    >
      {#each days as day, dayIndex (day.id)}
        {@const dayLabel = formatDayTabLabel(dayIndex, trip?.startDate ?? null)}
        {@const labelParts = splitDayLabel(dayLabel)}
        {@const dayEntryCount = getDayEntryCount(day)}
        {@const dayRollup = dayBudgetMap.get(day.id)?.rollup ?? null}
        {@const dayTotalLabel = dayRollup ? formatRollupLabel(dayRollup) : null}
        {@const dayTravel = dayTravelSummaryMap.get(day.id) ?? null}
        {@const customSections = hasCustomSections(day)}
        {@const defaultSection = getDefaultSection(day)}
        {@const availableQuickPicks = getAvailableQuickPicks(day)}
        <section
          aria-label={dayLabel}
          data-schedule-day-id={day.id}
          ondragover={(e) => {
            if (isDayDrag(e)) {
              e.preventDefault();
              dropTargetDayId = day.id;
            }
          }}
          ondragleave={(e) => {
            if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
            if (dropTargetDayId === day.id) dropTargetDayId = null;
          }}
          ondrop={(e) => {
            if (isDayDrag(e)) {
              void handleDropOnDayColumn(e, day);
            }
          }}
          class="w-[316px] shrink-0 max-h-full flex flex-col rounded-xl bg-[var(--surface-panel)] border transition-[border-color,box-shadow] duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {dropTargetDayId === day.id
            ? 'border-[var(--accent)] ring-2 ring-[var(--accent-ring)]'
            : 'border-[var(--border-subtle)]'}"
        >
          <!-- Day Column Header -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            data-testid="day-header"
            draggable="true"
            ondragstart={(e) => handleDayDragStart(e, day.id)}
            ondragend={clearDragState}
            class="group/day px-3 py-2.5 border-b border-[var(--border-subtle)] shrink-0 cursor-grab active:cursor-grabbing select-none"
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-1.5 min-w-0">
              <button
                type="button"
                aria-label={`Reorder Day ${dayIndex + 1}`}
                title="Drag to reorder day or press Alt+← / Alt+→"
                onkeydown={(e) => handleDayHeaderKeyDown(e, dayIndex)}
                class="w-5 h-5 -ml-1 inline-flex items-center justify-center rounded text-[var(--ink-muted)] opacity-60 group-hover/day:opacity-100 hover:bg-[var(--surface-hover)] shrink-0 cursor-grab active:cursor-grabbing"
              >
                <svg
                  viewBox="0 0 16 16"
                  fill="currentColor"
                  aria-hidden="true"
                  class="w-3.5 h-3.5"
                >
                  <circle cx="5.5" cy="4.5" r="1.1" />
                  <circle cx="10.5" cy="4.5" r="1.1" />
                  <circle cx="5.5" cy="8" r="1.1" />
                  <circle cx="10.5" cy="8" r="1.1" />
                  <circle cx="5.5" cy="11.5" r="1.1" />
                  <circle cx="10.5" cy="11.5" r="1.1" />
                </svg>
              </button>
              <div class="min-w-0">
                <div class="flex items-baseline gap-1.5">
                  <h2 class="text-sm font-semibold text-[var(--ink-primary)] tracking-[-0.01em] truncate">
                    {labelParts.primary}
                  </h2>
                  {#if labelParts.dateSuffix}
                    <span class="text-xs text-[var(--ink-muted)] tabular-nums shrink-0">
                      {labelParts.dateSuffix}
                    </span>
                  {/if}
                </div>
              </div>
              <span
                class="text-[11px] font-medium tabular-nums text-[var(--ink-muted)] bg-[var(--surface-hover)] px-1.5 py-0.5 rounded-full shrink-0"
              >
                {dayEntryCount}
              </span>
            </div>

            <div class="flex items-center gap-0.5 shrink-0">
              {#if days.length > 1}
                <button
                  type="button"
                  aria-label={`Move Day ${dayIndex + 1} left`}
                  title="Move day left (Alt+←)"
                  disabled={dayIndex === 0 || busyAction !== null}
                  onclick={() => void handleMoveDay(dayIndex, -1)}
                  class="tp-btn tp-btn-ghost w-6 h-6 p-0 opacity-0 group-hover/day:opacity-100 group-focus-within/day:opacity-100 focus-visible:opacity-100 transition-opacity"
                >
                  <svg
                    viewBox="0 0 16 16"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.6"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                    class="w-3 h-3"
                  >
                    <path d="M9.75 4L5.75 8l4 4" />
                  </svg>
                </button>
                <button
                  type="button"
                  aria-label={`Move Day ${dayIndex + 1} right`}
                  title="Move day right (Alt+→)"
                  disabled={dayIndex === days.length - 1 || busyAction !== null}
                  onclick={() => void handleMoveDay(dayIndex, 1)}
                  class="tp-btn tp-btn-ghost w-6 h-6 p-0 opacity-0 group-hover/day:opacity-100 group-focus-within/day:opacity-100 focus-visible:opacity-100 transition-opacity"
                >
                  <svg
                    viewBox="0 0 16 16"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.6"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                    class="w-3 h-3"
                  >
                    <path d="M6.25 4l4 4-4 4" />
                  </svg>
                </button>
              {/if}

              <button
                type="button"
                aria-label={`Add section to Day ${dayIndex + 1}`}
                title="Add Section"
                onclick={() => openAddSection(day.id)}
                class="tp-btn tp-btn-ghost h-6 px-1.5 text-[11px]"
              >
                + Section
              </button>

              {#if defaultSection}
                <button
                  type="button"
                  aria-label={`Add note to Day ${dayIndex + 1}`}
                  title="Add standalone note"
                  onclick={() => openAddEntry(defaultSection.id)}
                  class="tp-btn tp-btn-ghost h-6 px-1.5 text-[11px]"
                >
                  + Note
                </button>
              {/if}
            </div>
            </div>

            {#if (dayTotalLabel && dayRollup) || (dayTravel && dayTravel.legCount > 0)}
              <div
                class="mt-1.5 pt-1.5 border-t border-[var(--border-subtle)]/70 flex items-center justify-between gap-2 flex-wrap text-xs tabular-nums"
              >
                {#if dayTotalLabel && dayRollup}
                  <div
                    data-testid="day-total"
                    class="flex items-baseline gap-1.5"
                  >
                    <span class="font-semibold text-[var(--ink-primary)]">
                      {dayTotalLabel}
                    </span>
                    {#if dayRollup.unpricedCount > 0}
                      <span class="text-[11px] text-[var(--ink-muted)]">
                        · {dayRollup.unpricedCount} unpriced
                      </span>
                    {/if}
                  </div>
                {/if}

                {#if dayTravel && dayTravel.legCount > 0}
                  {@const dayTravelText = formatDayTravelText(dayTravel)}
                  <div
                    data-testid="day-travel-summary"
                    data-has-estimates={dayTravel.hasEstimates ? "true" : undefined}
                    aria-label={formatDayTravelAriaLabel(dayTravel)}
                    title={dayTravel.hasEstimates
                      ? `Includes ${dayTravel.estimatedLegCount} straight-line ${dayTravel.estimatedLegCount === 1 ? "estimate" : "estimates"}`
                      : `${dayTravel.legCount} routed travel ${dayTravel.legCount === 1 ? "leg" : "legs"}`}
                    class="inline-flex items-center gap-1 text-[11px] font-medium tabular-nums {dayTravel.hasEstimates
                      ? 'text-[var(--ink-secondary)]'
                      : 'text-[var(--ink-secondary)]'}"
                  >
                    <TravelModeIcon
                      kind="route"
                      size={12}
                      class="shrink-0 text-[var(--ink-muted)]"
                    />
                    <span>{dayTravelText}</span>
                    {#if dayTravel.hasEstimates && dayTravel.routedLegCount > 0}
                      <span class="text-[10px] text-[var(--ink-muted)]">
                        (+{dayTravel.estimatedLegCount} est.)
                      </span>
                    {/if}
                  </div>
                {/if}
              </div>
            {/if}
          </div>

          <!-- Day Column Body -->
          <div class="flex-1 overflow-y-auto p-2.5 space-y-2.5">
            {#if !customSections && defaultSection}
              <!-- Progressive mode: hide redundant All-Day header; column body is drop zone -->
              <div
                data-schedule-section-id={defaultSection.id}
                ondragover={(e) => {
                  if (isDayDrag(e)) return;
                  e.preventDefault();
                  dropTargetSectionId = defaultSection.id;
                }}
                ondragleave={(e) => {
                  if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
                  if (dropTargetSectionId === defaultSection.id) {
                    dropTargetSectionId = null;
                  }
                }}
                ondrop={(e) => void handleDropOnSection(e, defaultSection)}
                class="min-h-[84px] rounded-lg space-y-2.5 transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {dropTargetSectionId === defaultSection.id
                  ? 'bg-[var(--accent-soft)]/50 outline-2 outline-dashed outline-[var(--accent)] -outline-offset-2 p-1.5 -m-1.5'
                  : ''}"
              >
                {#if defaultSection.entries.length > 0}
                  <ul class="space-y-2.5">
                    {#each defaultSection.entries as entry, entryIndex (entry.id)}
                      {@render entryItem(entry, entryIndex, defaultSection)}
                    {/each}
                  </ul>
                {:else if addingEntrySectionId !== defaultSection.id && addingSectionDayId !== day.id}
                  <div class="rounded-lg border border-dashed border-[var(--border-default)] px-3 py-6 text-center">
                    <p class="text-xs text-[var(--ink-muted)]">
                      Drop Cards here or add a note
                    </p>
                  </div>
                {/if}

                {#if addingEntrySectionId === defaultSection.id}
                  {@render addEntryForm(defaultSection)}
                {/if}
              </div>
            {:else}
              <!-- Subdivided mode: show crisp Section dividers with full management -->
              {#each day.sections as section, sectionIndex (section.id)}
                {@const sectionRollup = sectionBudgetMap.get(section.id)?.rollup ?? null}
                {@const sectionTotalLabel = sectionRollup ? formatRollupLabel(sectionRollup) : null}
                <section
                  aria-label={section.name}
                  data-schedule-section-id={section.id}
                  ondragover={(e) => {
                    if (isDayDrag(e)) return;
                    e.preventDefault();
                    dropTargetSectionId = section.id;
                  }}
                  ondragleave={(e) => {
                    if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
                    if (dropTargetSectionId === section.id) {
                      dropTargetSectionId = null;
                    }
                  }}
                  ondrop={(e) => void handleDropOnSection(e, section)}
                  class="space-y-2 rounded-lg p-1.5 -mx-1.5 transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none {dropTargetSectionId === section.id
                    ? 'bg-[var(--accent-soft)]/50 outline-2 outline-dashed outline-[var(--accent)] -outline-offset-2'
                    : ''}"
                >
                  <div class="group/sec flex items-center justify-between gap-1.5 px-1 pt-0.5">
                    {#if editingSectionId === section.id}
                      <form
                        onsubmit={(e) => {
                          e.preventDefault();
                          void submitRenameSection(section.id);
                        }}
                        class="flex-1 space-y-1"
                      >
                        <div class="flex items-center gap-1">
                          <input
                            use:autofocus
                            type="text"
                            aria-label="Rename section"
                            aria-invalid={formError ? "true" : undefined}
                            bind:value={editingSectionName}
                            oninput={() => (formError = null)}
                            class="tp-input h-7 px-2 text-xs flex-1 min-w-0"
                          />
                          <button
                            type="submit"
                            disabled={busyAction !== null}
                            class="tp-btn tp-btn-primary h-7 px-2 text-[11px]"
                          >
                            Save
                          </button>
                          <button
                            type="button"
                            onclick={() => closeInlineEditors()}
                            class="tp-btn tp-btn-ghost h-7 px-1.5 text-[11px]"
                          >
                            Cancel
                          </button>
                        </div>
                        {#if formError}
                          <p role="alert" class="text-xs text-[var(--danger-ink)]">{formError}</p>
                        {/if}
                      </form>
                    {:else}
                      <div class="flex items-center gap-1.5 min-w-0">
                        <h3 class="text-xs font-semibold text-[var(--ink-secondary)] truncate">
                          {section.name}
                        </h3>
                        <span class="text-[11px] tabular-nums text-[var(--ink-muted)]">
                          {section.entries.length}
                        </span>
                      </div>

                      {#if sectionTotalLabel && sectionRollup}
                        <div
                          data-testid="section-subtotal"
                          class="ml-auto flex items-baseline gap-1 text-[11px] tabular-nums shrink-0 pr-1"
                        >
                          <span class="font-medium text-[var(--ink-secondary)]">
                            {sectionTotalLabel}
                          </span>
                          {#if sectionRollup.unpricedCount > 0}
                            <span class="text-[var(--ink-muted)]">
                              · {sectionRollup.unpricedCount} unpriced
                            </span>
                          {/if}
                        </div>
                      {/if}

                      <div class="flex items-center gap-0.5 shrink-0">
                        <button
                          type="button"
                          aria-label={`Add entry to ${section.name}`}
                          title={`Add note to ${section.name}`}
                          onclick={() => openAddEntry(section.id)}
                          class="tp-btn tp-btn-ghost w-6 h-6 p-0 text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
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
                            <path d="M8 3.5v9M3.5 8h9" />
                          </svg>
                        </button>

                        {#if !section.isDefaultAllDay}
                          <button
                            type="button"
                            aria-label={`Rename ${section.name}`}
                            title="Rename Section"
                            onclick={() => startRenameSection(section)}
                            class="tp-btn tp-btn-ghost w-6 h-6 p-0 opacity-0 group-hover/sec:opacity-100 group-focus-within/sec:opacity-100 focus-visible:opacity-100"
                          >
                            <svg
                              viewBox="0 0 16 16"
                              fill="none"
                              stroke="currentColor"
                              stroke-width="1.5"
                              stroke-linecap="round"
                              stroke-linejoin="round"
                              aria-hidden="true"
                              class="w-3 h-3"
                            >
                              <path d="M11.2 2.8a1.5 1.5 0 0 1 2.1 2.1L5.8 12.4 2.5 13.5l1.1-3.3 7.6-7.4z" />
                            </svg>
                          </button>

                          <button
                            type="button"
                            aria-label={`Move ${section.name} up`}
                            title="Move Section up"
                            disabled={sectionIndex <= 1 || busyAction !== null}
                            onclick={() => void handleMoveSection(day, sectionIndex, -1)}
                            class="tp-btn tp-btn-ghost w-6 h-6 p-0 opacity-0 group-hover/sec:opacity-100 group-focus-within/sec:opacity-100 focus-visible:opacity-100"
                          >
                            <svg
                              viewBox="0 0 16 16"
                              fill="none"
                              stroke="currentColor"
                              stroke-width="1.6"
                              stroke-linecap="round"
                              stroke-linejoin="round"
                              aria-hidden="true"
                              class="w-3 h-3"
                            >
                              <path d="M4 9.75l4-4 4 4" />
                            </svg>
                          </button>

                          <button
                            type="button"
                            aria-label={`Move ${section.name} down`}
                            title="Move Section down"
                            disabled={sectionIndex >= day.sections.length - 1 || busyAction !== null}
                            onclick={() => void handleMoveSection(day, sectionIndex, 1)}
                            class="tp-btn tp-btn-ghost w-6 h-6 p-0 opacity-0 group-hover/sec:opacity-100 group-focus-within/sec:opacity-100 focus-visible:opacity-100"
                          >
                            <svg
                              viewBox="0 0 16 16"
                              fill="none"
                              stroke="currentColor"
                              stroke-width="1.6"
                              stroke-linecap="round"
                              stroke-linejoin="round"
                              aria-hidden="true"
                              class="w-3 h-3"
                            >
                              <path d="M4 6.25l4 4 4-4" />
                            </svg>
                          </button>

                          <button
                            type="button"
                            aria-label={`Delete ${section.name}`}
                            title="Delete Section"
                            disabled={busyAction !== null}
                            onclick={() => requestDeleteSection(section)}
                            class="tp-btn tp-btn-danger-quiet w-6 h-6 p-0 opacity-0 group-hover/sec:opacity-100 group-focus-within/sec:opacity-100 focus-visible:opacity-100"
                          >
                            <svg
                              viewBox="0 0 16 16"
                              fill="none"
                              stroke="currentColor"
                              stroke-width="1.5"
                              stroke-linecap="round"
                              stroke-linejoin="round"
                              aria-hidden="true"
                              class="w-3 h-3"
                            >
                              <path d="M3 4.5h10M6 4.5V3.25a.75.75 0 0 1 .75-.75h2.5a.75.75 0 0 1 .75.75V4.5M4.5 4.5l.6 8a1 1 0 0 0 1 .95h3.8a1 1 0 0 0 1-.95l.6-8" />
                            </svg>
                          </button>
                        {/if}
                      </div>
                    {/if}
                  </div>

                  {#if confirmDeleteSectionId === section.id}
                    <div
                      role="alert"
                      class="rounded-lg bg-[var(--warning-soft)] border border-[var(--warning-border)] p-2.5 text-xs text-[var(--warning-ink)] space-y-2"
                    >
                      <p class="leading-relaxed">
                        Delete "{section.name}"? Its {section.entries.length} {section.entries.length === 1 ? "entry" : "entries"} will move to All-Day.
                      </p>
                      <div class="flex items-center justify-end gap-1.5">
                        <button
                          type="button"
                          onclick={() => (confirmDeleteSectionId = null)}
                          class="tp-btn tp-btn-ghost h-7 px-2 text-xs"
                        >
                          Cancel
                        </button>
                        <button
                          type="button"
                          disabled={busyAction !== null}
                          onclick={() => void handleDeleteSection(section.id)}
                          class="tp-btn tp-btn-danger-solid h-7 px-2.5 text-xs"
                        >
                          Move & Delete
                        </button>
                      </div>
                    </div>
                  {/if}

                  {#if section.entries.length > 0}
                    <ul class="space-y-2">
                      {#each section.entries as entry, entryIndex (entry.id)}
                        {@render entryItem(entry, entryIndex, section)}
                      {/each}
                    </ul>
                  {:else if addingEntrySectionId !== section.id}
                    <div class="rounded-lg border border-dashed border-[var(--border-subtle)] px-2.5 py-3 text-center">
                      <p class="text-[11px] text-[var(--ink-muted)]">
                        Drop Cards here
                      </p>
                    </div>
                  {/if}

                  {#if addingEntrySectionId === section.id}
                    {@render addEntryForm(section)}
                  {/if}
                </section>
              {/each}
            {/if}

            {#if addingSectionDayId === day.id}
              <div class="rounded-lg border border-dashed border-[var(--border-strong)] bg-[var(--surface-elevated)] p-2.5 space-y-2.5">
                {#if availableQuickPicks.length > 0}
                  <div class="flex flex-wrap gap-1.5">
                    {#each availableQuickPicks as chip (chip)}
                      <button
                        type="button"
                        disabled={busyAction !== null}
                        onclick={() => void handleCreateSection(day.id, chip)}
                        class="inline-flex items-center gap-1 h-7 px-2.5 rounded-full text-xs font-medium bg-[var(--surface-panel)] border border-[var(--border-default)] text-[var(--ink-secondary)] hover:border-[var(--accent-border)] hover:text-[var(--accent-ink)] hover:bg-[var(--accent-soft)] disabled:opacity-50 transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer"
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
                          <path d="M8 3.5v9M3.5 8h9" />
                        </svg>
                        <span>{chip}</span>
                      </button>
                    {/each}
                  </div>
                {/if}

                <form
                  onsubmit={(e) => {
                    e.preventDefault();
                    void handleCreateSection(day.id, newSectionName);
                  }}
                  class="space-y-2"
                >
                  <input
                    use:autofocus
                    type="text"
                    aria-label="New section name"
                    aria-invalid={formError ? "true" : undefined}
                    bind:value={newSectionName}
                    oninput={() => (formError = null)}
                    placeholder="Custom Section name…"
                    class="tp-input px-2.5 py-1.5 text-xs"
                  />
                  {#if formError}
                    <p role="alert" class="text-xs text-[var(--danger-ink)]">{formError}</p>
                  {/if}
                  <div class="flex items-center justify-end gap-1.5">
                    <button
                      type="button"
                      onclick={() => closeInlineEditors()}
                      class="tp-btn tp-btn-ghost h-7 px-2.5 text-xs"
                    >
                      Cancel
                    </button>
                    <button
                      type="submit"
                      disabled={busyAction !== null}
                      class="tp-btn tp-btn-primary h-7 px-2.5 text-xs"
                    >
                      {busyAction === `create-section:${day.id}` ? "Adding…" : "Add Section"}
                    </button>
                  </div>
                </form>
              </div>
            {/if}
          </div>
        </section>
      {/each}

      <!-- Trailing + Add Day column -->
      <button
        type="button"
        disabled={busyAction !== null || !trip}
        onclick={() => void handleAddDay()}
        class="w-[200px] shrink-0 self-start min-h-[112px] rounded-xl border border-dashed border-[var(--border-strong)] bg-[var(--surface-panel)]/50 hover:bg-[var(--accent-soft)]/50 hover:border-[var(--accent-border)] text-[var(--ink-secondary)] hover:text-[var(--accent-ink)] disabled:opacity-50 flex flex-col items-center justify-center gap-1.5 px-4 py-6 text-xs font-medium transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          aria-hidden="true"
          class="w-4 h-4"
        >
          <path d="M8 3.25v9.5M3.25 8h9.5" />
        </svg>
        <span>{busyAction === "add-day" ? "Adding Day…" : "+ Add Day"}</span>
      </button>
    </div>
  </div>
</div>

{#if activePickerLeg && legPickerPosition}
  <div
    bind:this={legPickerEl}
    role="dialog"
    aria-label="Travel mode for leg"
    data-testid="travel-leg-popover"
    class="fixed z-40 w-[204px] rounded-xl border border-[var(--border-subtle)] bg-[var(--surface-elevated)] p-1.5 shadow-[var(--shadow-popover)] space-y-0.5"
    style="top: {legPickerPosition.top}px; left: {legPickerPosition.left}px;"
  >
    <div class="px-2 py-1 text-[11px] font-medium text-[var(--ink-muted)] truncate">
      {activePickerLeg.fromTitle} → {activePickerLeg.toTitle}
    </div>
    {#each TRAVEL_MODES as mode (mode)}
      {@const isCurrent = activePickerLeg.travelMode === mode}
      <button
        type="button"
        disabled={updatingLegEntryId !== null}
        onclick={() => void handleSelectLegMode(activePickerLeg.toEntryId, mode)}
        class="w-full flex items-center justify-between gap-2 px-2 py-1.5 rounded-lg text-xs font-medium transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer disabled:opacity-50 {isCurrent
          ? 'bg-[var(--accent-soft)] text-[var(--accent-ink)]'
          : 'text-[var(--ink-primary)] hover:bg-[var(--surface-hover)]'}"
      >
        <span class="inline-flex items-center gap-2">
          <TravelModeIcon kind={mode} size={13} class="shrink-0" />
          <span>{TRAVEL_MODE_LABELS[mode]}</span>
        </span>
        {#if isCurrent}
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.75"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-3.5 h-3.5 shrink-0"
          >
            <path d="M3.5 8.5l3 3 6-6.5" />
          </svg>
        {/if}
      </button>
    {/each}
    {#if activePickerLeg.isModeOverride}
      <div class="border-t border-[var(--border-subtle)] my-1 pt-1">
        <button
          type="button"
          disabled={updatingLegEntryId !== null}
          onclick={() => void handleSelectLegMode(activePickerLeg.toEntryId, null)}
          class="w-full text-left px-2 py-1.5 rounded-lg text-xs text-[var(--ink-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--ink-primary)] transition-colors duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none cursor-pointer disabled:opacity-50"
        >
          Use trip default ({TRAVEL_MODE_LABELS[defaultTravelMode]})
        </button>
      </div>
    {/if}
  </div>
{/if}

<style>
  :global(.tp-leg-pulse) {
    animation: tp-pulse-subtle 1.6s ease-in-out infinite;
  }
</style>
