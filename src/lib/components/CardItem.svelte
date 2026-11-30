<script lang="ts">
  import type { Card } from "../domain/types";
  import { formatDayTabLabel } from "../domain/scheduleFormat";
  import { useVault } from "../state/vaultContext";
  import { useCanvas } from "../canvas/canvasContext";

  let { card, nested = false }: { card: Card; nested?: boolean } = $props();
  const vault = useVault();
  const canvas = useCanvas();
  let selected = $derived(canvas.selectedCardId === card.id);
  let editing = $derived(canvas.editingCardId === card.id);
  let editTitle = $state("");
  let editNotes = $state("");
  let editSourceUrl = $state("");
  let editError = $state<string | null>(null);
  let days = $derived(vault.scheduleDays);
  let tripStartDate = $derived(vault.activeTrip?.startDate ?? null);
  let schedulePopoverCardId = $derived(canvas.schedulePopoverCardId);
  let schedulePopoverSectionId = $state("");
  let schedulePopoverNote = $state("");
  let schedulePopoverError = $state<string | null>(null);
  const onEditTitleChange = (value: string) => { editTitle = value; };
  const onEditNotesChange = (value: string) => { editNotes = value; };
  const onEditSourceUrlChange = (value: string) => { editSourceUrl = value; };
  const onPointerDown = canvas.cardPointerDown.bind(canvas);
  const onStartEdit = (target: Card) => {
    editTitle = target.title ?? "";
    editNotes = target.notes ?? "";
    editSourceUrl = target.sourceUrl ?? "";
    editError = null;
    canvas.editCard(target);
  };
  const onSaveEdit = async (event: SubmitEvent) => {
    event.preventDefault();
    try {
      await vault.updateCard({
        id: card.id,
        title: editTitle.trim() || null,
        notes: editNotes.trim() || null,
        sourceUrl: editSourceUrl.trim() || null,
      });
      canvas.closeCardEditor();
    } catch (error) { editError = error instanceof Error ? error.message : String(error); }
  };
  const onCancelEdit = canvas.closeCardEditor.bind(canvas);
  const onOpenUrl = canvas.openUrl.bind(canvas);
  const resolveImageSrc = vault.resolveImageSrc.bind(vault);
  const onPickImage = canvas.pickImage.bind(canvas);
  const onOpenLightbox = canvas.openLightbox.bind(canvas);
  const onToggleImageFit = canvas.toggleImageFit.bind(canvas);
  const onResizePointerDown = canvas.resizeCardPointerDown.bind(canvas);
  const onStartScheduleDrag = canvas.startScheduleDrag.bind(canvas);
  const onBadgeClick = canvas.badgeClick.bind(canvas);
  const onOpenSchedulePopover = (cardId: string) => {
    schedulePopoverSectionId = vault.scheduleDays[0]?.sections[0]?.id ?? "";
    schedulePopoverNote = "";
    schedulePopoverError = null;
    canvas.openSchedulePopover(cardId);
  };
  const onCloseSchedulePopover = canvas.closeSchedulePopover.bind(canvas);
  const onSchedulePopoverSectionChange = (sectionId: string) => { schedulePopoverSectionId = sectionId; };
  const onSchedulePopoverNoteChange = (note: string) => { schedulePopoverNote = note; };
  const onSubmitSchedulePopover = async (event: SubmitEvent, cardId: string) => {
    event.preventDefault();
    if (!schedulePopoverSectionId) return;
    try {
      await vault.createLinkedEntry({ sectionId: schedulePopoverSectionId, cardId, notes: schedulePopoverNote.trim() || null });
      canvas.closeSchedulePopover();
    } catch (error) { schedulePopoverError = error instanceof Error ? error.message : String(error); }
  };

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
</script>

<article
  data-testid="canvas-card"
  data-card-id={card.id}
  data-group-child-of={nested ? card.groupId ?? undefined : undefined}
  data-child-id={nested ? card.id : undefined}
  onpointerdown={(e) => onPointerDown(e, card)}
  ondblclick={(e) => {
    e.stopPropagation();
    onStartEdit(card);
  }}
  style={nested
    ? `width: ${card.width}px;`
    : `left: ${card.posX}px; top: ${card.posY}px; width: ${card.width}px;`}
  class="{nested ? 'relative shrink-0' : 'absolute'} rounded-xl bg-white border shadow-sm p-3 transition-shadow cursor-grab active:cursor-grabbing {selected
    ? 'border-blue-500 ring-2 ring-blue-500/20 shadow-md'
    : 'border-slate-200 hover:shadow'}"
>
  {#if editing}
    <form onsubmit={onSaveEdit} class="space-y-2">
      {#if editError}
        <p class="text-xs text-red-600">{editError}</p>
      {/if}
      <div>
        <label for="card-title-{card.id}" class="sr-only">Card Title</label>
        <input
          id="card-title-{card.id}"
          type="text"
          value={editTitle}
          oninput={(e) => onEditTitleChange((e.currentTarget as HTMLInputElement).value)}
          placeholder="Title"
          class="w-full px-2 py-1 text-xs font-medium rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
        />
      </div>
      <div>
        <label for="card-notes-{card.id}" class="sr-only">Card Notes</label>
        <textarea
          id="card-notes-{card.id}"
          rows="3"
          value={editNotes}
          oninput={(e) => onEditNotesChange((e.currentTarget as HTMLTextAreaElement).value)}
          placeholder="Notes"
          class="w-full px-2 py-1 text-xs rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
        ></textarea>
      </div>
      <div>
        <label for="card-url-{card.id}" class="sr-only">Source URL</label>
        <input
          id="card-url-{card.id}"
          type="url"
          value={editSourceUrl}
          oninput={(e) => onEditSourceUrlChange((e.currentTarget as HTMLInputElement).value)}
          placeholder="https://..."
          class="w-full px-2 py-1 text-xs rounded border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
        />
      </div>
      <div class="flex items-center justify-between gap-1.5 pt-1">
        <button
          type="button"
          onclick={() => onPickImage(card.id)}
          class="px-2 py-1 text-[11px] font-medium rounded border border-slate-300 text-slate-700 hover:bg-slate-50"
        >
          {card.imagePath ? "Replace Image" : "Attach Image"}
        </button>
        <div class="flex gap-1.5">
          <button
            type="button"
            onclick={onCancelEdit}
            class="px-2 py-1 text-[11px] rounded border border-slate-300 text-slate-600 hover:bg-slate-50"
          >
            Cancel
          </button>
          <button
            type="submit"
            class="px-2.5 py-1 text-[11px] font-medium rounded bg-blue-600 text-white hover:bg-blue-700"
          >
            Save
          </button>
        </div>
      </div>
    </form>
  {:else}
    {#if card.imagePath}
      <div
        class="relative mb-2 rounded-lg overflow-hidden bg-slate-100 group"
        style="height: {card.imageHeight}px;"
      >
        <button
          type="button"
          aria-label="Open image lightbox"
          onclick={(e) => {
            e.stopPropagation();
            onOpenLightbox(card.id);
          }}
          class="block w-full h-full p-0 border-0 bg-transparent cursor-zoom-in"
        >
          <img
            src={resolveImageSrc(card.imagePath)}
            alt={card.title ?? "Trip inspiration"}
            class="w-full h-full {card.imageFit === 'fit' ? 'object-contain' : 'object-cover'}"
            draggable="false"
          />
        </button>
        <button
          type="button"
          aria-label="Toggle image fit"
          onclick={(e) => {
            e.stopPropagation();
            onToggleImageFit(card);
          }}
          class="absolute top-1.5 right-1.5 px-1.5 py-0.5 text-[10px] font-medium rounded bg-slate-900/70 text-white hover:bg-slate-900 transition"
        >
          {card.imageFit === "fit" ? "Fit" : "Fill"}
        </button>
      </div>
    {/if}
    <div class="flex items-start justify-between gap-2">
      <div class="min-w-0 flex-1">
        {#if card.title}
          <h3 class="text-sm font-semibold text-slate-900 break-words">{card.title}</h3>
        {/if}
      </div>
      <div class="flex items-center gap-1 shrink-0">
        <button
          type="button"
          data-testid="schedule-grip"
          aria-label={`Drag ${card.title ?? card.sourceUrl ?? "card"} to schedule`}
          title="Drag to Schedule"
          onpointerdown={(e) => {
            if (e.button !== 0 || canvas.spacePanActive) return;
            e.stopPropagation();
            onStartScheduleDrag(card, e.clientX, e.clientY);
          }}
          class="px-1.5 py-0.5 text-[11px] font-medium rounded text-slate-400 hover:text-blue-700 hover:bg-blue-50 cursor-grab active:cursor-grabbing transition"
        >
          ⋮⋮
        </button>
        <button
          type="button"
          aria-label="Edit card"
          onclick={(e) => {
            e.stopPropagation();
            onStartEdit(card);
          }}
          class="px-1.5 py-0.5 text-[11px] font-medium rounded text-slate-500 hover:text-slate-800 hover:bg-slate-100 transition"
        >
          Edit
        </button>
      </div>
    </div>
    {#if card.notes}
      <p
        class="text-xs text-slate-600 whitespace-pre-wrap break-words {card.title ? 'mt-1.5' : ''}"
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
        class="mt-2 inline-flex items-center gap-1 max-w-full text-[11px] font-medium text-blue-600 hover:text-blue-800 hover:underline truncate"
        title={card.sourceUrl}
      >
        {formatDisplayUrl(card.sourceUrl)}
      </button>
    {/if}
    {#if !card.imagePath && !card.title && !card.notes && !card.sourceUrl}
      <p class="text-xs italic text-slate-400 mt-1">Empty Card — double-click to edit</p>
    {/if}

    <div class="mt-2.5 pt-2 border-t border-slate-100 flex items-center justify-between gap-1.5 flex-wrap">
      {#if schedSummary.badge}
        <button
          type="button"
          aria-label={`Scheduled: ${schedSummary.badge}`}
          onclick={(e) => {
            e.stopPropagation();
            if (schedSummary.firstDayId) {
              onBadgeClick(schedSummary.firstDayId, schedSummary.firstEntryId);
            }
          }}
          class="px-2 py-0.5 text-[11px] font-medium rounded-full bg-blue-50 text-blue-700 border border-blue-200 hover:bg-blue-100 transition"
        >
          {schedSummary.badge}
        </button>
      {:else}
        <span></span>
      {/if}

      <button
        type="button"
        aria-label="Add to Schedule"
        onclick={(e) => {
          e.stopPropagation();
          onOpenSchedulePopover(card.id);
        }}
        class="px-2 py-0.5 text-[11px] font-medium rounded-md border border-slate-200 text-slate-600 hover:text-blue-700 hover:border-blue-300 hover:bg-blue-50/60 transition"
      >
        Add to Schedule…
      </button>
    </div>

    {#if schedulePopoverCardId === card.id}
      <form
        onsubmit={(e) => onSubmitSchedulePopover(e, card.id)}
        onpointerdown={(e) => {
          if (e.button === 1 || (canvas.spacePanActive && e.button === 0)) return;
          e.stopPropagation();
        }}
        class="mt-2 p-2.5 rounded-lg border border-slate-200 bg-slate-50 space-y-2"
      >
        {#if schedulePopoverError}
          <p class="text-xs text-red-600">{schedulePopoverError}</p>
        {/if}
        <div>
          <label for="sched-target-{card.id}" class="block text-[11px] font-medium text-slate-700 mb-1">
            Day &amp; Section
          </label>
          <select
            id="sched-target-{card.id}"
            aria-label="Schedule target"
            value={schedulePopoverSectionId}
            onchange={(e) => onSchedulePopoverSectionChange((e.currentTarget as HTMLSelectElement).value)}
            class="w-full px-2 py-1 text-xs rounded border border-slate-300 bg-white focus:outline-none focus:ring-2 focus:ring-blue-500"
          >
            {#each days as day, dayIdx (day.id)}
              {#each day.sections as sec (sec.id)}
                <option value={sec.id}>
                  {formatDayTabLabel(dayIdx, tripStartDate)} · {sec.name}
                </option>
              {/each}
            {/each}
          </select>
        </div>
        <div>
          <label for="sched-note-{card.id}" class="sr-only">Entry note</label>
          <input
            id="sched-note-{card.id}"
            type="text"
            aria-label="Entry note"
            value={schedulePopoverNote}
            oninput={(e) => onSchedulePopoverNoteChange((e.currentTarget as HTMLInputElement).value)}
            placeholder="Optional entry note…"
            class="w-full px-2 py-1 text-xs rounded border border-slate-300 bg-white focus:outline-none focus:ring-2 focus:ring-blue-500"
          />
        </div>
        <div class="flex justify-end gap-1.5">
          <button
            type="button"
            onclick={onCloseSchedulePopover}
            class="px-2 py-1 text-[11px] rounded border border-slate-300 text-slate-600 hover:bg-white"
          >
            Cancel
          </button>
          <button
            type="submit"
            class="px-2.5 py-1 text-[11px] font-medium rounded bg-blue-600 text-white hover:bg-blue-700"
          >
            Add
          </button>
        </div>
      </form>
    {/if}
  {/if}
  <div
    data-testid="card-resize-handle"
    role="separator"
    aria-label="Resize card"
    onpointerdown={(e) => onResizePointerDown(e, card)}
    class="absolute bottom-1 right-1 w-3.5 h-3.5 cursor-nwse-resize rounded-sm flex items-end justify-end p-0.5 text-slate-300 hover:text-blue-500 transition"
    title="Drag to resize"
  >
    <svg viewBox="0 0 10 10" class="w-2.5 h-2.5 fill-current">
      <path d="M9 1v8H1L9 1z" />
    </svg>
  </div>
</article>
