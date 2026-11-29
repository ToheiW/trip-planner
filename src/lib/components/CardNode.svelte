<script lang="ts">
  import type { Card } from "../domain/types";

  let {
    card,
    selected,
    editing,
    nested = false,
    editTitle,
    editNotes,
    editSourceUrl,
    onEditTitleChange,
    onEditNotesChange,
    onEditSourceUrlChange,
    onPointerDown,
    onStartEdit,
    onSaveEdit,
    onCancelEdit,
    onOpenUrl,
  }: {
    card: Card;
    selected: boolean;
    editing: boolean;
    nested?: boolean;
    editTitle: string;
    editNotes: string;
    editSourceUrl: string;
    onEditTitleChange: (value: string) => void;
    onEditNotesChange: (value: string) => void;
    onEditSourceUrlChange: (value: string) => void;
    onPointerDown: (event: PointerEvent, card: Card) => void;
    onStartEdit: (card: Card) => void;
    onSaveEdit: (event: SubmitEvent) => void;
    onCancelEdit: () => void;
    onOpenUrl: (url: string) => void;
  } = $props();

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
      <div class="flex justify-end gap-1.5 pt-1">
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
    </form>
  {:else}
    <div class="flex items-start justify-between gap-2">
      <div class="min-w-0 flex-1">
        {#if card.title}
          <h3 class="text-sm font-semibold text-slate-900 break-words">{card.title}</h3>
        {/if}
      </div>
      <button
        type="button"
        aria-label="Edit card"
        onclick={(e) => {
          e.stopPropagation();
          onStartEdit(card);
        }}
        class="shrink-0 px-1.5 py-0.5 text-[11px] font-medium rounded text-slate-500 hover:text-slate-800 hover:bg-slate-100 transition"
      >
        Edit
      </button>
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
    {#if !card.title && !card.notes && !card.sourceUrl}
      <p class="text-xs italic text-slate-400 mt-1">Empty Card — double-click to edit</p>
    {/if}
  {/if}
</article>
