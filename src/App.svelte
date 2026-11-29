<script lang="ts">
  import { onMount } from "svelte";
  import type { PlatformAdapter } from "./lib/platform/adapter";
  import type {
    Card,
    CreateLinkedEntryInput,
    CreateStandaloneEntryInput,
    MoveScheduleEntryInput,
    ScheduleDay,
    TrimDaysMode,
    Trip,
    UpdateScheduleEntryInput,
  } from "./lib/domain/types";
  import Canvas from "./lib/components/Canvas.svelte";
  import ScheduleDrawer from "./lib/components/ScheduleDrawer.svelte";

  let { adapter }: { adapter: PlatformAdapter } = $props();

  let vaultPath = $state("");
  let trips = $state<Trip[]>([]);
  let activeTripId = $state<string | null>(null);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);

  let tripModalMode = $state<"create" | "edit" | null>(null);
  let formTitle = $state("");
  let formStartDate = $state("");
  let formDays = $state(3);
  let formError = $state<string | null>(null);
  let submitting = $state(false);

  let showDeleteConfirm = $state(false);
  let deleting = $state(false);

  let pendingTrimConfirm = $state<{
    id: string;
    title: string;
    startDate: string | null;
    dayCount: number;
    trimmedDayCount: number;
    trimmedEntriesCount: number;
  } | null>(null);
  let trimming = $state(false);

  let scheduleOpen = $state(false);
  let scheduleDays = $state<ScheduleDay[]>([]);
  let activeDayId = $state<string | null>(null);
  let highlightedEntryId = $state<string | null>(null);
  let highlightTimer: ReturnType<typeof setTimeout> | null = null;

  let scheduleDragState = $state<{
    card: Card;
    clientX: number;
    clientY: number;
    active: boolean;
    hoveredSectionId: string | null;
  } | null>(null);

  let activeTrip = $derived(
    trips.find((t) => t.id === activeTripId) ?? null
  );

  async function loadScheduleForTrip(tripId: string | null) {
    if (!tripId) {
      scheduleDays = [];
      activeDayId = null;
      return;
    }
    try {
      const days = await adapter.getTripScheduleDays(tripId);
      if (activeTripId !== tripId) return;
      scheduleDays = days;
      if (!days.some((d) => d.id === activeDayId)) {
        activeDayId = days[0]?.id ?? null;
      }
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    }
  }

  $effect(() => {
    void loadScheduleForTrip(activeTripId);
  });

  $effect(() => {
    if (!scheduleDragState) return;

    const handlePointerMove = (event: PointerEvent) => {
      if (!scheduleDragState) return;
      let nextHoveredSectionId = scheduleDragState.hoveredSectionId;
      if (typeof document.elementsFromPoint === "function") {
        const els = document.elementsFromPoint(event.clientX, event.clientY);
        const dayEl = els.find((el) => el.hasAttribute("data-schedule-day-id"));
        const dayId = dayEl?.getAttribute("data-schedule-day-id");
        if (dayId && dayId !== activeDayId) {
          activeDayId = dayId;
        }
        const secEl = els.find((el) => el.hasAttribute("data-schedule-section-id"));
        const secId = secEl?.getAttribute("data-schedule-section-id") ?? null;
        if (secId) {
          nextHoveredSectionId = secId;
        }
      }
      scheduleDragState = {
        ...scheduleDragState,
        clientX: event.clientX,
        clientY: event.clientY,
        active: true,
        hoveredSectionId: nextHoveredSectionId,
      };
    };

    const handlePointerUp = (event: PointerEvent) => {
      const current = scheduleDragState;
      scheduleDragState = null;
      if (!current || !current.active) return;
      let targetSectionId = current.hoveredSectionId;
      if (!targetSectionId && typeof document.elementsFromPoint === "function") {
        const els = document.elementsFromPoint(event.clientX, event.clientY);
        const secEl = els.find((el) => el.hasAttribute("data-schedule-section-id"));
        targetSectionId = secEl?.getAttribute("data-schedule-section-id") ?? null;
      }
      if (targetSectionId) {
        void handleCreateLinkedEntry({
          sectionId: targetSectionId,
          cardId: current.card.id,
        }).catch((err) => {
          errorMessage = err instanceof Error ? err.message : String(err);
        });
      }
    };

    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    return () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
    };
  });

  async function handleCreateSection(dayId: string, name: string) {
    await adapter.createSection(dayId, name);
    await loadScheduleForTrip(activeTripId);
  }

  async function handleRenameSection(sectionId: string, name: string) {
    await adapter.renameSection(sectionId, name);
    await loadScheduleForTrip(activeTripId);
  }

  async function handleReorderSections(dayId: string, sectionIds: string[]) {
    await adapter.reorderSections(dayId, sectionIds);
    await loadScheduleForTrip(activeTripId);
  }

  async function handleDeleteSection(sectionId: string) {
    await adapter.deleteSection(sectionId);
    await loadScheduleForTrip(activeTripId);
  }

  async function handleCreateStandaloneEntry(input: CreateStandaloneEntryInput) {
    await adapter.createStandaloneEntry(input);
    await loadScheduleForTrip(activeTripId);
  }

  async function handleCreateLinkedEntry(input: CreateLinkedEntryInput) {
    await adapter.createLinkedEntry(input);
    await loadScheduleForTrip(activeTripId);
  }

  function handleBadgeClick(dayId: string, entryId: string | null) {
    scheduleOpen = true;
    activeDayId = dayId;
    highlightedEntryId = entryId;
    if (highlightTimer) clearTimeout(highlightTimer);
    if (entryId) {
      highlightTimer = setTimeout(() => {
        highlightedEntryId = null;
        highlightTimer = null;
      }, 2000);
    }
  }

  async function handleUpdateScheduleEntry(input: UpdateScheduleEntryInput) {
    await adapter.updateScheduleEntry(input);
    await loadScheduleForTrip(activeTripId);
  }

  async function handleDeleteScheduleEntry(entryId: string) {
    await adapter.deleteScheduleEntry(entryId);
    await loadScheduleForTrip(activeTripId);
  }

  async function handleMoveScheduleEntry(input: MoveScheduleEntryInput) {
    await adapter.moveScheduleEntry(input);
    await loadScheduleForTrip(activeTripId);
  }

  async function handleReorderDays(tripId: string, dayIds: string[]) {
    await adapter.reorderDays(tripId, dayIds);
    await loadScheduleForTrip(activeTripId);
  }

  onMount(async () => {
    try {
      const [path, loadedTrips] = await Promise.all([
        adapter.getVaultPath(),
        adapter.listTrips(),
      ]);
      vaultPath = path;
      trips = loadedTrips;
      if (loadedTrips.length > 0) {
        activeTripId = loadedTrips[0].id;
      }
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  });

  function openCreateModal() {
    formTitle = "";
    formStartDate = "";
    formDays = 3;
    formError = null;
    tripModalMode = "create";
  }

  function openEditModal() {
    if (!activeTrip) return;
    formTitle = activeTrip.title;
    formStartDate = activeTrip.startDate ?? "";
    formDays = activeTrip.dayCount;
    formError = null;
    tripModalMode = "edit";
  }

  async function handleTripFormSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!tripModalMode) return;
    formError = null;
    submitting = true;
    try {
      if (tripModalMode === "create") {
        const created = await adapter.createTrip({
          title: formTitle,
          startDate: formStartDate.trim() || null,
          dayCount: Number(formDays),
        });
        trips = [created, ...trips];
        activeTripId = created.id;
      } else if (tripModalMode === "edit" && activeTrip) {
        const targetDays = Number(formDays);
        const trimmedTitle = formTitle.trim();
        if (!trimmedTitle) {
          throw new Error("Trip title cannot be empty");
        }
        if (targetDays < 1) {
          throw new Error("Trip must have at least 1 day");
        }

        if (targetDays < activeTrip.dayCount) {
          const trimmedEntriesCount = scheduleDays
            .slice(targetDays)
            .reduce(
              (sum, day) =>
                sum + day.sections.reduce((s, sec) => s + sec.entries.length, 0),
              0
            );
          if (trimmedEntriesCount > 0) {
            pendingTrimConfirm = {
              id: activeTrip.id,
              title: trimmedTitle,
              startDate: formStartDate.trim() || null,
              dayCount: targetDays,
              trimmedDayCount: activeTrip.dayCount - targetDays,
              trimmedEntriesCount,
            };
            tripModalMode = null;
            return;
          }
        }

        const updated = await adapter.updateTrip({
          id: activeTrip.id,
          title: formTitle,
          startDate: formStartDate.trim() || null,
          dayCount: targetDays,
        });
        trips = trips.map((t) => (t.id === updated.id ? updated : t));
        await loadScheduleForTrip(updated.id);
      }
      tripModalMode = null;
    } catch (err) {
      formError = err instanceof Error ? err.message : String(err);
    } finally {
      submitting = false;
    }
  }

  async function handleConfirmTrim(trimMode: TrimDaysMode) {
    if (!pendingTrimConfirm) return;
    trimming = true;
    try {
      const updated = await adapter.updateTrip({
        id: pendingTrimConfirm.id,
        title: pendingTrimConfirm.title,
        startDate: pendingTrimConfirm.startDate,
        dayCount: pendingTrimConfirm.dayCount,
        trimMode,
      });
      trips = trips.map((t) => (t.id === updated.id ? updated : t));
      await loadScheduleForTrip(updated.id);
      pendingTrimConfirm = null;
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
      pendingTrimConfirm = null;
    } finally {
      trimming = false;
    }
  }

  async function handleConfirmDelete() {
    if (!activeTrip) return;
    deleting = true;
    try {
      const deletedId = activeTrip.id;
      await adapter.deleteTrip(deletedId);
      const remaining = trips.filter((t) => t.id !== deletedId);
      trips = remaining;
      activeTripId = remaining.length > 0 ? remaining[0].id : null;
      showDeleteConfirm = false;
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      deleting = false;
    }
  }
</script>

<div class="h-screen w-screen flex bg-slate-50 text-slate-900 overflow-hidden">
  <aside class="w-64 shrink-0 border-r border-slate-200 bg-white flex flex-col">
    <div class="px-4 py-3 border-b border-slate-200 flex items-center justify-between">
      <span class="text-sm font-semibold tracking-tight text-slate-800">Trips</span>
      <button
        type="button"
        onclick={openCreateModal}
        class="px-2.5 py-1 text-xs font-medium rounded-md bg-blue-600 text-white hover:bg-blue-700 transition"
      >
        + New Trip
      </button>
    </div>

    <nav class="flex-1 overflow-y-auto p-2 space-y-1" aria-label="Trips">
      {#if !loading && trips.length === 0}
        <p class="px-2 py-4 text-xs text-slate-400 text-center">No Trips yet</p>
      {:else}
        {#each trips as trip (trip.id)}
          <button
            type="button"
            onclick={() => (activeTripId = trip.id)}
            class="w-full text-left px-3 py-2 rounded-lg text-sm transition {trip.id === activeTripId
              ? 'bg-blue-50 text-blue-700 font-medium'
              : 'text-slate-700 hover:bg-slate-100'}"
          >
            <div class="truncate">{trip.title}</div>
            <div class="text-xs text-slate-400 mt-0.5">
              {trip.dayCount} {trip.dayCount === 1 ? "day" : "days"}{trip.startDate ? ` · ${trip.startDate}` : ""}
            </div>
          </button>
        {/each}
      {/if}
    </nav>

    <div class="px-3 py-2.5 border-t border-slate-200 bg-slate-50">
      <div class="text-[11px] font-medium text-slate-500 uppercase tracking-wider">Vault</div>
      <div class="text-xs text-slate-600 truncate mt-0.5" title={vaultPath}>
        {vaultPath || "Initializing…"}
      </div>
    </div>
  </aside>

  <main class="flex-1 flex flex-col min-w-0">
    {#if errorMessage}
      <div class="m-4 p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
        {errorMessage}
      </div>
    {/if}

    {#if loading}
      <div class="flex-1 flex items-center justify-center text-sm text-slate-500">
        Loading Vault…
      </div>
    {:else if activeTrip}
      <header class="h-14 px-5 border-b border-slate-200 bg-white flex items-center justify-between shrink-0 gap-4">
        <div class="min-w-0">
          <h1 class="text-base font-semibold text-slate-900 truncate">{activeTrip.title}</h1>
          <p class="text-xs text-slate-500">
            {activeTrip.dayCount} {activeTrip.dayCount === 1 ? "day" : "days"}{activeTrip.startDate
              ? ` · Starts ${activeTrip.startDate}`
              : " · Flexible dates"}
          </p>
        </div>

        <div class="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onclick={() => (scheduleOpen = !scheduleOpen)}
            aria-expanded={scheduleOpen}
            class="px-3 py-1.5 text-xs font-medium rounded-lg border transition {scheduleOpen
              ? 'border-blue-300 bg-blue-50 text-blue-700'
              : 'border-slate-300 text-slate-700 bg-white hover:bg-slate-50'}"
          >
            Schedule
          </button>
          <button
            type="button"
            onclick={openEditModal}
            class="px-3 py-1.5 text-xs font-medium rounded-lg border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
          >
            Edit Trip
          </button>
          <button
            type="button"
            onclick={() => (showDeleteConfirm = true)}
            class="px-3 py-1.5 text-xs font-medium rounded-lg border border-red-200 text-red-600 bg-white hover:bg-red-50 transition"
          >
            Delete Trip
          </button>
        </div>
      </header>

      <div class="flex-1 flex min-h-0 overflow-hidden">
        <Canvas
          trip={activeTrip}
          {adapter}
          days={scheduleDays}
          onCreateLinkedEntry={handleCreateLinkedEntry}
          onBadgeClick={handleBadgeClick}
          onScheduleChanged={() => loadScheduleForTrip(activeTripId)}
          onStartScheduleDrag={(card, clientX, clientY) => {
            scheduleDragState = {
              card,
              clientX,
              clientY,
              active: false,
              hoveredSectionId: null,
            };
          }}
          onTripUpdated={(updated) => {
            trips = trips.map((t) => (t.id === updated.id ? updated : t));
          }}
          onError={(msg) => {
            errorMessage = msg;
          }}
        />

        {#if scheduleOpen}
          <ScheduleDrawer
            trip={activeTrip}
            days={scheduleDays}
            {activeDayId}
            {highlightedEntryId}
            isScheduleDragging={scheduleDragState?.active ?? false}
            scheduleDropSectionId={scheduleDragState?.hoveredSectionId ?? null}
            onScheduleDragHoverDay={(dayId) => {
              if (scheduleDragState) activeDayId = dayId;
            }}
            onScheduleDragHoverSection={(sectionId) => {
              if (scheduleDragState) {
                scheduleDragState = {
                  ...scheduleDragState,
                  hoveredSectionId: sectionId,
                };
              }
            }}
            onScheduleDragDropSection={async (sectionId) => {
              if (!scheduleDragState) return;
              const cardId = scheduleDragState.card.id;
              scheduleDragState = null;
              await handleCreateLinkedEntry({ sectionId, cardId });
            }}
            onSelectDay={(id) => (activeDayId = id)}
            onClose={() => (scheduleOpen = false)}
            onReorderDays={handleReorderDays}
            onCreateSection={handleCreateSection}
            onRenameSection={handleRenameSection}
            onReorderSections={handleReorderSections}
            onDeleteSection={handleDeleteSection}
            onCreateStandaloneEntry={handleCreateStandaloneEntry}
            onUpdateScheduleEntry={handleUpdateScheduleEntry}
            onDeleteScheduleEntry={handleDeleteScheduleEntry}
            onMoveScheduleEntry={handleMoveScheduleEntry}
            onExportHtml={async (includeBackupIdeas) => {
              const slug = activeTrip.title
                .trim()
                .toLowerCase()
                .replace(/[^a-z0-9]+/g, "-")
                .replace(/^-|-$/g, "");
              await adapter.saveItineraryHtml({
                tripId: activeTrip.id,
                includeBackupIdeas,
                defaultFilename: `${slug || "itinerary"}.html`,
              });
            }}
            onExportPdf={async (includeBackupIdeas) => {
              await adapter.printItineraryPdf({
                tripId: activeTrip.id,
                includeBackupIdeas,
              });
            }}
          />
        {/if}
      </div>
    {:else}
      <div class="flex-1 flex flex-col items-center justify-center p-8 text-center">
        <h2 class="text-lg font-semibold text-slate-800">Welcome to Trip Planner</h2>
        <p class="text-sm text-slate-500 mt-1 max-w-sm">
          Create your first Trip to start collecting inspiration on the Canvas and building your Schedule.
        </p>
        <button
          type="button"
          onclick={openCreateModal}
          class="mt-4 px-4 py-2 text-sm font-medium rounded-lg bg-blue-600 text-white hover:bg-blue-700 transition"
        >
          Create First Trip
        </button>
      </div>
    {/if}
  </main>
</div>

{#if tripModalMode}
  <div
    class="fixed inset-0 z-50 bg-slate-900/40 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="trip-modal-heading"
  >
    <form
      onsubmit={handleTripFormSubmit}
      class="w-full max-w-md rounded-xl bg-white shadow-xl border border-slate-200 p-5 space-y-4"
    >
      <h2 id="trip-modal-heading" class="text-base font-semibold text-slate-900">
        {tripModalMode === "create" ? "New Trip" : "Edit Trip"}
      </h2>

      {#if formError}
        <p class="text-xs text-red-600 bg-red-50 border border-red-200 rounded-md px-3 py-2">
          {formError}
        </p>
      {/if}

      <div class="space-y-1">
        <label for="trip-form-title" class="block text-xs font-medium text-slate-700">
          Trip Title
        </label>
        <input
          id="trip-form-title"
          type="text"
          bind:value={formTitle}
          placeholder="e.g. Siquijor Island"
          required
          class="w-full px-3 py-2 text-sm rounded-lg border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
        />
      </div>

      <div class="grid grid-cols-2 gap-3">
        <div class="space-y-1">
          <label for="trip-form-start" class="block text-xs font-medium text-slate-700">
            Start Date (optional)
          </label>
          <input
            id="trip-form-start"
            type="date"
            bind:value={formStartDate}
            class="w-full px-3 py-2 text-sm rounded-lg border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
          />
        </div>

        <div class="space-y-1">
          <label for="trip-form-days" class="block text-xs font-medium text-slate-700">
            Days
          </label>
          <input
            id="trip-form-days"
            type="number"
            min="1"
            max="60"
            bind:value={formDays}
            class="w-full px-3 py-2 text-sm rounded-lg border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
          />
        </div>
      </div>

      <div class="flex justify-end gap-2 pt-2">
        <button
          type="button"
          onclick={() => (tripModalMode = null)}
          class="px-3 py-1.5 text-sm rounded-lg border border-slate-300 text-slate-700 hover:bg-slate-50"
        >
          Cancel
        </button>
        <button
          type="submit"
          disabled={submitting}
          class="px-3.5 py-1.5 text-sm font-medium rounded-lg bg-blue-600 text-white hover:bg-blue-700 disabled:opacity-50"
        >
          {tripModalMode === "create" ? "Create Trip" : "Save Changes"}
        </button>
      </div>
    </form>
  </div>
{/if}

{#if showDeleteConfirm && activeTrip}
  <div
    class="fixed inset-0 z-50 bg-slate-900/40 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="delete-trip-heading"
  >
    <div class="w-full max-w-md rounded-xl bg-white shadow-xl border border-slate-200 p-5 space-y-4">
      <h2 id="delete-trip-heading" class="text-base font-semibold text-slate-900">
        Delete Trip
      </h2>
      <p class="text-sm text-slate-600">
        Delete <span class="font-medium text-slate-900">"{activeTrip.title}"</span>? This will permanently remove the Trip, its Schedule, and all saved media from your Vault.
      </p>
      <div class="flex justify-end gap-2 pt-2">
        <button
          type="button"
          onclick={() => (showDeleteConfirm = false)}
          class="px-3 py-1.5 text-sm rounded-lg border border-slate-300 text-slate-700 hover:bg-slate-50"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={handleConfirmDelete}
          disabled={deleting}
          class="px-3.5 py-1.5 text-sm font-medium rounded-lg bg-red-600 text-white hover:bg-red-700 disabled:opacity-50"
        >
          Confirm Delete
        </button>
      </div>
    </div>
  </div>
{/if}

{#if scheduleDragState?.active}
  <div
    data-testid="schedule-drag-ghost"
    class="fixed z-50 pointer-events-none px-3 py-1.5 rounded-full bg-blue-600 text-white text-xs font-medium shadow-lg"
    style="left: {scheduleDragState.clientX + 12}px; top: {scheduleDragState.clientY + 12}px;"
  >
    {scheduleDragState.card.title ?? scheduleDragState.card.sourceUrl ?? "Card"}
  </div>
{/if}

{#if pendingTrimConfirm}
  <div
    class="fixed inset-0 z-50 bg-slate-900/40 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="trim-days-heading"
  >
    <div class="w-full max-w-md rounded-xl bg-white shadow-xl border border-slate-200 p-5 space-y-4">
      <h2 id="trim-days-heading" class="text-base font-semibold text-slate-900">
        Trim Trip Days
      </h2>
      <p class="text-sm text-slate-600">
        Shortening this Trip removes {pendingTrimConfirm.trimmedDayCount}
        {pendingTrimConfirm.trimmedDayCount === 1 ? "day" : "days"} containing
        <span class="font-medium text-slate-900">
          {pendingTrimConfirm.trimmedEntriesCount}
          {pendingTrimConfirm.trimmedEntriesCount === 1
            ? "Schedule Entry"
            : "Schedule Entries"}
        </span>.
        Would you like to move them into Day {pendingTrimConfirm.dayCount}'s All-Day Section or delete them?
      </p>
      <div class="flex flex-wrap justify-end gap-2 pt-2">
        <button
          type="button"
          onclick={() => (pendingTrimConfirm = null)}
          disabled={trimming}
          class="px-3 py-1.5 text-sm rounded-lg border border-slate-300 text-slate-700 hover:bg-slate-50"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={() => handleConfirmTrim("delete_entries")}
          disabled={trimming}
          class="px-3 py-1.5 text-sm font-medium rounded-lg border border-red-200 text-red-600 hover:bg-red-50 disabled:opacity-50"
        >
          Delete Entries
        </button>
        <button
          type="button"
          onclick={() => handleConfirmTrim("move_to_last_day_all_day")}
          disabled={trimming}
          class="px-3.5 py-1.5 text-sm font-medium rounded-lg bg-blue-600 text-white hover:bg-blue-700 disabled:opacity-50"
        >
          Move to Last Day's All-Day
        </button>
      </div>
    </div>
  </div>
{/if}
