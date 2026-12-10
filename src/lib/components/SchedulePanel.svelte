<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { ScheduleDay, ScheduleEntry, Section } from "../domain/types";
  import { formatDayTabLabel } from "../domain/scheduleFormat";
  import { useVault } from "../state/vaultContext";

  const QUICK_PICK_SECTIONS = ["Morning", "Afternoon", "Evening"] as const;

  const vault = useVault();
  let trip = $derived(vault.activeTrip);
  let days = $derived(vault.scheduleDays);
  let activeDayId = $derived(vault.activeDayId);
  let highlightedEntryId = $derived(vault.highlightedEntryId);
  let isScheduleDragging = $derived(vault.scheduleDrag?.active ?? false);
  let scheduleDropSectionId = $derived(vault.scheduleDrag?.hoveredSectionId ?? null);

  const onScheduleDragHoverDay = (dayId: string) => {
    if (vault.scheduleDrag) vault.activeDayId = dayId;
  };
  const onScheduleDragHoverSection = (sectionId: string | null) =>
    vault.updateScheduleDrag({ hoveredSectionId: sectionId });
  const onSelectDay = (dayId: string) => {
    vault.activeDayId = dayId;
  };
  const onClose = () => {
    vault.scheduleOpen = false;
  };
  const onReorderDays = (tripId: string, dayIds: string[]) =>
    vault.reorderDays(tripId, dayIds);
  const onCreateSection = (dayId: string, name: string) =>
    vault.createSection(dayId, name);
  const onRenameSection = (sectionId: string, name: string) =>
    vault.renameSection(sectionId, name);
  const onReorderSections = (dayId: string, sectionIds: string[]) =>
    vault.reorderSections(dayId, sectionIds);
  const onDeleteSection = (sectionId: string) => vault.deleteSection(sectionId);
  const onCreateStandaloneEntry = vault.createStandaloneEntry.bind(vault);
  const onUpdateScheduleEntry = vault.updateScheduleEntry.bind(vault);
  const onDeleteScheduleEntry = vault.deleteScheduleEntry.bind(vault);
  const onMoveScheduleEntry = vault.moveScheduleEntry.bind(vault);
  const onExportPdf = (includeBackupIdeas: boolean) =>
    vault.printItineraryPdf(includeBackupIdeas);

  let activeDay = $derived(
    days.find((d) => d.id === activeDayId) ?? days[0] ?? null
  );
  let totalTripEntries = $derived(
    days.reduce(
      (sum, d) => sum + d.sections.reduce((secSum, s) => secSum + s.entries.length, 0),
      0
    )
  );
  let totalSectionsCount = $derived(
    days.reduce((sum, d) => sum + d.sections.length, 0)
  );

  let showAddSection = $state(false);
  let newSectionName = $state("");
  let sectionError = $state<string | null>(null);
  let formError = $state<string | null>(null);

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

  let busyAction = $state<string | null>(null);
  let expandedNoteIds = $state<Record<string, boolean>>({});
  let failedThumbPaths = $state<Record<string, boolean>>({});

  let draggedEntryId = $state<string | null>(null);
  let draggedDayId = $state<string | null>(null);
  let dropTargetId = $state<string | null>(null);
  let dropTargetEntryId = $state<string | null>(null);

  let showExportDialog = $state(false);
  let includeBackupIdeas = $state(false);
  let exportingFormat = $state<"html" | "pdf" | null>(null);
  let exportError = $state<string | null>(null);
  let exportSuccessMessage = $state<string | null>(null);

  let tablistEl = $state<HTMLDivElement | null>(null);
  let panelBodyEl = $state<HTMLDivElement | null>(null);
  let exportFooterEl = $state<HTMLDivElement | null>(null);
  let exportTriggerEl = $state<HTMLButtonElement | null>(null);
  let exportDialogEl = $state<HTMLDivElement | null>(null);
  let exportSuccessTimer: ReturnType<typeof setTimeout> | null = null;

  function autofocus(node: HTMLElement) {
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
    showAddSection = false;
    editingSectionId = null;
    addingEntrySectionId = null;
    editingEntryId = null;
    confirmDeleteSectionId = null;
    formError = null;
    sectionError = null;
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

  // Clear inline editors and scroll active day tab into view whenever the active day changes
  let lastActiveDayId: string | null = null;
  $effect(() => {
    const currentDayId = activeDay?.id ?? null;
    if (lastActiveDayId !== null && lastActiveDayId !== currentDayId) {
      closeInlineEditors();
    }
    lastActiveDayId = currentDayId;
    if (currentDayId && tablistEl) {
      const tabEl = tablistEl.querySelector<HTMLElement>(
        `[data-schedule-day-id="${currentDayId}"]`
      );
      if (tabEl && typeof tabEl.scrollIntoView === "function") {
        tabEl.scrollIntoView({ behavior: "smooth", block: "nearest", inline: "nearest" });
      }
    }
  });

  // Scroll highlighted entry into view when triggered from Canvas Card badge
  $effect(() => {
    const _dayId = activeDay?.id;
    if (!highlightedEntryId || !panelBodyEl) return;
    void _dayId;
    const target = panelBodyEl.querySelector<HTMLElement>('[data-highlighted="true"]');
    if (target && typeof target.scrollIntoView === "function") {
      target.scrollIntoView({ behavior: "smooth", block: "center" });
    }
  });

  // Export popover Escape & outside-click dismissal + initial focus
  $effect(() => {
    if (!showExportDialog) return;
    queueMicrotask(() => {
      const firstFocusable = exportDialogEl?.querySelector<HTMLElement>(
        'input, button:not([disabled])'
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
      if (exportFooterEl && target && !exportFooterEl.contains(target)) {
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

  // Cleanup export success timer on unmount
  $effect(() => {
    return () => {
      if (exportSuccessTimer) {
        clearTimeout(exportSuccessTimer);
        exportSuccessTimer = null;
      }
    };
  });

  $effect(() => {
    const isBusy =
      editingSectionId !== null ||
      editingEntryId !== null ||
      addingEntrySectionId !== null ||
      showAddSection ||
      confirmDeleteSectionId !== null ||
      draggedEntryId !== null ||
      draggedDayId !== null;
    untrack(() => vault.setInlineEditing("schedule", isBusy));
  });

  onMount(() => {
    return () => {
      untrack(() => vault.setInlineEditing("schedule", false));
    };
  });

  async function handleExport(format: "html" | "pdf") {
    exportingFormat = format;
    exportError = null;
    try {
      if (format === "html") {
        const savedPath = await vault.saveItineraryHtml(includeBackupIdeas);
        if (!savedPath) return; // User cancelled native save dialog
        const filename = savedPath.split(/[\\/]/).pop() ?? "itinerary.html";
        setExportSuccess(`Saved ${filename}`);
        closeExportDialog(true, true);
      } else {
        await onExportPdf(includeBackupIdeas);
        setExportSuccess("Print dialog opened for PDF Itinerary");
        closeExportDialog(true, true);
      }
    } catch (err) {
      exportError = formatError(err);
    } finally {
      exportingFormat = null;
    }
  }

  let availableQuickPicks = $derived.by(() => {
    if (!activeDay) return [];
    const existingNames = new Set(
      activeDay.sections.map((s) => s.name.trim().toLowerCase())
    );
    return QUICK_PICK_SECTIONS.filter(
      (name) => !existingNames.has(name.toLowerCase())
    );
  });

  function openAddSection() {
    closeInlineEditors();
    showAddSection = true;
    newSectionName = "";
  }

  async function handleCreateSection(name: string) {
    if (!activeDay || busyAction) return;
    const trimmed = name.trim();
    if (!trimmed) {
      formError = "Enter a section name.";
      return;
    }
    sectionError = null;
    formError = null;
    busyAction = "create-section";
    try {
      await onCreateSection(activeDay.id, trimmed);
      newSectionName = "";
      showAddSection = false;
    } catch (err) {
      sectionError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  function startRename(section: Section) {
    closeInlineEditors();
    editingSectionId = section.id;
    editingSectionName = section.name;
  }

  async function submitRename(sectionId: string) {
    if (busyAction) return;
    const trimmed = editingSectionName.trim();
    if (!trimmed) {
      formError = "Section name cannot be empty.";
      return;
    }
    sectionError = null;
    formError = null;
    busyAction = `rename-section:${sectionId}`;
    try {
      await onRenameSection(sectionId, trimmed);
      editingSectionId = null;
      editingSectionName = "";
    } catch (err) {
      sectionError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function moveSection(sectionIndex: number, direction: -1 | 1) {
    if (!activeDay || busyAction) return;
    const targetIndex = sectionIndex + direction;
    if (targetIndex < 1 || targetIndex >= activeDay.sections.length) return;
    const section = activeDay.sections[sectionIndex];
    const ids = activeDay.sections.map((s) => s.id);
    const [moved] = ids.splice(sectionIndex, 1);
    ids.splice(targetIndex, 0, moved);
    sectionError = null;
    busyAction = `move-section:${section.id}`;
    try {
      await onReorderSections(activeDay.id, ids);
    } catch (err) {
      sectionError = formatError(err);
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

  function cancelDeleteSection(sectionId: string) {
    confirmDeleteSectionId = null;
    queueMicrotask(() => {
      panelBodyEl
        ?.querySelector<HTMLButtonElement>(`[data-delete-section-id="${sectionId}"]`)
        ?.focus();
    });
  }

  async function handleDeleteSection(sectionId: string) {
    if (busyAction) return;
    sectionError = null;
    busyAction = `delete-section:${sectionId}`;
    try {
      await onDeleteSection(sectionId);
      if (confirmDeleteSectionId === sectionId) {
        confirmDeleteSectionId = null;
      }
    } catch (err) {
      sectionError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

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
    sectionError = null;
    formError = null;
    busyAction = "add-entry";
    try {
      await onCreateStandaloneEntry({
        sectionId,
        title: trimmedTitle,
        notes: newEntryNotes.trim() || null,
      });
      addingEntrySectionId = null;
      newEntryTitle = "";
      newEntryNotes = "";
    } catch (err) {
      sectionError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  function getEntryDisplayTitle(entry: ScheduleEntry): string {
    if (entry.cardId) {
      return (
        entry.linkedCard?.title ??
        entry.linkedCard?.sourceUrl ??
        "Untitled Card"
      );
    }
    return entry.title ?? "";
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
    sectionError = null;
    formError = null;
    busyAction = "edit-entry";
    try {
      await onUpdateScheduleEntry({
        id: entryId,
        title: editingEntryIsLinked ? null : editEntryTitle.trim(),
        notes: editEntryNotes.trim() || null,
      });
      editingEntryId = null;
    } catch (err) {
      sectionError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleDeleteEntry(entryId: string) {
    if (busyAction) return;
    sectionError = null;
    busyAction = `delete-entry:${entryId}`;
    try {
      await onDeleteScheduleEntry(entryId);
    } catch (err) {
      sectionError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleReorderEntry(
    entryId: string,
    sectionId: string,
    targetIndex: number
  ) {
    if (busyAction) return;
    sectionError = null;
    busyAction = `reorder-entry:${entryId}`;
    try {
      await onMoveScheduleEntry({
        entryId,
        targetSectionId: sectionId,
        targetIndex,
      });
    } catch (err) {
      sectionError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleScheduleDragDropSection(sectionId: string) {
    sectionError = null;
    try {
      await vault.commitScheduleDrag(sectionId);
    } catch (err) {
      sectionError = formatError(err);
    }
  }

  async function handleOpenExternalUrl(url: string) {
    sectionError = null;
    try {
      await vault.openExternalUrl(url);
    } catch (err) {
      sectionError = formatError(err);
    }
  }

  function handleEntryDragStart(event: DragEvent, entryId: string) {
    draggedEntryId = entryId;
    draggedDayId = null;
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("text/plain", entryId);
    }
  }

  function handleDayDragStart(event: DragEvent, dayId: string) {
    draggedDayId = dayId;
    draggedEntryId = null;
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("application/x-trip-day", dayId);
    }
  }

  function handleDragEnd() {
    draggedEntryId = null;
    draggedDayId = null;
    dropTargetId = null;
    dropTargetEntryId = null;
  }

  async function handleDropOnEntry(
    event: DragEvent,
    targetSectionId: string,
    targetIndex: number
  ) {
    event.preventDefault();
    event.stopPropagation();
    const entryId =
      draggedEntryId ?? event.dataTransfer?.getData("text/plain") ?? null;
    draggedEntryId = null;
    dropTargetId = null;
    dropTargetEntryId = null;
    if (!entryId) return;
    sectionError = null;
    try {
      await onMoveScheduleEntry({
        entryId,
        targetSectionId,
        targetIndex,
      });
    } catch (err) {
      sectionError = formatError(err);
    }
  }

  async function handleDropOnSection(event: DragEvent, section: Section) {
    event.preventDefault();
    event.stopPropagation();
    const entryId =
      draggedEntryId ?? event.dataTransfer?.getData("text/plain") ?? null;
    draggedEntryId = null;
    dropTargetId = null;
    dropTargetEntryId = null;
    if (!entryId) return;
    sectionError = null;
    try {
      await onMoveScheduleEntry({
        entryId,
        targetSectionId: section.id,
        targetIndex: section.entries.length,
      });
    } catch (err) {
      sectionError = formatError(err);
    }
  }

  async function handleDropOnDayTab(event: DragEvent, day: ScheduleDay) {
    event.preventDefault();
    event.stopPropagation();
    const sourceDayId =
      draggedDayId ?? event.dataTransfer?.getData("application/x-trip-day") ?? null;
    if (sourceDayId) {
      draggedDayId = null;
      draggedEntryId = null;
      dropTargetId = null;
      dropTargetEntryId = null;
      if (!trip) return;
      const fromIdx = days.findIndex((d) => d.id === sourceDayId);
      const toIdx = days.findIndex((d) => d.id === day.id);
      if (fromIdx === -1 || toIdx === -1 || fromIdx === toIdx) return;
      const reorderedIds = days.map((d) => d.id);
      const [moved] = reorderedIds.splice(fromIdx, 1);
      reorderedIds.splice(toIdx, 0, moved);
      sectionError = null;
      try {
        await onReorderDays(trip.id, reorderedIds);
      } catch (err) {
        sectionError = formatError(err);
      }
      return;
    }

    const entryId =
      draggedEntryId ?? event.dataTransfer?.getData("text/plain") ?? null;
    draggedEntryId = null;
    draggedDayId = null;
    dropTargetId = null;
    dropTargetEntryId = null;
    if (!entryId) return;
    const allDay = day.sections.find((s) => s.isDefaultAllDay) ?? day.sections[0];
    if (!allDay) return;
    sectionError = null;
    try {
      await onMoveScheduleEntry({
        entryId,
        targetSectionId: allDay.id,
        targetIndex: allDay.entries.length,
      });
    } catch (err) {
      sectionError = formatError(err);
    }
  }

  async function handleKeyboardReorderDay(fromIdx: number, direction: -1 | 1) {
    if (!trip || busyAction) return;
    const toIdx = fromIdx + direction;
    if (toIdx < 0 || toIdx >= days.length) return;
    const dayId = days[fromIdx].id;
    const reorderedIds = days.map((d) => d.id);
    const [moved] = reorderedIds.splice(fromIdx, 1);
    reorderedIds.splice(toIdx, 0, moved);
    sectionError = null;
    busyAction = "reorder-days";
    try {
      await onReorderDays(trip.id, reorderedIds);
      queueMicrotask(() => {
        tablistEl
          ?.querySelector<HTMLButtonElement>(`[data-schedule-day-id="${dayId}"]`)
          ?.focus();
      });
    } catch (err) {
      sectionError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  function handleDayTabKeyDown(event: KeyboardEvent, idx: number) {
    if (days.length === 0) return;
    if (event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
      event.preventDefault();
      void handleKeyboardReorderDay(idx, event.key === "ArrowLeft" ? -1 : 1);
      return;
    }

    let nextIdx: number | null = null;
    if (event.key === "ArrowRight") {
      nextIdx = (idx + 1) % days.length;
    } else if (event.key === "ArrowLeft") {
      nextIdx = (idx - 1 + days.length) % days.length;
    } else if (event.key === "Home") {
      nextIdx = 0;
    } else if (event.key === "End") {
      nextIdx = days.length - 1;
    }

    if (nextIdx !== null) {
      event.preventDefault();
      const nextDay = days[nextIdx];
      onSelectDay(nextDay.id);
      queueMicrotask(() => {
        tablistEl
          ?.querySelector<HTMLButtonElement>(`[data-schedule-day-id="${nextDay.id}"]`)
          ?.focus();
      });
    }
  }

  async function handleQuickMove(entryId: string, targetSectionId: string) {
    if (!targetSectionId || busyAction) return;
    let targetLen = 0;
    for (const day of days) {
      const sec = day.sections.find((s) => s.id === targetSectionId);
      if (sec) {
        targetLen = sec.entries.length;
        break;
      }
    }
    sectionError = null;
    busyAction = `move-entry:${entryId}`;
    try {
      await onMoveScheduleEntry({
        entryId,
        targetSectionId,
        targetIndex: targetLen,
      });
    } catch (err) {
      sectionError = formatError(err);
    } finally {
      busyAction = null;
    }
  }

  function handleTextareaShortcut(event: KeyboardEvent, submit: () => void) {
    if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
      event.preventDefault();
      submit();
    }
  }

  function splitDayTabLabel(label: string): { primary: string; dateSuffix: string | null } {
    const idx = label.indexOf(" · ");
    if (idx === -1) return { primary: label, dateSuffix: null };
    return { primary: label.slice(0, idx), dateSuffix: label.slice(idx) };
  }

  function formatSourceUrlLabel(url: string): string {
    try {
      return new URL(url).hostname.replace(/^www\./, "");
    } catch {
      return url;
    }
  }

  function isLongCardNote(notes: string): boolean {
    return notes.length > 140 || notes.includes("\n\n");
  }

  function toggleExpandedNote(entryId: string) {
    expandedNoteIds[entryId] = !expandedNoteIds[entryId];
  }

  function scrollTabsBy(delta: number) {
    tablistEl?.scrollBy?.({ left: delta, behavior: "smooth" });
  }

  function handlePanelKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && !showExportDialog) {
      const hasInlineOpen =
        showAddSection ||
        editingSectionId !== null ||
        addingEntrySectionId !== null ||
        editingEntryId !== null ||
        confirmDeleteSectionId !== null;
      if (hasInlineOpen) {
        event.preventDefault();
        event.stopPropagation();
        if (confirmDeleteSectionId) {
          cancelDeleteSection(confirmDeleteSectionId);
        } else {
          closeInlineEditors();
        }
        return;
      }
    }
    if (
      event.code === "Space" ||
      event.key === " " ||
      event.key === "Backspace" ||
      event.key === "Delete" ||
      ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "v")
    ) {
      event.stopPropagation();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<aside
  aria-label="Schedule"
  onkeydown={handlePanelKeyDown}
  class="w-[344px] lg:w-[376px] xl:w-96 max-w-[44vw] shrink-0 border-l border-[var(--border-subtle,#e2e8f0)] bg-[var(--surface-panel,#f8fafc)] shadow-[-6px_0_24px_-12px_rgba(28,25,23,0.08)] flex flex-col h-full"
>
  <div class="px-4 py-3 border-b border-[var(--border-subtle,#e2e8f0)] bg-[var(--surface-elevated,#ffffff)] flex items-center justify-between gap-2">
    <div class="min-w-0">
      <h2 class="text-sm font-semibold text-[var(--text-primary,#0f172a)] tracking-[-0.01em]">
        Schedule
      </h2>
      <p class="text-xs text-[var(--text-muted,#64748b)] tabular-nums mt-0.5">
        {totalTripEntries} {totalTripEntries === 1 ? "entry" : "entries"} · {days.length} {days.length === 1 ? "day" : "days"}
      </p>
    </div>
    <button
      type="button"
      onclick={onClose}
      aria-label="Close Schedule"
      title="Collapse Schedule"
      class="inline-flex items-center gap-1 min-h-[28px] px-2 text-xs font-medium rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
    >
      <span>Collapse</span>
      <svg
        class="w-3.5 h-3.5 shrink-0"
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.75"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M6 4l4 4-4 4" />
        <path d="M12.5 3.5v9" />
      </svg>
    </button>
  </div>

  <div class="relative border-b border-[var(--border-subtle,#e2e8f0)] bg-[var(--surface-subtle,#f1f5f9)]/70">
    {#if days.length > 3}
      <button
        type="button"
        tabindex="-1"
        aria-label="Scroll days left"
        onclick={() => scrollTabsBy(-140)}
        class="absolute left-0 top-0 bottom-0 z-10 w-6 flex items-center justify-center bg-gradient-to-r from-[var(--surface-subtle,#f1f5f9)] via-[var(--surface-subtle,#f1f5f9)]/90 to-transparent text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] transition-colors duration-150 motion-reduce:transition-none"
      >
        <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M9.5 4L5.5 8l4 4" />
        </svg>
      </button>
      <button
        type="button"
        tabindex="-1"
        aria-label="Scroll days right"
        onclick={() => scrollTabsBy(140)}
        class="absolute right-0 top-0 bottom-0 z-10 w-6 flex items-center justify-center bg-gradient-to-l from-[var(--surface-subtle,#f1f5f9)] via-[var(--surface-subtle,#f1f5f9)]/90 to-transparent text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] transition-colors duration-150 motion-reduce:transition-none"
      >
        <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M6.5 4l4 4-4 4" />
        </svg>
      </button>
    {/if}

    <div
      bind:this={tablistEl}
      role="tablist"
      aria-label="Schedule Days"
      class="schedule-tabs-scroll py-2 flex items-center gap-1.5 overflow-x-auto {days.length > 3 ? 'px-7' : 'px-3'}"
    >
      {#each days as day, idx (day.id)}
        {@const isSelected = activeDay?.id === day.id}
        {@const dayEntryCount = day.sections.reduce((sum, s) => sum + s.entries.length, 0)}
        {@const tabLabel = formatDayTabLabel(idx, trip?.startDate ?? null)}
        {@const labelParts = splitDayTabLabel(tabLabel)}
        <button
          type="button"
          role="tab"
          id={`schedule-tab-${day.id}`}
          aria-controls="schedule-tabpanel"
          aria-selected={isSelected}
          tabindex={isSelected ? 0 : -1}
          data-schedule-day-id={day.id}
          title="Drag to reorder day · Alt+←/→"
          onpointerenter={() => {
            if (isScheduleDragging) onScheduleDragHoverDay(day.id);
          }}
          draggable="true"
          ondragstart={(e) => handleDayDragStart(e, day.id)}
          ondragend={handleDragEnd}
          onkeydown={(e) => handleDayTabKeyDown(e, idx)}
          onclick={() => {
            onSelectDay(day.id);
            closeInlineEditors();
          }}
          ondragover={(e) => {
            e.preventDefault();
            dropTargetId = day.id;
          }}
          ondragleave={(e) => {
            if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
              if (dropTargetId === day.id) dropTargetId = null;
            }
          }}
          ondrop={(e) => void handleDropOnDayTab(e, day)}
          class="inline-flex items-center gap-1.5 min-h-[28px] px-2.5 py-1 rounded-md text-xs whitespace-nowrap tabular-nums transition-[background-color,color,border-color,box-shadow,opacity] duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1 {draggedDayId === day.id
            ? 'opacity-45'
            : ''} {dropTargetId === day.id
            ? 'ring-2 ring-[var(--accent,#2563eb)] bg-[var(--accent-soft,#eff6ff)] text-[var(--accent-text,#1d4ed8)] font-medium'
            : isSelected
              ? 'bg-[var(--accent,#2563eb)] text-white shadow-xs font-medium'
              : 'bg-[var(--surface-elevated,#ffffff)] text-[var(--text-secondary,#475569)] border border-[var(--border-subtle,#e2e8f0)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-elevated,#ffffff)]/90 font-medium'}"
        >
          <span>{labelParts.primary}{#if labelParts.dateSuffix}<span class={isSelected ? 'text-white/85 font-normal' : 'text-[var(--text-muted,#64748b)] font-normal'}>{labelParts.dateSuffix}</span>{/if}</span>
          {#if dayEntryCount > 0}
            <span
              aria-hidden="true"
              class="w-1.5 h-1.5 rounded-full shrink-0 {isSelected ? 'bg-white/90' : 'bg-[var(--accent,#2563eb)]'}"
            ></span>
          {/if}
        </button>
      {/each}
    </div>
  </div>

  {#if sectionError}
    <div
      role="alert"
      class="mx-3 mt-2.5 flex items-start gap-2 rounded-lg border border-[var(--danger-border,#fecaca)] bg-[var(--danger-soft,#fef2f2)] px-2.5 py-2 text-xs text-[var(--danger,#dc2626)]"
    >
      <svg
        class="w-4 h-4 shrink-0 mt-0.5"
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.75"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <circle cx="8" cy="8" r="6.25" />
        <path d="M8 5v3.25" />
        <circle cx="8" cy="11" r="0.5" fill="currentColor" />
      </svg>
      <p class="flex-1 min-w-0 break-words leading-snug">{sectionError}</p>
      <button
        type="button"
        aria-label="Dismiss error"
        onclick={() => (sectionError = null)}
        class="w-7 h-7 -my-1 -mr-1 inline-flex items-center justify-center rounded-md text-[var(--danger-ink,#991b1b)] hover:bg-[var(--danger-border,#fecaca)]/60 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--danger,#b91c1c)]"
      >
        <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
        </svg>
      </button>
    </div>
  {/if}

  {#if isScheduleDragging}
    <div
      role="status"
      class="bg-[var(--accent-soft,#eff6ff)] text-[var(--accent-text,#1d4ed8)] text-xs font-medium px-3.5 py-2 border-b border-[var(--accent-border,#93c5fd)] flex items-center gap-2"
    >
      <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M8 3v10M4.5 9.5L8 13l3.5-3.5" />
      </svg>
      <span>Drop Card onto a Section · Hover any Day tab to switch days</span>
    </div>
  {/if}

  <div
    bind:this={panelBodyEl}
    role="tabpanel"
    id="schedule-tabpanel"
    aria-labelledby={activeDay ? `schedule-tab-${activeDay.id}` : undefined}
    tabindex="0"
    class="schedule-body-scroll flex-1 overflow-y-auto px-3.5 py-4 space-y-5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent,#0f766e)]"
  >
    {#if activeDay}
      {#each activeDay.sections as section, secIdx (section.id)}
        {@const isDropActive = dropTargetId === section.id || scheduleDropSectionId === section.id}
        {@const isConfirmingDelete = confirmDeleteSectionId === section.id}
        {@const isDeletingThisSection = busyAction === `delete-section:${section.id}`}
        <section
          aria-label={section.name}
          data-schedule-section-id={section.id}
          onpointerenter={() => {
            if (isScheduleDragging) onScheduleDragHoverSection(section.id);
          }}
          onpointerleave={() => {
            if (isScheduleDragging && scheduleDropSectionId === section.id) {
              onScheduleDragHoverSection(null);
            }
          }}
          onpointerup={() => {
            if (isScheduleDragging) void handleScheduleDragDropSection(section.id);
          }}
          ondragover={(e) => {
            if (draggedDayId) return;
            e.preventDefault();
            dropTargetId = section.id;
          }}
          ondragleave={(e) => {
            if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
              if (dropTargetId === section.id) dropTargetId = null;
            }
          }}
          ondrop={(e) => void handleDropOnSection(e, section)}
          class="space-y-2.5 transition-[border-color,background-color,box-shadow,padding] duration-150 motion-reduce:transition-none {isDropActive
            ? 'rounded-xl border border-[var(--accent-border,#93c5fd)] bg-[var(--accent-soft,#eff6ff)]/80 p-2.5 ring-2 ring-[var(--focus-ring,rgba(37,99,235,0.28))]'
            : isScheduleDragging
              ? 'rounded-xl border border-dashed border-[var(--accent-border,#93c5fd)] bg-[var(--accent-soft,#eff6ff)]/30 p-2.5'
              : secIdx > 0
                ? 'pt-4 border-t border-[var(--border-subtle,#e2e8f0)]'
                : ''}"
        >
          <div class="flex items-center justify-between gap-2 min-h-[28px]">
            {#if editingSectionId === section.id}
              <form
                onsubmit={(e) => {
                  e.preventDefault();
                  void submitRename(section.id);
                }}
                class="flex-1 space-y-1.5"
              >
                <div class="flex items-center gap-1.5">
                  <input
                    use:autofocus
                    type="text"
                    aria-label="Rename section"
                    aria-invalid={formError ? "true" : undefined}
                    bind:value={editingSectionName}
                    oninput={() => (formError = null)}
                    class="flex-1 min-w-0 px-2.5 py-1 text-xs rounded-md border border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#0f172a)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                  />
                  <button
                    type="submit"
                    disabled={busyAction !== null}
                    class="min-h-[28px] px-2.5 py-1 text-xs font-medium rounded-md bg-[var(--accent,#2563eb)] text-white hover:bg-[var(--accent-hover,#1d4ed8)] disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
                  >
                    {busyAction === `rename-section:${section.id}` ? "Saving…" : "Save"}
                  </button>
                  <button
                    type="button"
                    onclick={() => closeInlineEditors()}
                    class="min-h-[28px] px-2 py-1 text-xs rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
                  >
                    Cancel
                  </button>
                </div>
                {#if formError}
                  <p role="alert" class="text-xs text-[var(--danger,#dc2626)]">{formError}</p>
                {/if}
              </form>
            {:else}
              <div class="min-w-0 flex items-center gap-2">
                <h3
                  title={section.name}
                  class="text-xs font-semibold uppercase tracking-[0.06em] text-[var(--text-secondary,#475569)] truncate"
                >
                  {section.name}
                </h3>
                {#if section.entries.length > 0}
                  <span class="text-[11px] font-medium tabular-nums text-[var(--text-muted,#64748b)] bg-[var(--surface-subtle,#f1f5f9)] rounded-full px-1.5 py-0.5 leading-none shrink-0">
                    {section.entries.length}
                  </span>
                {/if}
                {#if section.isDefaultAllDay}
                  <span class="text-[11px] font-medium text-[var(--text-muted,#64748b)] shrink-0">
                    Default
                  </span>
                {/if}
                {#if isScheduleDragging && scheduleDropSectionId === section.id}
                  <span class="text-[11px] font-medium text-[var(--accent-text,#1d4ed8)] bg-[var(--surface-elevated,#ffffff)] border border-[var(--accent-border,#93c5fd)] rounded-full px-2 py-0.5 leading-none shrink-0">
                    Drop in {section.name}
                  </span>
                {/if}
              </div>

              {#if !section.isDefaultAllDay}
                <div class="flex items-center gap-0.5 shrink-0">
                  {#if activeDay.sections.length > 2}
                    <button
                      type="button"
                      aria-label={`Move section ${section.name} up`}
                      title="Move section up"
                      disabled={secIdx <= 1 || busyAction !== null}
                      onclick={() => void moveSection(secIdx, -1)}
                      class="min-h-[28px] min-w-[28px] inline-flex items-center justify-center rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] disabled:opacity-35 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                    >
                      <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="M4 10l4-4 4 4" />
                      </svg>
                    </button>
                    <button
                      type="button"
                      aria-label={`Move section ${section.name} down`}
                      title="Move section down"
                      disabled={secIdx >= activeDay.sections.length - 1 || busyAction !== null}
                      onclick={() => void moveSection(secIdx, 1)}
                      class="min-h-[28px] min-w-[28px] inline-flex items-center justify-center rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] disabled:opacity-35 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                    >
                      <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="M4 6l4 4 4-4" />
                      </svg>
                    </button>
                  {/if}
                  <button
                    type="button"
                    aria-label={`Rename section ${section.name}`}
                    disabled={busyAction !== null}
                    onclick={() => startRename(section)}
                    class="min-h-[28px] px-2 text-xs font-medium rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] disabled:opacity-40 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                  >
                    Rename
                  </button>
                  <button
                    type="button"
                    data-delete-section-id={section.id}
                    aria-label={`Delete section ${section.name}`}
                    disabled={busyAction !== null}
                    onclick={() => requestDeleteSection(section)}
                    class="min-h-[28px] px-2 text-xs font-medium rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--danger,#dc2626)] hover:bg-[var(--danger-soft,#fef2f2)] disabled:opacity-40 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--danger,#dc2626)]"
                  >
                    Delete
                  </button>
                </div>
              {/if}
            {/if}
          </div>

          {#if isConfirmingDelete}
            <div
              role="alertdialog"
              aria-label={`Confirm delete ${section.name}`}
              class="rounded-lg border border-[var(--danger-border,#fecaca)] bg-[var(--danger-soft,#fef2f2)] px-3 py-2.5 space-y-2"
            >
              <p class="text-xs font-medium text-[var(--danger-ink,#991b1b)] leading-snug">
                Delete "{section.name}" and its {section.entries.length} {section.entries.length === 1 ? "Schedule Entry" : "Schedule Entries"}?
              </p>
              <div class="flex items-center justify-end gap-1.5">
                <button
                  use:autofocus
                  type="button"
                  disabled={isDeletingThisSection}
                  onclick={() => cancelDeleteSection(section.id)}
                  class="min-h-[28px] px-2.5 py-1 text-xs font-medium rounded-md bg-[var(--surface-elevated,#ffffff)] border border-[var(--border-strong,#cbd5e1)] text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={isDeletingThisSection}
                  onclick={() => void handleDeleteSection(section.id)}
                  class="min-h-[28px] px-2.5 py-1 text-xs font-medium rounded-md bg-[var(--danger,#b91c1c)] text-white hover:bg-[var(--danger-hover,#991b1b)] disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--danger,#b91c1c)] focus-visible:ring-offset-1"
                >
                  {isDeletingThisSection ? "Deleting…" : "Confirm Delete"}
                </button>
              </div>
            </div>
          {/if}

          {#if section.entries.length === 0}
            {#if isScheduleDragging && scheduleDropSectionId === section.id}
              <div class="rounded-lg border border-dashed border-[var(--accent,#2563eb)] bg-[var(--surface-elevated,#ffffff)]/80 px-3 py-3 text-center">
                <p class="text-xs font-medium text-[var(--accent-text,#1d4ed8)]">
                  Release to schedule here
                </p>
              </div>
            {:else if activeDay.sections.length === 1 && section.isDefaultAllDay}
              <div class="rounded-lg border border-dashed border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)]/70 px-3 py-4 text-center">
                <p class="text-xs font-medium text-[var(--text-secondary,#475569)]">
                  No Schedule Entries yet
                </p>
                <p class="text-xs text-[var(--text-muted,#64748b)] mt-0.5 leading-relaxed">
                  Drag a Card from the Canvas onto this Section, or add a standalone entry below.
                </p>
              </div>
            {:else}
              <p class="text-xs text-[var(--text-muted,#64748b)] py-1.5 px-1">
                Drop a Card here or add an entry
              </p>
            {/if}
          {:else}
            <ul class="space-y-2">
              {#each section.entries as entry, entryIdx (entry.id)}
                {@const displayTitle = getEntryDisplayTitle(entry)}
                {@const isHighlighted = highlightedEntryId === entry.id}
                {@const isEditingThis = editingEntryId === entry.id}
                {@const isDraggingThis = draggedEntryId === entry.id}
                {@const showInsertionBar =
                  dropTargetEntryId === entry.id &&
                  draggedEntryId !== null &&
                  draggedEntryId !== entry.id}
                {@const linkedNotes = entry.linkedCard?.notes ?? null}
                {@const noteIsExpandable = linkedNotes ? isLongCardNote(linkedNotes) : false}
                {@const noteIsExpanded = Boolean(expandedNoteIds[entry.id])}
                <li
                  aria-label={displayTitle || "Schedule entry"}
                  data-highlighted={isHighlighted ? "true" : undefined}
                  draggable={!isEditingThis}
                  ondragstart={(e) => {
                    if (!isEditingThis) handleEntryDragStart(e, entry.id);
                  }}
                  ondragend={handleDragEnd}
                  ondragover={(e) => {
                    if (draggedDayId) return;
                    e.preventDefault();
                    e.stopPropagation();
                    if (draggedEntryId !== entry.id) {
                      dropTargetEntryId = entry.id;
                      dropTargetId = section.id;
                    }
                  }}
                  ondragleave={(e) => {
                    if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
                      if (dropTargetEntryId === entry.id) dropTargetEntryId = null;
                    }
                  }}
                  ondrop={(e) => void handleDropOnEntry(e, section.id, entryIdx)}
                  class="group relative rounded-lg border px-2.5 py-2.5 shadow-[var(--shadow-xs)] transition-[border-color,background-color,box-shadow,opacity,transform] duration-150 motion-reduce:transition-none {isDraggingThis
                    ? 'opacity-45 scale-[0.99]'
                    : ''} {isHighlighted
                    ? 'border-[var(--accent,#2563eb)] bg-[var(--accent-soft,#eff6ff)] ring-2 ring-[var(--focus-ring,rgba(37,99,235,0.28))] shadow-sm'
                    : 'bg-[var(--surface-elevated,#ffffff)] border-[var(--border-subtle,#e2e8f0)] hover:border-[var(--border-strong,#cbd5e1)]'}"
                >
                  {#if showInsertionBar}
                    <div
                      aria-hidden="true"
                      class="pointer-events-none absolute -top-1.5 left-1 right-1 h-0.5 rounded-full bg-[var(--accent,#2563eb)] flex items-center"
                    >
                      <span class="w-2 h-2 -ml-0.5 rounded-full bg-[var(--accent,#2563eb)]"></span>
                    </div>
                  {/if}

                  {#if isEditingThis}
                    <form
                      onsubmit={(e) => {
                        e.preventDefault();
                        void submitEditEntry(entry.id);
                      }}
                      class="space-y-2"
                    >
                      {#if editingEntryIsLinked}
                        <div class="space-y-0.5">
                          <div class="text-xs font-semibold text-[var(--text-primary,#0f172a)] truncate">
                            {displayTitle}
                          </div>
                          <p class="text-[11px] text-[var(--text-muted,#64748b)]">
                            Card title is edited on the Canvas
                          </p>
                        </div>
                      {:else}
                        <input
                          use:autofocus
                          type="text"
                          aria-label="Edit entry title"
                          aria-invalid={formError ? "true" : undefined}
                          bind:value={editEntryTitle}
                          oninput={() => (formError = null)}
                          class="w-full px-2.5 py-1.5 text-xs rounded-md border border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#0f172a)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                        />
                      {/if}

                      {#if editingEntryIsLinked}
                        <textarea
                          use:autofocus
                          rows="2"
                          aria-label="Edit entry notes"
                          bind:value={editEntryNotes}
                          placeholder="Per-entry note… (e.g. Check-in 2pm)"
                          onkeydown={(e) =>
                            handleTextareaShortcut(e, () => void submitEditEntry(entry.id))}
                          class="w-full resize-none px-2.5 py-1.5 text-xs rounded-md border border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#0f172a)] placeholder:text-[var(--text-muted,#64748b)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                        ></textarea>
                      {:else}
                        <textarea
                          rows="2"
                          aria-label="Edit entry notes"
                          bind:value={editEntryNotes}
                          placeholder="Optional notes…"
                          onkeydown={(e) =>
                            handleTextareaShortcut(e, () => void submitEditEntry(entry.id))}
                          class="w-full resize-none px-2.5 py-1.5 text-xs rounded-md border border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#0f172a)] placeholder:text-[var(--text-muted,#64748b)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                        ></textarea>
                      {/if}

                      {#if formError}
                        <p role="alert" class="text-xs text-[var(--danger,#dc2626)]">{formError}</p>
                      {/if}

                      <div class="flex items-center justify-between gap-2">
                        <span class="text-[11px] text-[var(--text-muted,#64748b)]">⌘/Ctrl+Enter to save</span>
                        <div class="flex items-center gap-1.5">
                          <button
                            type="button"
                            onclick={() => closeInlineEditors()}
                            class="min-h-[28px] px-2.5 py-1 text-xs rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                          >
                            Cancel
                          </button>
                          <button
                            type="submit"
                            disabled={busyAction !== null}
                            class="min-h-[28px] px-2.5 py-1 text-xs font-medium rounded-md bg-[var(--accent,#2563eb)] text-white hover:bg-[var(--accent-hover,#1d4ed8)] disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
                          >
                            {busyAction === "edit-entry" ? "Saving…" : "Save Entry"}
                          </button>
                        </div>
                      </div>
                    </form>
                  {:else}
                    <div class="flex items-start gap-2">
                      <span
                        aria-hidden="true"
                        title="Drag to reorder"
                        class="mt-0.5 -ml-0.5 shrink-0 cursor-grab active:cursor-grabbing text-[var(--text-muted,#64748b)]/70 group-hover:text-[var(--text-secondary,#475569)] transition-colors duration-150 motion-reduce:transition-none"
                      >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
                          <circle cx="5.5" cy="4" r="1.1" />
                          <circle cx="10.5" cy="4" r="1.1" />
                          <circle cx="5.5" cy="8" r="1.1" />
                          <circle cx="10.5" cy="8" r="1.1" />
                          <circle cx="5.5" cy="12" r="1.1" />
                          <circle cx="10.5" cy="12" r="1.1" />
                        </svg>
                      </span>

                      {#if entry.linkedCard?.imagePath}
                        {#if failedThumbPaths[entry.linkedCard.imagePath]}
                          <div
                            aria-hidden="true"
                            class="w-10 h-10 rounded-lg bg-[var(--surface-subtle)] ring-1 ring-[var(--border-hairline)] flex items-center justify-center text-[var(--text-muted)] shrink-0"
                          >
                            <svg class="w-4 h-4" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                              <rect x="2" y="2.5" width="12" height="11" rx="1.5" />
                              <path d="M2.5 11l3-3 2.5 2.5 2-2 3.5 3.5" />
                            </svg>
                          </div>
                        {:else}
                          <img
                            src={vault.resolveImageSrc(entry.linkedCard.imagePath)}
                            alt=""
                            loading="lazy"
                            draggable="false"
                            onerror={() => {
                              if (entry.linkedCard?.imagePath) {
                                failedThumbPaths[entry.linkedCard.imagePath] = true;
                              }
                            }}
                            class="w-10 h-10 rounded-lg object-cover shrink-0 bg-[var(--surface-subtle,#f1f5f9)] ring-1 ring-[var(--border-hairline)]"
                          />
                        {/if}
                      {/if}

                      <div class="min-w-0 flex-1">
                        <div class="flex items-start justify-between gap-1.5">
                          <div class="min-w-0 flex items-center gap-1.5">
                            <span class="text-xs font-medium text-[var(--text-primary,#0f172a)] select-text break-words leading-snug">
                              {displayTitle}
                            </span>
                            {#if entry.cardId !== null}
                              <span
                                title="Linked to Canvas Card"
                                aria-hidden="true"
                                class="inline-flex items-center text-[var(--text-muted,#64748b)] shrink-0"
                              >
                                <svg class="w-3 h-3" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                                  <rect x="2.25" y="3" width="11.5" height="10" rx="1.75" />
                                  <path d="M5 7h6M5 10h3.5" />
                                </svg>
                              </span>
                            {/if}
                          </div>

                          <div class="flex items-center gap-0.5 shrink-0 opacity-65 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 motion-reduce:transition-none">
                            {#if section.entries.length > 1}
                              <button
                                type="button"
                                aria-label={`Move entry ${displayTitle} up`}
                                title="Move up"
                                disabled={entryIdx === 0 || busyAction !== null}
                                onclick={() => void handleReorderEntry(entry.id, section.id, entryIdx - 1)}
                                class="min-h-[28px] min-w-[28px] inline-flex items-center justify-center rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] disabled:opacity-30 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                              >
                                <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                  <path d="M4 10l4-4 4 4" />
                                </svg>
                              </button>
                              <button
                                type="button"
                                aria-label={`Move entry ${displayTitle} down`}
                                title="Move down"
                                disabled={entryIdx === section.entries.length - 1 || busyAction !== null}
                                onclick={() => void handleReorderEntry(entry.id, section.id, entryIdx + 1)}
                                class="min-h-[28px] min-w-[28px] inline-flex items-center justify-center rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] disabled:opacity-30 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                              >
                                <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                  <path d="M4 6l4 4 4-4" />
                                </svg>
                              </button>
                            {/if}
                            <button
                              type="button"
                              aria-label={`Edit entry ${displayTitle}`}
                              title="Edit entry"
                              disabled={busyAction !== null}
                              onclick={() => startEditEntry(entry)}
                              class="min-h-[28px] min-w-[28px] inline-flex items-center justify-center rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] disabled:opacity-40 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                            >
                              <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <path d="M11.3 2.7a1.5 1.5 0 0 1 2.1 2.1L5.8 12.4 2.5 13.5l1.1-3.3 7.7-7.5z" />
                              </svg>
                            </button>
                            <button
                              type="button"
                              aria-label={`Delete entry ${displayTitle}`}
                              title="Delete entry"
                              disabled={busyAction !== null}
                              onclick={() => void handleDeleteEntry(entry.id)}
                              class="min-h-[28px] min-w-[28px] inline-flex items-center justify-center rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--danger,#dc2626)] hover:bg-[var(--danger-soft,#fef2f2)] disabled:opacity-40 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--danger,#dc2626)]"
                            >
                              <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <path d="M3 4.5h10M6.25 4.5V3.25A.75.75 0 0 1 7 2.5h2a.75.75 0 0 1 .75.75V4.5M12 4.5l-.6 8.1a1 1 0 0 1-1 .9H5.6a1 1 0 0 1-1-.9L4 4.5" />
                              </svg>
                            </button>
                          </div>
                        </div>

                        {#if entry.linkedCard?.sourceUrl}
                          <button
                            type="button"
                            title={entry.linkedCard.sourceUrl}
                            onclick={() => void handleOpenExternalUrl(entry.linkedCard!.sourceUrl!)}
                            class="mt-1 inline-flex items-center gap-1 text-xs text-[var(--accent-text,#1d4ed8)] hover:underline max-w-full rounded focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                          >
                            <svg class="w-3 h-3 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                              <path d="M6.5 3.5H3.75A1.25 1.25 0 0 0 2.5 4.75v7.5A1.25 1.25 0 0 0 3.75 13.5h7.5a1.25 1.25 0 0 0 1.25-1.25V9.5" />
                              <path d="M9.5 2.5h4v4M13.5 2.5L7.5 8.5" />
                            </svg>
                            <span class="truncate">{formatSourceUrlLabel(entry.linkedCard.sourceUrl)}</span>
                          </button>
                        {/if}

                        {#if linkedNotes}
                          <p
                            class="text-xs text-[var(--text-secondary,#475569)] mt-1 whitespace-pre-wrap break-words select-text leading-relaxed {noteIsExpandable && !noteIsExpanded ? 'line-clamp-3' : ''}"
                          >
                            {linkedNotes}
                          </p>
                          {#if noteIsExpandable}
                            <button
                              type="button"
                              onclick={() => toggleExpandedNote(entry.id)}
                              class="mt-0.5 text-xs font-medium text-[var(--accent-text,#1d4ed8)] hover:underline rounded focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                            >
                              {noteIsExpanded ? "Show less" : "Show more"}
                            </button>
                          {/if}
                        {/if}

                        {#if entry.notes}
                          <div class="mt-1.5 inline-flex items-start gap-1.5 max-w-full rounded-md bg-[var(--note-bg,#fefce8)] border border-[var(--note-border,#fde68a)] px-2 py-1 text-xs text-[var(--note-text,#713f12)]">
                            <svg class="w-3.5 h-3.5 shrink-0 mt-0.5 opacity-80" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                              <circle cx="8" cy="8" r="5.75" />
                              <path d="M8 4.75V8l2.25 1.5" />
                            </svg>
                            <p class="whitespace-pre-wrap break-words select-text leading-snug">
                              {entry.notes}
                            </p>
                          </div>
                        {/if}

                        {#if totalSectionsCount > 1}
                          <div class="mt-2 flex items-center justify-end opacity-75 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 motion-reduce:transition-none">
                            <select
                              aria-label={`Move entry ${displayTitle} to`}
                              disabled={busyAction !== null}
                              value=""
                              onchange={(e) => {
                                const target = e.currentTarget.value;
                                e.currentTarget.value = "";
                                void handleQuickMove(entry.id, target);
                              }}
                              class="max-w-full min-h-[28px] text-xs text-[var(--text-secondary,#475569)] bg-[var(--surface-panel,#f8fafc)] hover:bg-[var(--surface-subtle,#f1f5f9)] border border-[var(--border-subtle,#e2e8f0)] rounded-md px-2 py-1 disabled:opacity-40 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                            >
                              <option value="" disabled>Move to…</option>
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
                          </div>
                        {/if}
                      </div>
                    </div>
                  {/if}
                </li>
              {/each}
            </ul>
          {/if}

          {#if addingEntrySectionId === section.id}
            <form
              onsubmit={(e) => {
                e.preventDefault();
                void submitAddEntry(section.id);
              }}
              class="rounded-lg border border-[var(--border-subtle,#e2e8f0)] bg-[var(--surface-elevated,#ffffff)] p-2.5 shadow-[var(--shadow-xs)] space-y-2"
            >
              <input
                use:autofocus
                type="text"
                aria-label="Entry title"
                aria-invalid={formError ? "true" : undefined}
                bind:value={newEntryTitle}
                oninput={() => (formError = null)}
                placeholder="e.g. Flight arrives 10:30am"
                class="w-full px-2.5 py-1.5 text-xs rounded-md border border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#0f172a)] placeholder:text-[var(--text-muted,#64748b)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
              />
              <textarea
                rows="2"
                aria-label="Entry notes"
                bind:value={newEntryNotes}
                placeholder="Optional notes…"
                onkeydown={(e) =>
                  handleTextareaShortcut(e, () => void submitAddEntry(section.id))}
                class="w-full resize-none px-2.5 py-1.5 text-xs rounded-md border border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#0f172a)] placeholder:text-[var(--text-muted,#64748b)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
              ></textarea>
              {#if formError}
                <p role="alert" class="text-xs text-[var(--danger,#dc2626)]">{formError}</p>
              {/if}
              <div class="flex items-center justify-between gap-2">
                <span class="text-[11px] text-[var(--text-muted,#64748b)]">⌘/Ctrl+Enter to add</span>
                <div class="flex items-center gap-1.5">
                  <button
                    type="button"
                    onclick={() => closeInlineEditors()}
                    class="min-h-[28px] px-2.5 py-1 text-xs rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
                  >
                    Cancel
                  </button>
                  <button
                    type="submit"
                    disabled={busyAction !== null}
                    class="min-h-[28px] px-2.5 py-1 text-xs font-medium rounded-md bg-[var(--accent,#2563eb)] text-white hover:bg-[var(--accent-hover,#1d4ed8)] disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
                  >
                    {busyAction === "add-entry" ? "Adding…" : "Add Entry"}
                  </button>
                </div>
              </div>
            </form>
          {:else}
            <button
              type="button"
              aria-label={`Add entry to ${section.name}`}
              onclick={() => openAddEntry(section.id)}
              class="w-full min-h-[30px] inline-flex items-center justify-center gap-1.5 py-1 text-xs font-medium rounded-md border border-dashed border-[var(--border-strong,#cbd5e1)] text-[var(--text-secondary,#475569)] hover:border-[var(--accent-border,#93c5fd)] hover:text-[var(--accent-text,#1d4ed8)] hover:bg-[var(--surface-elevated,#ffffff)] transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
            >
              <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M8 3.5v9M3.5 8h9" />
              </svg>
              <span>Add Entry</span>
            </button>
          {/if}
        </section>
      {/each}

      {#if showAddSection}
        <div
          class="rounded-xl border border-dashed border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)] p-3 space-y-2.5"
        >
          {#if availableQuickPicks.length > 0}
            <div class="space-y-1.5">
              <p class="text-[11px] font-medium text-[var(--text-muted,#64748b)]">Quick-add</p>
              <div class="flex flex-wrap gap-1.5">
                {#each availableQuickPicks as chip (chip)}
                  <button
                    type="button"
                    disabled={busyAction !== null}
                    onclick={() => void handleCreateSection(chip)}
                    class="inline-flex items-center gap-1 min-h-[28px] px-2.5 py-1 text-xs font-medium rounded-full bg-[var(--surface-panel,#f8fafc)] border border-[var(--border-strong,#cbd5e1)] text-[var(--text-secondary,#475569)] hover:border-[var(--accent-border,#93c5fd)] hover:text-[var(--accent-text,#1d4ed8)] hover:bg-[var(--accent-soft,#eff6ff)] disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
                  >
                    <svg class="w-3 h-3 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M8 3.5v9M3.5 8h9" />
                    </svg>
                    <span>{chip}</span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          <form
            onsubmit={(e) => {
              e.preventDefault();
              void handleCreateSection(newSectionName);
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
              placeholder="Or type a custom Section name…"
              class="w-full px-2.5 py-1.5 text-xs rounded-lg border border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-primary,#0f172a)] placeholder:text-[var(--text-muted,#64748b)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
            />
            {#if formError}
              <p role="alert" class="text-xs text-[var(--danger,#dc2626)]">{formError}</p>
            {/if}
            <div class="flex items-center justify-end gap-1.5">
              <button
                type="button"
                onclick={() => closeInlineEditors()}
                class="min-h-[28px] px-2.5 py-1 text-xs rounded-lg text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1 whitespace-nowrap"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={busyAction !== null}
                class="min-h-[28px] px-2.5 py-1 text-xs font-medium rounded-lg bg-[var(--accent,#2563eb)] text-white hover:bg-[var(--accent-hover,#1d4ed8)] disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1 whitespace-nowrap"
              >
                {busyAction === "create-section" ? "Adding…" : "Add Section"}
              </button>
            </div>
          </form>
        </div>
      {:else}
        <button
          type="button"
          aria-label="+ Add Section"
          onclick={() => openAddSection()}
          class="w-full min-h-[34px] inline-flex items-center justify-center gap-1.5 py-2 text-xs font-medium rounded-xl border border-dashed border-[var(--border-strong,#cbd5e1)] text-[var(--text-secondary,#475569)] hover:border-[var(--accent-border,#93c5fd)] hover:text-[var(--accent-text,#1d4ed8)] hover:bg-[var(--accent-soft,#eff6ff)]/50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
        >
          <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M8 3.5v9M3.5 8h9" />
          </svg>
          <span>Add Section</span>
        </button>
      {/if}
    {:else}
      <p class="text-xs text-[var(--text-muted,#64748b)] text-center py-8">
        No Schedule days available for this Trip.
      </p>
    {/if}
  </div>

  <div
    bind:this={exportFooterEl}
    class="relative px-4 py-3 border-t border-[var(--border-subtle,#e2e8f0)] bg-[var(--surface-elevated,#ffffff)] space-y-2"
  >
    {#if exportSuccessMessage}
      <div
        role="status"
        class="bg-[var(--success-soft,#ecfdf5)] border border-[var(--success-border,#a7f3d0)] text-[var(--success-text,#065f46)] text-xs rounded-lg px-2.5 py-1.5 flex items-center justify-between gap-2"
      >
        <span class="inline-flex items-center gap-1.5 min-w-0">
          <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M3.5 8.5l3 3 6-6.5" />
          </svg>
          <span class="truncate">{exportSuccessMessage}</span>
        </span>
        <button
          type="button"
          aria-label="Dismiss export status"
          onclick={() => (exportSuccessMessage = null)}
          class="w-6 h-6 -mr-1 inline-flex items-center justify-center rounded text-[var(--success-text,#065f46)] hover:bg-emerald-100 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-600"
        >
          <svg class="w-3 h-3" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
          </svg>
        </button>
      </div>
    {/if}

    {#if showExportDialog}
      <div
        bind:this={exportDialogEl}
        role="dialog"
        aria-label="Export Shareable Itinerary"
        class="absolute bottom-full left-3 right-3 mb-2 z-20 rounded-xl border border-[var(--border-subtle,#e2e8f0)] bg-[var(--surface-elevated,#ffffff)] p-3.5 shadow-[var(--shadow-popover)] space-y-3"
      >
        <div class="flex items-start justify-between gap-2">
          <div>
            <h3 class="text-xs font-semibold text-[var(--text-primary,#0f172a)]">
              Export Shareable Itinerary
            </h3>
            <p class="text-xs text-[var(--text-muted,#64748b)] mt-0.5">
              Generate a standalone file to read offline or print.
            </p>
          </div>
          <button
            type="button"
            disabled={exportingFormat !== null}
            onclick={() => closeExportDialog(true)}
            aria-label="Close export options"
            class="w-7 h-7 -mt-1 -mr-1 inline-flex items-center justify-center rounded-md text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] disabled:opacity-40 disabled:pointer-events-none transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)]"
          >
            <svg class="w-3.5 h-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
            </svg>
          </button>
        </div>

        <label class="flex items-center gap-2 text-xs text-[var(--text-secondary,#475569)] cursor-pointer select-none">
          <input
            type="checkbox"
            bind:checked={includeBackupIdeas}
            class="rounded border-[var(--border-strong,#cbd5e1)] accent-[var(--accent,#0f766e)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#0f766e)]"
          />
          <span>Include unscheduled backup ideas</span>
        </label>

        {#if exportError}
          <div
            role="alert"
            class="bg-[var(--danger-soft,#fef2f2)] border border-[var(--danger-border,#fecaca)] text-[var(--danger,#dc2626)] rounded-lg px-2.5 py-2 text-xs break-words"
          >
            {exportError}
          </div>
        {/if}

        <div class="grid grid-cols-2 gap-2">
          <button
            type="button"
            disabled={exportingFormat !== null}
            onclick={() => void handleExport("html")}
            class="min-h-[34px] px-3 py-2 text-xs font-medium rounded-lg bg-[var(--accent,#2563eb)] text-white hover:bg-[var(--accent-hover,#1d4ed8)] disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
          >
            {exportingFormat === "html" ? "Exporting…" : "Offline HTML"}
          </button>
          <button
            type="button"
            disabled={exportingFormat !== null}
            onclick={() => void handleExport("pdf")}
            class="min-h-[34px] px-3 py-2 text-xs font-medium rounded-lg border border-[var(--border-strong,#cbd5e1)] bg-[var(--surface-elevated,#ffffff)] text-[var(--text-secondary,#475569)] hover:text-[var(--text-primary,#0f172a)] hover:bg-[var(--surface-subtle,#f1f5f9)] disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1"
          >
            {exportingFormat === "pdf" ? "Preparing…" : "Print-Ready PDF"}
          </button>
        </div>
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
      class="w-full min-h-[36px] inline-flex items-center justify-center gap-1.5 py-2 px-3 text-xs font-semibold rounded-lg disabled:opacity-50 disabled:pointer-events-none transition-colors duration-150 motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent,#2563eb)] focus-visible:ring-offset-1 {showExportDialog
        ? 'bg-[var(--surface-subtle,#f1f5f9)] text-[var(--text-primary,#0f172a)] border border-[var(--border-strong,#cbd5e1)]'
        : 'bg-[var(--accent,#2563eb)] text-white hover:bg-[var(--accent-hover,#1d4ed8)] shadow-xs'}"
    >
      <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M8 2.5v7.5M5 5.5L8 2.5l3 3" />
        <path d="M3 10.5v2a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1v-2" />
      </svg>
      <span>Export Shareable Itinerary</span>
    </button>
  </div>
</aside>

<style>
  .schedule-tabs-scroll,
  .schedule-body-scroll {
    scrollbar-width: thin;
    scrollbar-color: rgba(120, 113, 108, 0.35) transparent;
  }
  .schedule-tabs-scroll::-webkit-scrollbar {
    height: 4px;
  }
  .schedule-body-scroll::-webkit-scrollbar {
    width: 6px;
  }
  .schedule-tabs-scroll::-webkit-scrollbar-thumb,
  .schedule-body-scroll::-webkit-scrollbar-thumb {
    background-color: rgba(120, 113, 108, 0.35);
    border-radius: 9999px;
  }
  .schedule-tabs-scroll::-webkit-scrollbar-track,
  .schedule-body-scroll::-webkit-scrollbar-track {
    background: transparent;
  }
</style>
