<script lang="ts">
  import { tick } from "svelte";
  import type { Card, Location, UpdateCardInput } from "../domain/types";
  import {
    DEFAULT_TRIP_CURRENCY,
    formatMinorAmount,
    formatMinorToInputValue,
    formatPriceRange,
    getCurrencySymbol,
    parseMajorAmountToMinor,
  } from "../domain/budget";
  import { getCategoryColorStyle } from "../domain/categories";
  import {
    SAME_SPOT_THRESHOLD_METERS,
    TRAVEL_MODE_LABELS,
    formatRouteLabel,
    haversineMeters,
  } from "../domain/location";
  import { formatDayTabLabel } from "../domain/scheduleFormat";
  import { useVault } from "../state/vaultContext";
  import { useCanvas } from "../canvas/canvasContext";
  import LocationPopover from "./LocationPopover.svelte";
  import LocationSearchInput from "./LocationSearchInput.svelte";
  import TravelModeIcon from "./TravelModeIcon.svelte";

  let { card, nested = false }: { card: Card; nested?: boolean } = $props();
  const vault = useVault();
  const canvas = useCanvas();
  let selected = $derived(canvas.selectedCardId === card.id);
  let editing = $derived(canvas.editingCardId === card.id);
  let editTitle = $state("");
  let editNotes = $state("");
  let editSourceUrl = $state("");
  let editCategoryId = $state("");
  let editPriceMin = $state("");
  let editPriceMax = $state("");
  let editLocation = $state<Location | null>(null);
  let editError = $state<string | null>(null);
  let savingEdit = $state(false);
  let days = $derived(vault.scheduleDays);
  let hasScheduleSections = $derived(days.some((d) => d.sections.length > 0));
  let tripStartDate = $derived(vault.activeTrip?.startDate ?? null);
  let tripCurrency = $derived(vault.activeTrip?.currency ?? DEFAULT_TRIP_CURRENCY);
  let currencyPrefix = $derived(getCurrencySymbol(tripCurrency).trim());
  let schedulePopoverCardId = $derived(canvas.schedulePopoverCardId);
  let schedulePopoverOpen = $derived(schedulePopoverCardId === card.id);
  let categoryPopoverOpen = $derived(canvas.categoryPopoverCardId === card.id);
  let pricePopoverOpen = $state(false);
  let locationPopoverOpen = $state(false);
  let priceMinDraft = $state("");
  let priceMaxDraft = $state("");
  let pricePopoverError = $state<string | null>(null);
  let priceSubmitting = $state(false);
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
  let categoryPopoverPos = $state({ top: 0, left: 0, width: 224 });
  let priceTriggerEl = $state<HTMLButtonElement | null>(null);
  let locationTriggerEl = $state<HTMLButtonElement | null>(null);
  let pricePopoverEl = $state<HTMLDivElement | null>(null);
  let priceMinInputEl = $state<HTMLInputElement | null>(null);
  let pricePopoverPos = $state({ top: 0, left: 0, width: 268 });

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  function updateCategoryPopoverPosition() {
    if (typeof window === "undefined") return;
    const width = 224;
    const maxHeight = 280;
    const margin = 12;
    const rect = categoryTriggerEl?.getBoundingClientRect();
    if (!rect || (rect.width === 0 && rect.height === 0)) {
      categoryPopoverPos = { top: 80, left: 80, width };
      return;
    }
    const left = Math.max(
      margin,
      Math.min(rect.left, window.innerWidth - width - margin)
    );
    const fitsBelow = rect.bottom + 6 + maxHeight <= window.innerHeight - margin;
    const top = fitsBelow
      ? rect.bottom + 6
      : Math.max(margin, rect.top - maxHeight - 6);
    categoryPopoverPos = {
      top: Math.round(top),
      left: Math.round(left),
      width,
    };
  }

  function updatePricePopoverPosition() {
    if (typeof window === "undefined") return;
    const width = 268;
    const maxHeight = 232;
    const margin = 12;
    const rect = priceTriggerEl?.getBoundingClientRect();
    if (!rect || (rect.width === 0 && rect.height === 0)) {
      pricePopoverPos = { top: 80, left: 80, width };
      return;
    }
    const left = Math.max(
      margin,
      Math.min(rect.left, window.innerWidth - width - margin)
    );
    const fitsBelow = rect.bottom + 6 + maxHeight <= window.innerHeight - margin;
    const top = fitsBelow
      ? rect.bottom + 6
      : Math.max(margin, rect.top - maxHeight - 6);
    pricePopoverPos = {
      top: Math.round(top),
      left: Math.round(left),
      width,
    };
  }

  let hasPrice = $derived(
    card.priceMinMinor !== null &&
      card.priceMinMinor !== undefined &&
      card.priceMaxMinor !== null &&
      card.priceMaxMinor !== undefined
  );
  let isFreePrice = $derived(
    hasPrice && card.priceMinMinor === 0 && card.priceMaxMinor === 0
  );
  let formattedPrice = $derived(
    hasPrice
      ? formatPriceRange(card.priceMinMinor!, card.priceMaxMinor!, tripCurrency)
      : null
  );
  let priceAriaLabel = $derived.by(() => {
    if (!hasPrice) return "+ Price";
    if (isFreePrice) return "Price: Free";
    if (card.priceMinMinor === card.priceMaxMinor) {
      return `Price: ${formatMinorAmount(card.priceMinMinor!, tripCurrency)}`;
    }
    return `Price: ${formatMinorAmount(card.priceMinMinor!, tripCurrency)} to ${formatMinorAmount(card.priceMaxMinor!, tripCurrency)}`;
  });

  type ParsedPriceDraft =
    | { ok: true; priceMinMinor: number | null; priceMaxMinor: number | null }
    | { ok: false; error: string };

  function parsePriceDrafts(minRaw: string, maxRaw: string): ParsedPriceDraft {
    const minTrim = minRaw.trim();
    const maxTrim = maxRaw.trim();
    if (!minTrim && !maxTrim) {
      return { ok: true, priceMinMinor: null, priceMaxMinor: null };
    }
    if (!minTrim && maxTrim) {
      return {
        ok: false,
        error: "Enter a minimum price or leave both fields blank.",
      };
    }
    const parsedMin = parseMajorAmountToMinor(minTrim);
    if (!parsedMin.ok) {
      return { ok: false, error: parsedMin.error };
    }
    if (!maxTrim) {
      return {
        ok: true,
        priceMinMinor: parsedMin.value,
        priceMaxMinor: parsedMin.value,
      };
    }
    const parsedMax = parseMajorAmountToMinor(maxTrim);
    if (!parsedMax.ok) {
      return { ok: false, error: parsedMax.error };
    }
    if (parsedMax.value < parsedMin.value) {
      return {
        ok: false,
        error: "Max price must be greater than or equal to min price.",
      };
    }
    return {
      ok: true,
      priceMinMinor: parsedMin.value,
      priceMaxMinor: parsedMax.value,
    };
  }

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

  let chromeRevealClass = $derived(
    selected ||
      schedulePopoverOpen ||
      categoryPopoverOpen ||
      pricePopoverOpen ||
      locationPopoverOpen
      ? "opacity-100"
      : "opacity-0 group-hover/card:opacity-100 group-focus-within/card:opacity-100"
  );

  let anchorCard = $derived(
    canvas.selectedCardId
      ? vault.cards.find((candidate) => candidate.id === canvas.selectedCardId) ?? null
      : null,
  );

  let isAnchorCard = $derived(selected && Boolean(card.location));

  let relativeDistance = $derived.by(() => {
    if (selected || !card.location || !anchorCard?.location) return null;
    const origin = anchorCard.location;
    const dest = card.location;
    const mode = vault.defaultTravelMode;
    const unit = vault.distanceUnit;
    const anchorName = anchorCard.title?.trim() || origin.name;
    const straightMeters = haversineMeters(
      origin.latitude,
      origin.longitude,
      dest.latitude,
      dest.longitude,
    );

    if (straightMeters < SAME_SPOT_THRESHOLD_METERS) {
      return {
        kind: "same_spot" as const,
        label: "Same spot",
        ariaLabel: `Same spot as ${anchorName}`,
        tooltip: `Same spot as ${anchorName}`,
        resolving: false,
      };
    }

    const cached = vault.getRouteEstimate(origin, dest, mode);
    if (cached?.source === "same_spot") {
      return {
        kind: "same_spot" as const,
        label: "Same spot",
        ariaLabel: `Same spot as ${anchorName}`,
        tooltip: `Same spot as ${anchorName}`,
        resolving: false,
      };
    }

    if (
      cached &&
      (cached.source === "cache" || cached.source === "mapkit") &&
      cached.durationSeconds !== null
    ) {
      const label = formatRouteLabel(
        cached.distanceMeters,
        cached.durationSeconds,
        unit,
        false,
        false,
      );
      return {
        kind: "routed" as const,
        label,
        ariaLabel: `${TRAVEL_MODE_LABELS[mode]}: ${label} from ${anchorName}`,
        tooltip: `${TRAVEL_MODE_LABELS[mode]} from ${anchorName}`,
        resolving: false,
      };
    }

    const label = formatRouteLabel(
      Math.round(straightMeters),
      null,
      unit,
      true,
      false,
    );
    const resolving = vault.isRouteResolving(origin, dest, mode);
    return {
      kind: "estimate" as const,
      label,
      ariaLabel: `${TRAVEL_MODE_LABELS[mode]} straight-line estimate: ${label} from ${anchorName}`,
      tooltip: "Straight-line estimate — route loading or unavailable",
      resolving,
    };
  });

  function locationsEqual(
    a: Location | null | undefined,
    b: Location | null | undefined,
  ): boolean {
    const normA = a ?? null;
    const normB = b ?? null;
    if (normA === null && normB === null) return true;
    if (normA === null || normB === null) return false;
    return (
      normA.name === normB.name &&
      (normA.address ?? null) === (normB.address ?? null) &&
      normA.latitude === normB.latitude &&
      normA.longitude === normB.longitude
    );
  }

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
    // Track camera pan/zoom so the viewport-fixed popover stays anchored to the trigger
    void canvas.panX;
    void canvas.panY;
    void canvas.zoom;
    updateCategoryPopoverPosition();
    queueMicrotask(() => {
      if (categoryPopoverEl?.isConnected) {
        categoryPopoverEl.focus();
      }
    });
    const handleOutsidePointerDown = (e: PointerEvent) => {
      if (e.button === 1 || canvas.spacePanActive) return;
      if (
        e.target instanceof Node &&
        !categoryPopoverEl?.contains(e.target) &&
        !categoryTriggerEl?.contains(e.target)
      ) {
        closeCategoryPopover(false);
      }
    };
    const handleWindowKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopImmediatePropagation();
      closeCategoryPopover(true);
    };
    const handleReposition = () => updateCategoryPopoverPosition();
    window.addEventListener("pointerdown", handleOutsidePointerDown);
    window.addEventListener("keydown", handleWindowKeyDown, true);
    window.addEventListener("resize", handleReposition);
    window.addEventListener("scroll", handleReposition, true);
    return () => {
      window.removeEventListener("pointerdown", handleOutsidePointerDown);
      window.removeEventListener("keydown", handleWindowKeyDown, true);
      window.removeEventListener("resize", handleReposition);
      window.removeEventListener("scroll", handleReposition, true);
    };
  });

  $effect(() => {
    const competingOpen =
      canvas.editingCardId !== null ||
      canvas.editingGroupId !== null ||
      canvas.schedulePopoverCardId !== null ||
      canvas.categoryPopoverCardId !== null;
    if (competingOpen && pricePopoverOpen) {
      pricePopoverOpen = false;
      pricePopoverError = null;
      vault.setInlineEditing(`card-price-${card.id}`, false);
    }
    if (competingOpen && locationPopoverOpen) {
      locationPopoverOpen = false;
    }
  });

  $effect(() => {
    const scope = `card-price-${card.id}`;
    return () => {
      vault.setInlineEditing(scope, false);
    };
  });

  $effect(() => {
    if (!pricePopoverOpen) return;
    void canvas.panX;
    void canvas.panY;
    void canvas.zoom;
    updatePricePopoverPosition();
    queueMicrotask(() => {
      if (priceMinInputEl?.isConnected) {
        priceMinInputEl.focus();
        priceMinInputEl.select();
      }
    });
    const handleOutsidePointerDown = (e: PointerEvent) => {
      if (e.button === 1 || canvas.spacePanActive) return;
      if (
        e.target instanceof Node &&
        !pricePopoverEl?.contains(e.target) &&
        !priceTriggerEl?.contains(e.target)
      ) {
        closePricePopover(false);
      }
    };
    const handleWindowKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopImmediatePropagation();
      closePricePopover(true);
    };
    const handleReposition = () => updatePricePopoverPosition();
    window.addEventListener("pointerdown", handleOutsidePointerDown);
    window.addEventListener("keydown", handleWindowKeyDown, true);
    window.addEventListener("resize", handleReposition);
    window.addEventListener("scroll", handleReposition, true);
    return () => {
      window.removeEventListener("pointerdown", handleOutsidePointerDown);
      window.removeEventListener("keydown", handleWindowKeyDown, true);
      window.removeEventListener("resize", handleReposition);
      window.removeEventListener("scroll", handleReposition, true);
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
    if (
      target.priceMinMinor !== null &&
      target.priceMinMinor !== undefined &&
      target.priceMaxMinor !== null &&
      target.priceMaxMinor !== undefined
    ) {
      editPriceMin = formatMinorToInputValue(target.priceMinMinor);
      editPriceMax =
        target.priceMaxMinor !== target.priceMinMinor
          ? formatMinorToInputValue(target.priceMaxMinor)
          : "";
    } else {
      editPriceMin = "";
      editPriceMax = "";
    }
    editLocation = target.location ? { ...target.location } : null;
    editError = null;
    canvas.editCard(target);
  };

  const onSaveEdit = async (event: SubmitEvent) => {
    event.preventDefault();
    if (savingEdit) return;
    const parsedPrice = parsePriceDrafts(editPriceMin, editPriceMax);
    if (!parsedPrice.ok) {
      editError = parsedPrice.error;
      return;
    }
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
      const prevMin = card.priceMinMinor ?? null;
      const prevMax = card.priceMaxMinor ?? null;
      if (
        parsedPrice.priceMinMinor !== prevMin ||
        parsedPrice.priceMaxMinor !== prevMax
      ) {
        payload.priceMinMinor = parsedPrice.priceMinMinor;
        payload.priceMaxMinor = parsedPrice.priceMaxMinor;
      }
      if (!locationsEqual(editLocation, card.location)) {
        payload.location = editLocation
          ? {
              name: editLocation.name,
              address: editLocation.address ?? null,
              latitude: editLocation.latitude,
              longitude: editLocation.longitude,
            }
          : null;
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
      closeCategoryPopover(false);
      return;
    }
    categoryPopoverError = null;
    updateCategoryPopoverPosition();
    canvas.openCategoryPopover(cardId);
  };
  const closeCategoryPopover = (restoreFocus = false) => {
    canvas.closeCategoryPopover();
    if (restoreFocus) {
      void tick().then(() => {
        if (categoryTriggerEl?.isConnected) {
          categoryTriggerEl.focus();
        }
      });
    }
  };

  const onSelectCategory = async (categoryId: string | null) => {
    if (categorySubmitting) return;
    if (categoryId === card.categoryId) {
      closeCategoryPopover(true);
      return;
    }
    categorySubmitting = true;
    categoryPopoverError = null;
    try {
      await vault.setCardCategory(card.id, categoryId);
      closeCategoryPopover(true);
    } catch (error) {
      categoryPopoverError = error instanceof Error ? error.message : String(error);
    } finally {
      categorySubmitting = false;
    }
  };

  const onOpenPricePopover = () => {
    if (pricePopoverOpen) {
      closePricePopover(false);
      return;
    }
    locationPopoverOpen = false;
    canvas.closeCategoryPopover();
    canvas.closeSchedulePopover();
    canvas.closeCardEditor();
    canvas.closeGroupEditor();
    if (hasPrice) {
      priceMinDraft = formatMinorToInputValue(card.priceMinMinor!);
      priceMaxDraft =
        card.priceMaxMinor !== card.priceMinMinor
          ? formatMinorToInputValue(card.priceMaxMinor!)
          : "";
    } else {
      priceMinDraft = "";
      priceMaxDraft = "";
    }
    pricePopoverError = null;
    updatePricePopoverPosition();
    pricePopoverOpen = true;
    vault.setInlineEditing(`card-price-${card.id}`, true);
  };

  const closePricePopover = (restoreFocus = false) => {
    pricePopoverOpen = false;
    pricePopoverError = null;
    vault.setInlineEditing(`card-price-${card.id}`, false);
    if (restoreFocus) {
      void tick().then(() => {
        if (priceTriggerEl?.isConnected) {
          priceTriggerEl.focus();
        }
      });
    }
  };

  const onOpenLocationPopover = () => {
    if (locationPopoverOpen) {
      closeLocationPopover(false);
      return;
    }
    if (pricePopoverOpen) {
      closePricePopover(false);
    }
    canvas.closeCategoryPopover();
    canvas.closeSchedulePopover();
    canvas.closeCardEditor();
    canvas.closeGroupEditor();
    locationPopoverOpen = true;
  };

  const closeLocationPopover = (restoreFocus = false) => {
    locationPopoverOpen = false;
    if (restoreFocus) {
      void tick().then(() => {
        if (locationTriggerEl?.isConnected) {
          locationTriggerEl.focus();
        }
      });
    }
  };

  const onSubmitPricePopover = async (event: SubmitEvent) => {
    event.preventDefault();
    if (priceSubmitting) return;
    const parsed = parsePriceDrafts(priceMinDraft, priceMaxDraft);
    if (!parsed.ok) {
      pricePopoverError = parsed.error;
      return;
    }
    priceSubmitting = true;
    pricePopoverError = null;
    try {
      await vault.updateCardPrice({
        cardId: card.id,
        priceMinMinor: parsed.priceMinMinor,
        priceMaxMinor: parsed.priceMaxMinor,
      });
      closePricePopover(true);
    } catch (error) {
      pricePopoverError = error instanceof Error ? error.message : String(error);
    } finally {
      priceSubmitting = false;
    }
  };

  const onSetFreePrice = async () => {
    if (priceSubmitting) return;
    priceSubmitting = true;
    pricePopoverError = null;
    try {
      await vault.updateCardPrice({
        cardId: card.id,
        priceMinMinor: 0,
        priceMaxMinor: 0,
      });
      closePricePopover(true);
    } catch (error) {
      pricePopoverError = error instanceof Error ? error.message : String(error);
    } finally {
      priceSubmitting = false;
    }
  };

  const onClearPrice = async () => {
    if (priceSubmitting) return;
    priceSubmitting = true;
    pricePopoverError = null;
    try {
      await vault.updateCardPrice({
        cardId: card.id,
        priceMinMinor: null,
        priceMaxMinor: null,
      });
      closePricePopover(true);
    } catch (error) {
      pricePopoverError = error instanceof Error ? error.message : String(error);
    } finally {
      priceSubmitting = false;
    }
  };

  function handlePricePopoverKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      e.preventDefault();
      closePricePopover(true);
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

  function handleCategoryPopoverKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      e.preventDefault();
      closeCategoryPopover(true);
      return;
    }
    if (
      e.key === "Backspace" ||
      e.key === "Delete" ||
      e.code === "Space" ||
      e.key === " "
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
    : 'cursor-grab active:cursor-grabbing'} {editing || schedulePopoverOpen || categoryPopoverOpen || pricePopoverOpen || locationPopoverOpen
    ? 'z-30'
    : isDragging
      ? 'z-40'
      : selected
        ? 'z-20'
        : 'z-0 hover:z-10'} {isSpotlightDimmed && !selected && !editing && !categoryPopoverOpen && !schedulePopoverOpen && !pricePopoverOpen && !locationPopoverOpen && !isDragging
    ? 'opacity-25 hover:opacity-80'
    : ''} {isDragging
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
      <div>
        <div class="flex items-center justify-between mb-1">
          <span class="block text-[11px] font-medium text-stone-600">
            Price ({tripCurrency})
          </span>
          {#if editPriceMin.trim() !== "" || editPriceMax.trim() !== ""}
            <button
              type="button"
              onclick={() => {
                editPriceMin = "";
                editPriceMax = "";
                if (editError) editError = null;
              }}
              class="text-[11px] font-medium text-[var(--ink-muted,#6b655e)] hover:text-[var(--ink-primary,#1c1917)] rounded-sm {transitionClass} {focusBtnClass}"
            >
              Clear
            </button>
          {/if}
        </div>
        <div class="grid grid-cols-2 gap-1.5">
          <div>
            <label for="card-price-min-{card.id}" class="sr-only">Min price</label>
            <div class="flex items-center rounded-lg border border-stone-300 bg-white focus-within:border-[var(--accent-primary,#0f766e)] focus-within:ring-2 focus-within:ring-[var(--accent-ring,rgba(15,118,110,0.25))]">
              <span aria-hidden="true" class="pl-2 pr-1 text-[11px] font-medium text-stone-500 tabular-nums select-none shrink-0">
                {currencyPrefix}
              </span>
              <input
                id="card-price-min-{card.id}"
                type="text"
                inputmode="decimal"
                value={editPriceMin}
                oninput={(e) => {
                  editPriceMin = (e.currentTarget as HTMLInputElement).value;
                  if (editError) editError = null;
                }}
                placeholder="Min"
                class="w-full min-w-0 pr-2 py-1.5 text-xs text-stone-900 bg-transparent tabular-nums focus:outline-none"
              />
            </div>
          </div>
          <div>
            <label for="card-price-max-{card.id}" class="sr-only">Max price</label>
            <div class="flex items-center rounded-lg border border-stone-300 bg-white focus-within:border-[var(--accent-primary,#0f766e)] focus-within:ring-2 focus-within:ring-[var(--accent-ring,rgba(15,118,110,0.25))]">
              <span aria-hidden="true" class="pl-2 pr-1 text-[11px] font-medium text-stone-500 tabular-nums select-none shrink-0">
                {currencyPrefix}
              </span>
              <input
                id="card-price-max-{card.id}"
                type="text"
                inputmode="decimal"
                value={editPriceMax}
                oninput={(e) => {
                  editPriceMax = (e.currentTarget as HTMLInputElement).value;
                  if (editError) editError = null;
                }}
                placeholder="Max"
                class="w-full min-w-0 pr-2 py-1.5 text-xs text-stone-900 bg-transparent tabular-nums focus:outline-none"
              />
            </div>
          </div>
        </div>
      </div>
      <div>
        <label for="card-location-edit-{card.id}" class="block text-[11px] font-medium text-stone-600 mb-1">
          Location
        </label>
        <LocationSearchInput
          value={editLocation}
          onChange={(next) => {
            editLocation = next;
            if (next && !editTitle.trim()) {
              editTitle = next.name;
            }
            if (editError) editError = null;
          }}
          disabled={savingEdit}
          compact={true}
          inputId="card-location-edit-{card.id}"
        />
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
      {#if isAnchorCard}
        <div class="mb-1.5 flex items-center gap-1.5 {!card.title && !card.imagePath ? 'pr-12' : ''}">
          <span
            data-testid="card-origin-tag"
            class="inline-flex items-center gap-1 h-5 px-2 rounded-full border text-[11px] font-semibold leading-none bg-[var(--accent-soft,#e6f4f1)] border-[var(--accent-border,#99d5cb)] text-[var(--accent-ink,#115e59)]"
          >
            <TravelModeIcon kind="pin" size={11} class="shrink-0" />
            <span>Origin</span>
          </span>
        </div>
      {:else if relativeDistance}
        <div class="mb-1.5 flex items-center gap-1.5 {!card.title && !card.imagePath ? 'pr-12' : ''}">
          <span
            data-testid="card-distance-badge"
            data-distance-kind={relativeDistance.kind}
            aria-label={relativeDistance.ariaLabel}
            title={relativeDistance.tooltip}
            class="inline-flex items-center gap-1 h-5 px-2 rounded-full border text-[11px] font-medium leading-none tabular-nums {transitionClass} {relativeDistance.kind === 'routed'
              ? 'bg-[var(--accent-soft,#e6f4f1)] border-[var(--accent-border,#99d5cb)] text-[var(--accent-ink,#115e59)]'
              : relativeDistance.kind === 'same_spot'
                ? 'bg-[var(--surface-hover,#efece4)] border-[var(--border-default,#d6d0c5)] text-[var(--ink-secondary,#524d47)]'
                : 'bg-[var(--surface-elevated,#ffffff)]/95 border-dashed border-[var(--border-strong,#bdb5a7)] text-[var(--ink-secondary,#524d47)]'}"
          >
            {#if relativeDistance.kind === "same_spot"}
              <TravelModeIcon kind="pin" size={11} class="shrink-0" />
            {:else}
              <span
                class="inline-flex shrink-0 {relativeDistance.resolving
                  ? 'motion-safe:animate-[tp-pulse-subtle_1.4s_ease-in-out_infinite]'
                  : ''}"
              >
                <TravelModeIcon kind={vault.defaultTravelMode} size={12} />
              </span>
            {/if}
            <span>{relativeDistance.label}</span>
          </span>
        </div>
      {/if}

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

      {#if (cardCategory && cardCategoryStyle) || (hasPrice && formattedPrice) || card.location}
        <div class="flex items-center flex-wrap gap-1.5 {card.title ? 'mt-1.5' : !card.imagePath ? 'pr-16 mb-1.5' : 'mb-1.5'}">
          {#if cardCategory && cardCategoryStyle}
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
          {/if}
          {#if hasPrice && formattedPrice}
            <button
              bind:this={priceTriggerEl}
              type="button"
              aria-label={priceAriaLabel}
              aria-expanded={pricePopoverOpen}
              aria-haspopup="dialog"
              title="Edit price"
              onclick={(e) => {
                e.stopPropagation();
                onOpenPricePopover();
              }}
              class="inline-flex items-center h-5 px-2 max-w-full rounded-full border text-[11px] font-medium leading-none tabular-nums {isFreePrice
                ? 'bg-[var(--surface-sidebar,#f7f5f0)] border-[var(--border-subtle,#e7e3da)] text-[var(--ink-secondary,#524d47)] hover:bg-[var(--surface-hover,#efece4)] hover:border-[var(--border-default,#d6d0c5)]'
                : 'bg-[var(--surface-hover,#efece4)] border-[var(--border-default,#d6d0c5)] text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-active,#e8e4da)] hover:border-[var(--border-strong,#bdb5a7)]'} {transitionClass} {focusBtnClass}"
            >
              <span class="truncate">{formattedPrice}</span>
            </button>
          {/if}
          {#if card.location}
            <button
              bind:this={locationTriggerEl}
              type="button"
              aria-label={`Location: ${card.location.name}`}
              aria-expanded={locationPopoverOpen}
              aria-haspopup="dialog"
              title={card.location.address ? `${card.location.name} — ${card.location.address}` : card.location.name}
              onclick={(e) => {
                e.stopPropagation();
                onOpenLocationPopover();
              }}
              class="inline-flex items-center gap-1 h-5 px-2 max-w-full rounded-full border text-[11px] font-medium leading-none bg-[var(--surface-hover,#efece4)] border-[var(--border-default,#d6d0c5)] text-[var(--ink-secondary,#524d47)] hover:text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-active,#e8e4da)] hover:border-[var(--border-strong,#bdb5a7)] {transitionClass} {focusBtnClass}"
            >
              <TravelModeIcon kind="pin" size={12} class="shrink-0" />
              <span class="truncate">{card.location.name}</span>
            </button>
          {/if}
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

      {#if !card.imagePath && !card.title && !card.notes && !card.sourceUrl && !card.location}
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
              class="inline-flex items-center gap-1 px-2 py-0.5 text-[11px] font-semibold rounded-full bg-[var(--accent-soft,#e6f4f1)] text-[var(--accent-ink,#115e59)] border border-[var(--accent-border,#99d5cb)] hover:bg-[var(--accent-soft,#e6f4f1)]/80 tabular-nums {transitionClass} {focusBtnClass}"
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

          {#if !hasPrice}
            <button
              bind:this={priceTriggerEl}
              type="button"
              aria-label="+ Price"
              aria-expanded={pricePopoverOpen}
              aria-haspopup="dialog"
              onclick={(e) => {
                e.stopPropagation();
                onOpenPricePopover();
              }}
              class="inline-flex items-center gap-1 h-5 px-1.5 rounded-full text-[11px] font-medium text-[var(--ink-muted,#6b655e)] hover:text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece4)] {transitionClass} {chromeRevealClass} {focusBtnClass}"
            >
              <svg viewBox="0 0 12 12" class="w-2.5 h-2.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
                <path d="M6 2.5v7M2.5 6h7" />
              </svg>
              <span>Price</span>
            </button>
          {/if}

          {#if !card.location}
            <button
              bind:this={locationTriggerEl}
              type="button"
              aria-label="+ Location"
              aria-expanded={locationPopoverOpen}
              aria-haspopup="dialog"
              onclick={(e) => {
                e.stopPropagation();
                onOpenLocationPopover();
              }}
              class="inline-flex items-center gap-1 h-5 px-1.5 rounded-full text-[11px] font-medium text-[var(--ink-muted,#6b655e)] hover:text-[var(--ink-primary,#1c1917)] hover:bg-[var(--surface-hover,#efece4)] {transitionClass} {chromeRevealClass} {focusBtnClass}"
            >
              <svg viewBox="0 0 12 12" class="w-2.5 h-2.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
                <path d="M6 2.5v7M2.5 6h7" />
              </svg>
              <span>Location</span>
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
        use:portal
        bind:this={categoryPopoverEl}
        role="dialog"
        aria-label="Choose category"
        tabindex="-1"
        onkeydown={handleCategoryPopoverKeyDown}
        onpointerdown={(e) => {
          if (e.button === 1 || (canvas.spacePanActive && e.button === 0)) return;
          e.stopPropagation();
        }}
        style="top: {categoryPopoverPos.top}px; left: {categoryPopoverPos.left}px; width: {categoryPopoverPos.width}px;"
        class="fixed z-50 p-1.5 rounded-xl bg-[var(--surface-card,#ffffff)] border border-[var(--border-hairline,rgba(28,25,23,0.12))] shadow-[var(--shadow-popover,0_12px_32px_rgba(28,25,23,0.14),0_2px_6px_rgba(28,25,23,0.06))] cursor-default focus:outline-none"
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

    {#if pricePopoverOpen}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div
        use:portal
        bind:this={pricePopoverEl}
        role="dialog"
        aria-label="Edit price"
        tabindex="-1"
        onkeydown={handlePricePopoverKeyDown}
        onpointerdown={(e) => {
          if (e.button === 1 || (canvas.spacePanActive && e.button === 0)) return;
          e.stopPropagation();
        }}
        style="top: {pricePopoverPos.top}px; left: {pricePopoverPos.left}px; width: {pricePopoverPos.width}px;"
        class="fixed z-50 p-3 rounded-xl bg-[var(--surface-card,#ffffff)] border border-[var(--border-hairline,rgba(28,25,23,0.12))] shadow-[var(--shadow-popover,0_12px_32px_rgba(28,25,23,0.14),0_2px_6px_rgba(28,25,23,0.06))] cursor-default focus:outline-none"
      >
        <form onsubmit={onSubmitPricePopover} class="space-y-2.5">
        {#if pricePopoverError}
          <p role="alert" class="text-xs text-[var(--danger-ink,#991b1b)] bg-[var(--danger-soft,#fef2f2)] border border-[var(--danger-border,#fecaca)] rounded-md px-2 py-1.5">
            {pricePopoverError}
          </p>
        {/if}

        <div class="grid grid-cols-2 gap-2">
          <div>
            <label for="quick-price-min-{card.id}" class="block text-[11px] font-medium text-[var(--ink-secondary,#524d47)] mb-1">
              Min
            </label>
            <div class="flex items-center rounded-lg border border-[var(--border-default,#d6d0c5)] bg-white focus-within:border-[var(--accent-primary,#0f766e)] focus-within:ring-2 focus-within:ring-[var(--accent-ring,rgba(15,118,110,0.25))]">
              <span aria-hidden="true" class="pl-2 pr-1 text-[11px] font-medium text-[var(--ink-muted,#6b655e)] tabular-nums select-none shrink-0">
                {currencyPrefix}
              </span>
              <input
                bind:this={priceMinInputEl}
                id="quick-price-min-{card.id}"
                type="text"
                inputmode="decimal"
                value={priceMinDraft}
                oninput={(e) => {
                  priceMinDraft = (e.currentTarget as HTMLInputElement).value;
                  if (pricePopoverError) pricePopoverError = null;
                }}
                placeholder="0"
                class="w-full min-w-0 pr-2 py-1.5 text-xs text-[var(--ink-primary,#1c1917)] bg-transparent tabular-nums focus:outline-none"
              />
            </div>
          </div>

          <div>
            <label for="quick-price-max-{card.id}" class="block text-[11px] font-medium text-[var(--ink-secondary,#524d47)] mb-1">
              Max <span class="font-normal text-[var(--ink-muted,#6b655e)]">(optional)</span>
            </label>
            <div class="flex items-center rounded-lg border border-[var(--border-default,#d6d0c5)] bg-white focus-within:border-[var(--accent-primary,#0f766e)] focus-within:ring-2 focus-within:ring-[var(--accent-ring,rgba(15,118,110,0.25))]">
              <span aria-hidden="true" class="pl-2 pr-1 text-[11px] font-medium text-[var(--ink-muted,#6b655e)] tabular-nums select-none shrink-0">
                {currencyPrefix}
              </span>
              <input
                id="quick-price-max-{card.id}"
                type="text"
                inputmode="decimal"
                value={priceMaxDraft}
                oninput={(e) => {
                  priceMaxDraft = (e.currentTarget as HTMLInputElement).value;
                  if (pricePopoverError) pricePopoverError = null;
                }}
                placeholder="Same"
                class="w-full min-w-0 pr-2 py-1.5 text-xs text-[var(--ink-primary,#1c1917)] bg-transparent tabular-nums focus:outline-none"
              />
            </div>
          </div>
        </div>

        <div class="flex items-center justify-between gap-1.5 pt-0.5">
          <div class="flex items-center gap-1">
            <button
              type="button"
              disabled={priceSubmitting}
              onclick={(e) => {
                e.stopPropagation();
                void onSetFreePrice();
              }}
              class="px-2 py-1 text-[11px] font-medium rounded-lg border border-[var(--border-default,#d6d0c5)] text-[var(--ink-secondary,#524d47)] bg-[var(--surface-sidebar,#f7f5f0)] hover:bg-[var(--surface-hover,#efece4)] hover:text-[var(--ink-primary,#1c1917)] disabled:opacity-50 {transitionClass} {focusBtnClass}"
            >
              Free
            </button>
            {#if hasPrice}
              <button
                type="button"
                disabled={priceSubmitting}
                onclick={(e) => {
                  e.stopPropagation();
                  void onClearPrice();
                }}
                class="px-2 py-1 text-[11px] font-medium rounded-lg text-[var(--ink-muted,#6b655e)] hover:text-[var(--danger-ink,#991b1b)] hover:bg-[var(--danger-soft,#fef2f2)] disabled:opacity-50 {transitionClass} {focusBtnClass}"
              >
                Clear
              </button>
            {/if}
          </div>

          <div class="flex items-center gap-1.5">
            <button
              type="button"
              disabled={priceSubmitting}
              onclick={(e) => {
                e.stopPropagation();
                closePricePopover(true);
              }}
              class="px-2.5 py-1 text-[11px] font-medium rounded-lg border border-stone-300 text-stone-700 bg-white hover:bg-stone-50 disabled:opacity-50 {transitionClass} {focusBtnClass}"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={priceSubmitting}
              class="px-3 py-1 text-[11px] font-semibold rounded-lg bg-[var(--accent-primary,#0f766e)] text-white hover:bg-[var(--accent-primary-hover,#115e59)] disabled:opacity-60 {transitionClass} {focusBtnClass}"
            >
              {priceSubmitting ? "Saving…" : "Save"}
            </button>
          </div>
        </div>
        </form>
      </div>
    {/if}

    <LocationPopover
      open={locationPopoverOpen}
      cardId={card.id}
      location={card.location ?? null}
      anchorEl={locationTriggerEl}
      onClose={closeLocationPopover}
    />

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

  {#if !editing && !schedulePopoverOpen && !categoryPopoverOpen && !pricePopoverOpen && !locationPopoverOpen}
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
