<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { ScheduleDay, ScheduleEntry, Section } from "../domain/types";
  import { formatDayTabLabel } from "../domain/scheduleFormat";
  import { useVault } from "../state/vaultContext";

  const QUICK_PICK_SECTIONS = ["Morning", "Afternoon", "Evening"] as const;

  const vault = useVault();
  let trip = $derived(vault.activeTrip!);
  let days = $derived(vault.scheduleDays);
  let activeDayId = $derived(vault.activeDayId);
  let highlightedEntryId = $derived(vault.highlightedEntryId);
  let isScheduleDragging = $derived(vault.scheduleDrag?.active ?? false);
  let scheduleDropSectionId = $derived(vault.scheduleDrag?.hoveredSectionId ?? null);
  const onScheduleDragHoverDay = (dayId: string) => { if (vault.scheduleDrag) vault.activeDayId = dayId; };
  const onScheduleDragHoverSection = (sectionId: string | null) => vault.updateScheduleDrag({ hoveredSectionId: sectionId });
  const onScheduleDragDropSection = (sectionId: string) => vault.commitScheduleDrag(sectionId);
  const onSelectDay = (dayId: string) => { vault.activeDayId = dayId; };
  const onClose = () => { vault.scheduleOpen = false; };
  const onReorderDays = (tripId: string, dayIds: string[]) => vault.reorderDays(tripId, dayIds);
  const onCreateSection = (dayId: string, name: string) => vault.createSection(dayId, name);
  const onRenameSection = (sectionId: string, name: string) => vault.renameSection(sectionId, name);
  const onReorderSections = (dayId: string, sectionIds: string[]) => vault.reorderSections(dayId, sectionIds);
  const onDeleteSection = (sectionId: string) => vault.deleteSection(sectionId);
  const onCreateStandaloneEntry = vault.createStandaloneEntry.bind(vault);
  const onUpdateScheduleEntry = vault.updateScheduleEntry.bind(vault);
  const onDeleteScheduleEntry = vault.deleteScheduleEntry.bind(vault);
  const onMoveScheduleEntry = vault.moveScheduleEntry.bind(vault);
  const onExportHtml = (includeBackupIdeas: boolean) => vault.saveItineraryHtml(includeBackupIdeas).then(() => {});
  const onExportPdf = (includeBackupIdeas: boolean) => vault.printItineraryPdf(includeBackupIdeas);

  let activeDay = $derived(
    days.find((d) => d.id === activeDayId) ?? days[0] ?? null
  );

  let showAddSection = $state(false);
  let newSectionName = $state("");
  let sectionError = $state<string | null>(null);

  let editingSectionId = $state<string | null>(null);
  let editingSectionName = $state("");

  let addingEntrySectionId = $state<string | null>(null);
  let newEntryTitle = $state("");
  let newEntryNotes = $state("");

  let editingEntryId = $state<string | null>(null);
  let editingEntryIsLinked = $state(false);
  let editEntryTitle = $state("");
  let editEntryNotes = $state("");

  let draggedEntryId = $state<string | null>(null);
  let draggedDayId = $state<string | null>(null);
  let dropTargetId = $state<string | null>(null);

  let showExportDialog = $state(false);
  let includeBackupIdeas = $state(false);
  let exportingFormat = $state<"html" | "pdf" | null>(null);
  let exportError = $state<string | null>(null);

  $effect(() => {
    const isBusy =
      editingSectionId !== null ||
      editingEntryId !== null ||
      addingEntrySectionId !== null ||
      showAddSection ||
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
        await onExportHtml(includeBackupIdeas);
      } else {
        await onExportPdf(includeBackupIdeas);
      }
      showExportDialog = false;
    } catch (err) {
      exportError = err instanceof Error ? err.message : String(err);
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

  async function handleCreateSection(name: string) {
    if (!activeDay) return;
    sectionError = null;
    try {
      await onCreateSection(activeDay.id, name);
      newSectionName = "";
      showAddSection = false;
    } catch (err) {
      sectionError = err instanceof Error ? err.message : String(err);
    }
  }

  function startRename(section: Section) {
    editingSectionId = section.id;
    editingSectionName = section.name;
    sectionError = null;
  }

  async function submitRename(sectionId: string) {
    sectionError = null;
    try {
      await onRenameSection(sectionId, editingSectionName);
      editingSectionId = null;
      editingSectionName = "";
    } catch (err) {
      sectionError = err instanceof Error ? err.message : String(err);
    }
  }

  async function moveSection(sectionIndex: number, direction: -1 | 1) {
    if (!activeDay) return;
    const targetIndex = sectionIndex + direction;
    if (targetIndex < 1 || targetIndex >= activeDay.sections.length) return;
    const ids = activeDay.sections.map((s) => s.id);
    const [moved] = ids.splice(sectionIndex, 1);
    ids.splice(targetIndex, 0, moved);
    await onReorderSections(activeDay.id, ids);
  }

  function openAddEntry(sectionId: string) {
    addingEntrySectionId = sectionId;
    newEntryTitle = "";
    newEntryNotes = "";
    sectionError = null;
  }

  async function submitAddEntry(sectionId: string) {
    sectionError = null;
    try {
      await onCreateStandaloneEntry({
        sectionId,
        title: newEntryTitle,
        notes: newEntryNotes.trim() || null,
      });
      addingEntrySectionId = null;
      newEntryTitle = "";
      newEntryNotes = "";
    } catch (err) {
      sectionError = err instanceof Error ? err.message : String(err);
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
    editingEntryId = entry.id;
    editingEntryIsLinked = entry.cardId !== null;
    editEntryTitle = entry.title ?? "";
    editEntryNotes = entry.notes ?? "";
    sectionError = null;
  }

  async function submitEditEntry(entryId: string) {
    sectionError = null;
    try {
      await onUpdateScheduleEntry({
        id: entryId,
        title: editingEntryIsLinked ? null : editEntryTitle,
        notes: editEntryNotes.trim() || null,
      });
      editingEntryId = null;
    } catch (err) {
      sectionError = err instanceof Error ? err.message : String(err);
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
    if (!entryId) return;
    await onMoveScheduleEntry({
      entryId,
      targetSectionId,
      targetIndex,
    });
  }

  async function handleDropOnSection(event: DragEvent, section: Section) {
    event.preventDefault();
    event.stopPropagation();
    const entryId =
      draggedEntryId ?? event.dataTransfer?.getData("text/plain") ?? null;
    draggedEntryId = null;
    dropTargetId = null;
    if (!entryId) return;
    await onMoveScheduleEntry({
      entryId,
      targetSectionId: section.id,
      targetIndex: section.entries.length,
    });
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
      const fromIdx = days.findIndex((d) => d.id === sourceDayId);
      const toIdx = days.findIndex((d) => d.id === day.id);
      if (fromIdx === -1 || toIdx === -1 || fromIdx === toIdx) return;
      const reorderedIds = days.map((d) => d.id);
      const [moved] = reorderedIds.splice(fromIdx, 1);
      reorderedIds.splice(toIdx, 0, moved);
      await onReorderDays(trip.id, reorderedIds);
      return;
    }

    const entryId =
      draggedEntryId ?? event.dataTransfer?.getData("text/plain") ?? null;
    draggedEntryId = null;
    draggedDayId = null;
    dropTargetId = null;
    if (!entryId) return;
    const allDay = day.sections.find((s) => s.isDefaultAllDay) ?? day.sections[0];
    if (!allDay) return;
    await onMoveScheduleEntry({
      entryId,
      targetSectionId: allDay.id,
      targetIndex: allDay.entries.length,
    });
  }

  async function handleQuickMove(entryId: string, targetSectionId: string) {
    if (!targetSectionId) return;
    let targetLen = 0;
    for (const day of days) {
      const sec = day.sections.find((s) => s.id === targetSectionId);
      if (sec) {
        targetLen = sec.entries.length;
        break;
      }
    }
    await onMoveScheduleEntry({
      entryId,
      targetSectionId,
      targetIndex: targetLen,
    });
  }
</script>

<aside
  aria-label="Schedule"
  class="w-96 shrink-0 border-l border-slate-200 bg-white flex flex-col h-full"
>
  <div class="px-4 py-3 border-b border-slate-200 flex items-center justify-between gap-2">
    <div>
      <h2 class="text-sm font-semibold text-slate-900">Schedule</h2>
      <p class="text-[11px] text-slate-500">
        {days.length} {days.length === 1 ? "day" : "days"}
      </p>
    </div>
    <button
      type="button"
      onclick={onClose}
      aria-label="Close Schedule"
      class="px-2 py-1 text-xs font-medium rounded-md text-slate-500 hover:text-slate-800 hover:bg-slate-100 transition"
    >
      Collapse
    </button>
  </div>

  <div
    role="tablist"
    aria-label="Schedule Days"
    class="px-3 py-2 border-b border-slate-200 flex items-center gap-1.5 overflow-x-auto bg-slate-50/70"
  >
    {#each days as day, idx (day.id)}
      {@const isSelected = activeDay?.id === day.id}
      <button
        type="button"
        role="tab"
        aria-selected={isSelected}
        data-schedule-day-id={day.id}
        onpointerenter={() => {
          if (isScheduleDragging) onScheduleDragHoverDay?.(day.id);
        }}
        draggable="true"
        ondragstart={(e) => handleDayDragStart(e, day.id)}
        ondragend={handleDragEnd}
        onclick={() => {
          onSelectDay(day.id);
          showAddSection = false;
          editingSectionId = null;
          addingEntrySectionId = null;
          sectionError = null;
        }}
        ondragover={(e) => {
          e.preventDefault();
          dropTargetId = day.id;
        }}
        ondragleave={() => {
          if (dropTargetId === day.id) dropTargetId = null;
        }}
        ondrop={(e) => void handleDropOnDayTab(e, day)}
        class="px-2.5 py-1.5 rounded-md text-xs font-medium whitespace-nowrap transition {dropTargetId === day.id
          ? 'ring-2 ring-blue-500 bg-blue-50 text-blue-700'
          : isSelected
            ? 'bg-blue-600 text-white shadow-xs'
            : 'bg-white text-slate-700 border border-slate-200 hover:bg-slate-100'}"
      >
        {formatDayTabLabel(idx, trip.startDate)}
      </button>
    {/each}
  </div>

  <div class="flex-1 overflow-y-auto p-3 space-y-3">
    {#if sectionError}
      <p class="text-xs text-red-600 bg-red-50 border border-red-200 rounded-md px-2.5 py-1.5">
        {sectionError}
      </p>
    {/if}

    {#if activeDay}
      {#each activeDay.sections as section, secIdx (section.id)}
        <section
          aria-label={section.name}
          data-schedule-section-id={section.id}
          onpointerenter={() => {
            if (isScheduleDragging) onScheduleDragHoverSection?.(section.id);
          }}
          onpointerleave={() => {
            if (isScheduleDragging && scheduleDropSectionId === section.id) {
              onScheduleDragHoverSection?.(null);
            }
          }}
          onpointerup={() => {
            if (isScheduleDragging) void onScheduleDragDropSection?.(section.id);
          }}
          ondragover={(e) => {
            e.preventDefault();
            dropTargetId = section.id;
          }}
          ondragleave={() => {
            if (dropTargetId === section.id) dropTargetId = null;
          }}
          ondrop={(e) => void handleDropOnSection(e, section)}
          class="rounded-xl border p-3 space-y-2 transition {dropTargetId === section.id || scheduleDropSectionId === section.id
            ? 'border-blue-400 bg-blue-50/50 ring-2 ring-blue-300/50'
            : 'border-slate-200 bg-slate-50/60'}"
        >
          <div class="flex items-center justify-between gap-2">
            {#if editingSectionId === section.id}
              <form
                onsubmit={(e) => {
                  e.preventDefault();
                  void submitRename(section.id);
                }}
                class="flex-1 flex items-center gap-1.5"
              >
                <input
                  type="text"
                  aria-label="Rename section"
                  bind:value={editingSectionName}
                  class="flex-1 px-2 py-1 text-xs rounded border border-slate-300 bg-white focus:outline-none focus:ring-2 focus:ring-blue-500"
                />
                <button
                  type="submit"
                  class="px-2 py-1 text-[11px] font-medium rounded bg-blue-600 text-white hover:bg-blue-700"
                >
                  Save
                </button>
                <button
                  type="button"
                  onclick={() => (editingSectionId = null)}
                  class="px-2 py-1 text-[11px] rounded border border-slate-300 text-slate-600 hover:bg-slate-100"
                >
                  Cancel
                </button>
              </form>
            {:else}
              <h3 class="text-xs font-semibold uppercase tracking-wider text-slate-700">
                {section.name}
              </h3>

              {#if !section.isDefaultAllDay}
                <div class="flex items-center gap-1">
                  <button
                    type="button"
                    aria-label={`Move section ${section.name} up`}
                    disabled={secIdx <= 1}
                    onclick={() => void moveSection(secIdx, -1)}
                    class="px-1.5 py-0.5 text-[11px] rounded border border-slate-200 bg-white text-slate-600 hover:bg-slate-100 disabled:opacity-40"
                  >
                    ↑
                  </button>
                  <button
                    type="button"
                    aria-label={`Move section ${section.name} down`}
                    disabled={secIdx >= activeDay.sections.length - 1}
                    onclick={() => void moveSection(secIdx, 1)}
                    class="px-1.5 py-0.5 text-[11px] rounded border border-slate-200 bg-white text-slate-600 hover:bg-slate-100 disabled:opacity-40"
                  >
                    ↓
                  </button>
                  <button
                    type="button"
                    aria-label={`Rename section ${section.name}`}
                    onclick={() => startRename(section)}
                    class="px-1.5 py-0.5 text-[11px] rounded border border-slate-200 bg-white text-slate-600 hover:bg-slate-100"
                  >
                    Rename
                  </button>
                  <button
                    type="button"
                    aria-label={`Delete section ${section.name}`}
                    onclick={() => void onDeleteSection(section.id)}
                    class="px-1.5 py-0.5 text-[11px] rounded border border-red-200 bg-white text-red-600 hover:bg-red-50"
                  >
                    Delete
                  </button>
                </div>
              {/if}
            {/if}
          </div>

          {#if section.entries.length === 0}
            <p class="text-xs text-slate-400 italic">No entries yet</p>
          {:else}
            <ul class="space-y-1.5">
              {#each section.entries as entry, entryIdx (entry.id)}
                {@const displayTitle = getEntryDisplayTitle(entry)}
                {@const isHighlighted = highlightedEntryId === entry.id}
                <li
                  aria-label={displayTitle || "Schedule entry"}
                  data-highlighted={isHighlighted ? "true" : undefined}
                  draggable="true"
                  ondragstart={(e) => handleEntryDragStart(e, entry.id)}
                  ondragend={handleDragEnd}
                  ondragover={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                  }}
                  ondrop={(e) => void handleDropOnEntry(e, section.id, entryIdx)}
                  class="rounded-lg border px-2.5 py-2 shadow-2xs cursor-grab active:cursor-grabbing transition {isHighlighted
                    ? 'border-blue-500 bg-blue-50/50 ring-2 ring-blue-400'
                    : 'bg-white border-slate-200'}"
                >
                  {#if editingEntryId === entry.id}
                    <form
                      onsubmit={(e) => {
                        e.preventDefault();
                        void submitEditEntry(entry.id);
                      }}
                      class="space-y-1.5"
                    >
                      {#if !editingEntryIsLinked}
                        <input
                          type="text"
                          aria-label="Edit entry title"
                          bind:value={editEntryTitle}
                          class="w-full px-2 py-1 text-xs rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
                        />
                      {/if}
                      <input
                        type="text"
                        aria-label="Edit entry notes"
                        bind:value={editEntryNotes}
                        placeholder={editingEntryIsLinked ? "Per-entry note…" : "Optional notes…"}
                        class="w-full px-2 py-1 text-xs rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
                      />
                      <div class="flex justify-end gap-1.5">
                        <button
                          type="button"
                          onclick={() => (editingEntryId = null)}
                          class="px-2 py-1 text-[11px] rounded border border-slate-300 text-slate-600 hover:bg-slate-100"
                        >
                          Cancel
                        </button>
                        <button
                          type="submit"
                          class="px-2 py-1 text-[11px] font-medium rounded bg-blue-600 text-white hover:bg-blue-700"
                        >
                          Save Entry
                        </button>
                      </div>
                    </form>
                  {:else}
                    <div class="flex items-start justify-between gap-2">
                      <div class="min-w-0">
                        <div class="text-xs font-medium text-slate-800">{displayTitle}</div>
                        {#if entry.linkedCard?.notes}
                          <p class="text-[11px] text-slate-500 mt-0.5">{entry.linkedCard.notes}</p>
                        {/if}
                        {#if entry.notes}
                          <p class="text-[11px] text-blue-700 mt-0.5">{entry.notes}</p>
                        {/if}
                      </div>

                      <div class="flex items-center gap-1 shrink-0">
                        <button
                          type="button"
                          aria-label={`Edit entry ${displayTitle}`}
                          onclick={() => startEditEntry(entry)}
                          class="px-1.5 py-0.5 text-[11px] rounded border border-slate-200 text-slate-600 hover:bg-slate-100"
                        >
                          Edit
                        </button>
                        <button
                          type="button"
                          aria-label={`Delete entry ${displayTitle}`}
                          onclick={() => void onDeleteScheduleEntry(entry.id)}
                          class="px-1.5 py-0.5 text-[11px] rounded border border-red-200 text-red-600 hover:bg-red-50"
                        >
                          Delete
                        </button>
                      </div>
                    </div>

                    <div class="mt-1.5 flex items-center justify-end">
                      <select
                        aria-label={`Move entry ${displayTitle} to`}
                        value=""
                        onchange={(e) => {
                          const target = e.currentTarget.value;
                          e.currentTarget.value = "";
                          void handleQuickMove(entry.id, target);
                        }}
                        class="text-[11px] text-slate-500 bg-slate-50 border border-slate-200 rounded px-1.5 py-0.5 focus:outline-none focus:ring-1 focus:ring-blue-500"
                      >
                        <option value="" disabled>Move to…</option>
                        {#each days as d, dIdx (d.id)}
                          {#each d.sections as s (s.id)}
                            {#if s.id !== section.id}
                              <option value={s.id}>
                                {formatDayTabLabel(dIdx, trip.startDate)} · {s.name}
                              </option>
                            {/if}
                          {/each}
                        {/each}
                      </select>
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
              class="rounded-lg border border-slate-200 bg-white p-2 space-y-1.5"
            >
              <input
                type="text"
                aria-label="Entry title"
                bind:value={newEntryTitle}
                placeholder="e.g. Flight arrives 10:30am"
                class="w-full px-2 py-1 text-xs rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
              />
              <input
                type="text"
                aria-label="Entry notes"
                bind:value={newEntryNotes}
                placeholder="Optional notes…"
                class="w-full px-2 py-1 text-xs rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
              />
              <div class="flex justify-end gap-1.5">
                <button
                  type="button"
                  onclick={() => (addingEntrySectionId = null)}
                  class="px-2 py-1 text-[11px] rounded border border-slate-300 text-slate-600 hover:bg-slate-100"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  class="px-2 py-1 text-[11px] font-medium rounded bg-blue-600 text-white hover:bg-blue-700"
                >
                  Add Entry
                </button>
              </div>
            </form>
          {:else}
            <button
              type="button"
              aria-label={`Add entry to ${section.name}`}
              onclick={() => openAddEntry(section.id)}
              class="w-full py-1 text-[11px] font-medium rounded-md border border-dashed border-slate-300 text-slate-600 hover:border-blue-400 hover:text-blue-700 hover:bg-white transition"
            >
              + Add Entry
            </button>
          {/if}
        </section>
      {/each}

      {#if showAddSection}
        <div class="rounded-xl border border-dashed border-slate-300 bg-slate-50 p-3 space-y-2.5">
          {#if availableQuickPicks.length > 0}
            <div class="flex flex-wrap gap-1.5">
              {#each availableQuickPicks as chip (chip)}
                <button
                  type="button"
                  onclick={() => void handleCreateSection(chip)}
                  class="px-2.5 py-1 text-xs font-medium rounded-full bg-white border border-slate-300 text-slate-700 hover:border-blue-400 hover:text-blue-700 transition"
                >
                  {chip}
                </button>
              {/each}
            </div>
          {/if}

          <form
            onsubmit={(e) => {
              e.preventDefault();
              void handleCreateSection(newSectionName);
            }}
            class="flex items-center gap-1.5"
          >
            <input
              type="text"
              aria-label="New section name"
              bind:value={newSectionName}
              placeholder="Custom section name…"
              class="flex-1 px-2.5 py-1.5 text-xs rounded-lg border border-slate-300 bg-white focus:outline-none focus:ring-2 focus:ring-blue-500"
            />
            <button
              type="submit"
              class="px-2.5 py-1.5 text-xs font-medium rounded-lg bg-blue-600 text-white hover:bg-blue-700"
            >
              Add Section
            </button>
            <button
              type="button"
              onclick={() => {
                showAddSection = false;
                sectionError = null;
              }}
              class="px-2 py-1.5 text-xs rounded-lg border border-slate-300 text-slate-600 hover:bg-slate-100"
            >
              Cancel
            </button>
          </form>
        </div>
      {:else}
        <button
          type="button"
          onclick={() => {
            showAddSection = true;
            sectionError = null;
          }}
          class="w-full py-2 text-xs font-medium rounded-xl border border-dashed border-slate-300 text-slate-600 hover:border-blue-400 hover:text-blue-700 hover:bg-blue-50/40 transition"
        >
          + Add Section
        </button>
      {/if}
    {/if}
  </div>

  <div class="relative px-4 py-3 border-t border-slate-200 bg-slate-50/80">
    {#if showExportDialog}
      <div
        role="dialog"
        aria-label="Export Shareable Itinerary"
        class="mb-3 p-3 rounded-xl border border-slate-200 bg-white shadow-lg space-y-3"
      >
        <div class="flex items-center justify-between">
          <h3 class="text-xs font-semibold text-slate-900">Export Shareable Itinerary</h3>
          <button
            type="button"
            onclick={() => {
              showExportDialog = false;
              exportError = null;
            }}
            aria-label="Close export options"
            class="text-xs text-slate-400 hover:text-slate-700"
          >
            ✕
          </button>
        </div>

        <label class="flex items-center gap-2 text-xs text-slate-700 cursor-pointer select-none">
          <input
            type="checkbox"
            bind:checked={includeBackupIdeas}
            class="rounded border-slate-300 text-blue-600 focus:ring-blue-500"
          />
          <span>Include unscheduled backup ideas</span>
        </label>

        {#if exportError}
          <p class="text-xs text-red-600">{exportError}</p>
        {/if}

        <div class="grid grid-cols-2 gap-2">
          <button
            type="button"
            disabled={exportingFormat !== null}
            onclick={() => void handleExport("html")}
            class="px-3 py-2 text-xs font-medium rounded-lg bg-blue-600 text-white hover:bg-blue-700 disabled:opacity-50 transition"
          >
            {exportingFormat === "html" ? "Exporting…" : "Offline HTML"}
          </button>
          <button
            type="button"
            disabled={exportingFormat !== null}
            onclick={() => void handleExport("pdf")}
            class="px-3 py-2 text-xs font-medium rounded-lg border border-slate-300 bg-white text-slate-700 hover:bg-slate-50 disabled:opacity-50 transition"
          >
            {exportingFormat === "pdf" ? "Preparing…" : "Print-Ready PDF"}
          </button>
        </div>
      </div>
    {/if}

    <button
      type="button"
      onclick={() => {
        showExportDialog = !showExportDialog;
        exportError = null;
      }}
      class="w-full py-2 px-3 text-xs font-semibold rounded-lg bg-blue-600 text-white hover:bg-blue-700 shadow-xs transition"
    >
      Export Shareable Itinerary
    </button>
  </div>
</aside>
