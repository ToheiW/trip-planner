<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { Card, ScheduleDay, ScheduleEntry, Section } from "../domain/types";
  import { formatDayTabLabel } from "../domain/scheduleFormat";
  import { getCategoryColorStyle } from "../domain/categories";
  import { useVault } from "../state/vaultContext";
  import ScheduleCardsTray from "./ScheduleCardsTray.svelte";

  const QUICK_PICK_SECTIONS = ["Morning", "Afternoon", "Evening"] as const;

  const vault = useVault();

  let trip = $derived(vault.activeTrip);
  let days = $derived(vault.scheduleDays);
  let highlightedEntryId = $derived(vault.highlightedEntryId);
  let categoryMap = $derived(vault.categoryMap);
  let cardById = $derived(new Map(vault.cards.map((c) => [c.id, c])));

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

  let editingEntryId = $state<string | null>(null);
  let editingEntryIsLinked = $state(false);
  let editEntryTitle = $state("");
  let editEntryNotes = $state("");

  let expandedNoteIds = $state<Record<string, boolean>>({});
  let failedImagePaths = $state<Record<string, boolean>>({});

  // Drag & drop state
  let draggedTrayCardId = $state<string | null>(null);
  let draggedEntryId = $state<string | null>(null);
  let draggedDayId = $state<string | null>(null);
  let dropTargetSectionId = $state<string | null>(null);
  let dropTargetEntryId = $state<string | null>(null);
  let dropTargetDayId = $state<string | null>(null);

  // Export Itinerary popover state
  let showExportDialog = $state(false);
  let includeBackupIdeas = $state(false);
  let exportingFormat = $state<"html" | "pdf" | null>(null);
  let exportError = $state<string | null>(null);
  let exportSuccessMessage = $state<string | null>(null);

  let boardScrollEl = $state<HTMLDivElement | null>(null);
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
    editingEntryId = null;
    editEntryTitle = "";
    editEntryNotes = "";
    formError = null;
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
      closeExportDialog(false, true);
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

  // Defer external Vault reloads while any inline editor, drag, or quick-schedule popover is active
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
      trayQuickScheduleOpen;
    untrack(() => vault.setInlineEditing("schedule", isBusy));
  });

  // Dismiss active inline Schedule editors on Escape even if focus moved outside the inner container
  $effect(() => {
    const hasInlineOpen =
      addingSectionDayId !== null ||
      editingSectionId !== null ||
      confirmDeleteSectionId !== null ||
      addingEntrySectionId !== null ||
      editingEntryId !== null;
    if (!hasInlineOpen || showExportDialog) return;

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

  // Export handlers
  async function handleExport(format: "html" | "pdf") {
    exportingFormat = format;
    exportError = null;
    try {
      if (format === "html") {
        const savedPath = await vault.saveItineraryHtml(includeBackupIdeas);
        if (!savedPath) return;
        const filename = savedPath.split(/[\\/]/).pop() ?? "itinerary.html";
        setExportSuccess(`Saved ${filename}`);
        closeExportDialog(true, true);
      } else {
        await vault.printItineraryPdf(includeBackupIdeas);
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
  }

  async function submitAddEntry(sectionId: string) {
    if (busyAction) return;
    const trimmedTitle = newEntryTitle.trim();
    if (!trimmedTitle) {
      formError = "Enter a title for this Schedule Entry.";
      return;
    }
    boardError = null;
    formError = null;
    busyAction = "add-entry";
    try {
      await vault.createStandaloneEntry({
        sectionId,
        title: trimmedTitle,
        notes: newEntryNotes.trim() || null,
      });
      addingEntrySectionId = null;
      newEntryTitle = "";
      newEntryNotes = "";
    } catch (err) {
      boardError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  function startEditEntry(entry: ScheduleEntry) {
    closeInlineEditors();
    editingEntryId = entry.id;
    editingEntryIsLinked = entry.cardId !== null;
    editEntryTitle = entry.title ?? "";
    editEntryNotes = entry.notes ?? "";
  }

  async function submitEditEntry(entryId: string) {
    if (busyAction) return;
    if (!editingEntryIsLinked && !editEntryTitle.trim()) {
      formError = "Entry title cannot be empty.";
      return;
    }
    boardError = null;
    formError = null;
    busyAction = "edit-entry";
    try {
      await vault.updateScheduleEntry({
        id: entryId,
        title: editingEntryIsLinked ? null : editEntryTitle.trim(),
        notes: editEntryNotes.trim() || null,
      });
      editingEntryId = null;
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
    if (event.key === "Escape" && !showExportDialog) {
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

{#snippet entryItem(entry: ScheduleEntry, entryIndex: number, section: Section)}
  {@const linkedCard = resolveLinkedCard(entry)}
  {@const isLinked = entry.cardId !== null}
  {@const displayTitle = getEntryDisplayTitle(entry)}
  {@const category = linkedCard?.categoryId ? categoryMap.get(linkedCard.categoryId) ?? null : null}
  {@const isHighlighted = highlightedEntryId === entry.id}
  {@const hasPhoto = Boolean(linkedCard?.imagePath) && !failedImagePaths[linkedCard?.imagePath ?? ""]}
  {@const linkedNotes = linkedCard?.notes?.trim() || null}
  {@const noteIsExpandable = linkedNotes ? isLongNote(linkedNotes) : false}
  {@const noteIsExpanded = Boolean(expandedNoteIds[entry.id])}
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
            use:autofocus
            type="text"
            aria-label="Edit entry title"
            aria-invalid={formError ? "true" : undefined}
            bind:value={editEntryTitle}
            oninput={() => (formError = null)}
            class="tp-input px-2.5 py-1.5 text-xs"
          />
        {:else}
          <p class="text-xs font-semibold text-[var(--ink-primary)] truncate">
            {displayTitle}
          </p>
        {/if}

        <textarea
          use:autofocus={editingEntryIsLinked}
          rows="2"
          aria-label="Edit entry notes"
          bind:value={editEntryNotes}
          placeholder="Add schedule notes (e.g. booking time, confirmation #)…"
          onkeydown={(e) =>
            handleTextareaShortcut(e, () => void submitEditEntry(entry.id))}
          class="tp-input resize-none px-2.5 py-1.5 text-xs"
        ></textarea>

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

          {#if category}
            {@const style = getCategoryColorStyle(category.color)}
            <div>
              <span
                class="inline-flex items-center gap-1 h-5 px-2 rounded-full border text-[11px] font-medium max-w-full {style.pillClass}"
              >
                <span
                  class="w-1.5 h-1.5 rounded-full shrink-0 {style.dotClass}"
                  aria-hidden="true"
                ></span>
                <span class="truncate">{category.name}</span>
              </span>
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

        {#if entry.notes}
          <p class="text-xs text-[var(--ink-secondary)] whitespace-pre-wrap break-words select-text leading-relaxed">
            {entry.notes}
          </p>
        {/if}

        <div class="pt-1 flex items-center justify-between gap-1.5 flex-wrap opacity-85 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 ease-[var(--ease-out-expo)] motion-reduce:transition-none">
          <div class="flex items-center gap-1">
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
      aria-invalid={formError ? "true" : undefined}
      bind:value={newEntryTitle}
      oninput={() => (formError = null)}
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
      data-testid="schedule-summary"
      class="text-xs font-medium text-[var(--ink-secondary)] tabular-nums truncate"
    >
      {totalTripEntries} {totalTripEntries === 1 ? "entry" : "entries"} · {days.length} {days.length === 1 ? "day" : "days"}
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

          <label class="flex items-center gap-2 text-xs text-[var(--ink-secondary)] cursor-pointer select-none">
            <input
              type="checkbox"
              bind:checked={includeBackupIdeas}
              class="rounded border-[var(--border-strong)] accent-[var(--accent)]"
            />
            <span>Include unscheduled backup ideas</span>
          </label>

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
            class="group/day px-3 py-2.5 border-b border-[var(--border-subtle)] flex items-center justify-between gap-2 shrink-0 cursor-grab active:cursor-grabbing select-none"
          >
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
