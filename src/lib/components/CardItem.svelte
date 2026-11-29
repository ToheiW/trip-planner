<script lang="ts">
  import type { Card, ScheduleDay } from "../domain/types";
  import { formatCardDayBadge, formatDayTabLabel } from "../domain/scheduleFormat";

  let {
    card,
    selected,
    editing,
    nested = false,
    editTitle,
    editNotes,
    editSourceUrl,
    days,
    tripStartDate,
    schedulePopoverCardId,
    schedulePopoverSectionId,
    schedulePopoverNote,
    onEditTitleChange,
    onEditNotesChange,
    onEditSourceUrlChange,
    onPointerDown,
    onStartEdit,
    onSaveEdit,
    onCancelEdit,
    onOpenUrl,
    resolveImageSrc,
    onPickImage,
    onOpenLightbox,
    onToggleImageFit,
    onResizePointerDown,
    onStartScheduleDrag,
    onBadgeClick,
    onOpenSchedulePopover,
    onCloseSchedulePopover,
    onSchedulePopoverSectionChange,
    onSchedulePopoverNoteChange,
    onSubmitSchedulePopover,
  }: {
    card: Card;
    selected: boolean;
    editing: boolean;
    nested?: boolean;
    editTitle: string;
    editNotes: string;
    editSourceUrl: string;
    days: ScheduleDay[];
    tripStartDate: string | null;
    schedulePopoverCardId: string | null;
    schedulePopoverSectionId: string;
    schedulePopoverNote: string;
    onEditTitleChange: (value: string) => void;
    onEditNotesChange: (value: string) => void;
    onEditSourceUrlChange: (value: string) => void;
    onPointerDown: (event: PointerEvent, card: Card) => void;
    onStartEdit: (card: Card) => void;
    onSaveEdit: (event: SubmitEvent) => void;
    onCancelEdit: () => void;
    onOpenUrl: (url: string) => void;
    resolveImageSrc: (imagePath: string) => string;
    onPickImage: (cardId: string) => void;
    onOpenLightbox: (cardId: string) => void;
    onToggleImageFit: (card: Card) => void;
    onResizePointerDown: (event: PointerEvent, card: Card) => void;
    onStartScheduleDrag: (card: Card, clientX: number, clientY: number) => void;
    onBadgeClick: (dayId: string, entryId: string | null) => void;
    onOpenSchedulePopover: (cardId: string) => void;
    onCloseSchedulePopover: () => void;
    onSchedulePopoverSectionChange: (sectionId: string) => void;
    onSchedulePopoverNoteChange: (note: string) => void;
    onSubmitSchedulePopover: (event: SubmitEvent, cardId: string) => void;
  } = $props();

  let schedSummary = $derived.by(() => {
    const dayIndices: number[] = [];
    let firstDayId: string | null = null;
    let firstEntryId: string | null = null;
    days.forEach((day, dayIdx) => {
      for (const section of day.sections) {
        for (const entry of section.entries) {
          if (entry.cardId === card.id) {
            dayIndices.push(dayIdx);
            if (!firstDayId) {
              firstDayId = day.id;
              firstEntryId = entry.id;
            }
          }
        }
      }
    });
    return {
      badge: formatCardDayBadge(dayIndices),
      firstDayId,
      firstEntryId,
    };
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
            if (e.button !== 0) return;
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
        onpointerdown={(e) => e.stopPropagation()}
        class="mt-2 p-2.5 rounded-lg border border-slate-200 bg-slate-50 space-y-2"
      >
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
