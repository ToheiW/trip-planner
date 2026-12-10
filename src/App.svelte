<script lang="ts">
  import { onMount } from "svelte";
  import type { FrontendServices } from "./lib/platform/adapter";
  import type { TrimDaysMode } from "./lib/domain/types";
  import Canvas from "./lib/components/Canvas.svelte";
  import SchedulePanel from "./lib/components/SchedulePanel.svelte";
  import { VaultState } from "./lib/state/VaultState.svelte";
  import { setVaultContext } from "./lib/state/vaultContext";

  let { adapter }: { adapter: FrontendServices } = $props();
  // svelte-ignore state_referenced_locally
  const vault = setVaultContext(new VaultState(adapter));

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

  $effect(() => {
    if (!vault.scheduleDrag) return;

    const handlePointerMove = (event: PointerEvent) => {
      if (!vault.scheduleDrag) return;
      let nextHoveredSectionId = vault.scheduleDrag.hoveredSectionId;
      if (typeof document.elementsFromPoint === "function") {
        const els = document.elementsFromPoint(event.clientX, event.clientY);
        const dayEl = els.find((el) => el.hasAttribute("data-schedule-day-id"));
        const dayId = dayEl?.getAttribute("data-schedule-day-id");
        if (dayId && dayId !== vault.activeDayId) vault.activeDayId = dayId;
        const secEl = els.find((el) => el.hasAttribute("data-schedule-section-id"));
        const secId = secEl?.getAttribute("data-schedule-section-id") ?? null;
        if (secId) nextHoveredSectionId = secId;
      }
      vault.updateScheduleDrag({
        clientX: event.clientX,
        clientY: event.clientY,
        active: true,
        hoveredSectionId: nextHoveredSectionId,
      });
    };

    const handlePointerUp = (event: PointerEvent) => {
      const current = vault.scheduleDrag;
      if (!current || !current.active) return;
      let targetSectionId = current.hoveredSectionId;
      if (!targetSectionId && typeof document.elementsFromPoint === "function") {
        const els = document.elementsFromPoint(event.clientX, event.clientY);
        const secEl = els.find((el) => el.hasAttribute("data-schedule-section-id"));
        targetSectionId = secEl?.getAttribute("data-schedule-section-id") ?? null;
      }
      if (targetSectionId) {
        void vault.commitScheduleDrag(targetSectionId).catch(vault.reportError.bind(vault));
      } else vault.cancelScheduleDrag();
    };

    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    return () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
    };
  });

  onMount(() => {
    void vault.load().catch(vault.reportError.bind(vault));
    return () => vault.dispose();
  });

  function openCreateModal() {
    formTitle = "";
    formStartDate = "";
    formDays = 3;
    formError = null;
    tripModalMode = "create";
  }

  function openEditModal() {
    if (!vault.activeTrip) return;
    formTitle = vault.activeTrip.title;
    formStartDate = vault.activeTrip.startDate ?? "";
    formDays = vault.activeTrip.dayCount;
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
        await vault.createTrip({
          title: formTitle,
          startDate: formStartDate.trim() || null,
          dayCount: Number(formDays),
        });
      } else if (tripModalMode === "edit" && vault.activeTrip) {
        const result = await vault.updateTrip({
          id: vault.activeTrip.id,
          title: formTitle,
          startDate: formStartDate.trim() || null,
          dayCount: Number(formDays),
        });
        if (result.status === "needs_trim_confirmation") {
          pendingTrimConfirm = {
            id: vault.activeTrip.id,
            title: formTitle.trim(),
            startDate: formStartDate.trim() || null,
            dayCount: Number(formDays),
            trimmedDayCount: result.trimmedDayCount,
            trimmedEntriesCount: result.affectedEntryCount,
          };
          tripModalMode = null;
          return;
        }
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
      await vault.updateTrip({
        id: pendingTrimConfirm.id,
        title: pendingTrimConfirm.title,
        startDate: pendingTrimConfirm.startDate,
        dayCount: pendingTrimConfirm.dayCount,
        trimMode,
      });
      pendingTrimConfirm = null;
    } catch (err) {
      vault.reportError(err);
      pendingTrimConfirm = null;
    } finally {
      trimming = false;
    }
  }

  async function handleConfirmDelete() {
    if (!vault.activeTrip) return;
    deleting = true;
    try {
      await vault.deleteTrip(vault.activeTrip.id);
      showDeleteConfirm = false;
    } catch (err) {
      vault.reportError(err);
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
      {#if !vault.loading && vault.trips.length === 0}
        <p class="px-2 py-4 text-xs text-slate-400 text-center">No Trips yet</p>
      {:else}
        {#each vault.trips as trip (trip.id)}
          <button
            type="button"
            onclick={() => void vault.selectTrip(trip.id).catch(vault.reportError.bind(vault))}
            class="w-full text-left px-3 py-2 rounded-lg text-sm transition {trip.id === vault.activeTripId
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
      <div class="text-xs text-slate-600 truncate mt-0.5" title={vault.vaultPath}>
        {vault.vaultPath || "Initializing…"}
      </div>
    </div>
  </aside>

  <main class="flex-1 flex flex-col min-w-0">
    {#if vault.errorMessage}
      <div class="m-4 p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700 flex items-start justify-between gap-3">
        <span>{vault.errorMessage}</span>
        <button type="button" aria-label="Clear error" onclick={() => vault.clearError()} class="text-red-500 hover:text-red-800">✕</button>
      </div>
    {/if}

    {#if vault.loading}
      <div class="flex-1 flex items-center justify-center text-sm text-slate-500">
        Loading Vault…
      </div>
    {:else if vault.activeTrip}
      <header class="h-14 px-5 border-b border-slate-200 bg-white flex items-center justify-between shrink-0 gap-4">
        <div class="min-w-0">
          <h1 class="text-base font-semibold text-slate-900 truncate">{vault.activeTrip.title}</h1>
          <p class="text-xs text-slate-500">
            {vault.activeTrip.dayCount} {vault.activeTrip.dayCount === 1 ? "day" : "days"}{vault.activeTrip.startDate
              ? ` · Starts ${vault.activeTrip.startDate}`
              : " · Flexible dates"}
          </p>
        </div>

        <div class="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onclick={() => (vault.scheduleOpen = !vault.scheduleOpen)}
            aria-expanded={vault.scheduleOpen}
            class="px-3 py-1.5 text-xs font-medium rounded-lg border transition {vault.scheduleOpen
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
        <Canvas />

        {#if vault.scheduleOpen}
          <SchedulePanel />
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

{#if showDeleteConfirm && vault.activeTrip}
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
        Delete <span class="font-medium text-slate-900">"{vault.activeTrip.title}"</span>? This will permanently remove the Trip, its Schedule, and all saved media from your Vault.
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

{#if vault.scheduleDrag?.active}
  <div
    data-testid="schedule-drag-ghost"
    class="fixed z-50 pointer-events-none px-3 py-1.5 rounded-full bg-blue-600 text-white text-xs font-medium shadow-lg"
    style="left: {vault.scheduleDrag.clientX + 12}px; top: {vault.scheduleDrag.clientY + 12}px;"
  >
    {vault.scheduleDrag.card.title ?? vault.scheduleDrag.card.sourceUrl ?? "Card"}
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
