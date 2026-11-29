<script lang="ts">
  import type { Card, Group, ScheduleDay } from "../domain/types";
  import {
    GROUP_COLORS,
    getGroupChildrenOrdered,
    getGroupColorStyle,
  } from "../canvas/groups";
  import CardItem from "./CardItem.svelte";
  import GroupContainer from "./GroupContainer.svelte";

  let {
    group,
    allGroups,
    allCards,
    selectedGroupId,
    selectedCardId,
    editingGroupId,
    editingCardId,
    dropTargetGroupId,
    dropRejectedGroupId,
    editGroupTitle,
    editGroupColor,
    editCardTitle,
    editCardNotes,
    editCardSourceUrl,
    days,
    tripStartDate,
    schedulePopoverCardId,
    schedulePopoverSectionId,
    schedulePopoverNote,
    onEditGroupTitleChange,
    onEditGroupColorChange,
    onEditCardTitleChange,
    onEditCardNotesChange,
    onEditCardSourceUrlChange,
    onGroupPointerDown,
    onWrapWidthPointerDown,
    onStartEditGroup,
    onSaveEditGroup,
    onCancelEditGroup,
    onCardPointerDown,
    onStartEditCard,
    onSaveEditCard,
    onCancelEditCard,
    onOpenUrl,
    resolveImageSrc,
    onPickImageCard,
    onOpenLightbox,
    onToggleImageFit,
    onResizeCardPointerDown,
    onStartScheduleDrag,
    onBadgeClick,
    onOpenSchedulePopover,
    onCloseSchedulePopover,
    onSchedulePopoverSectionChange,
    onSchedulePopoverNoteChange,
    onSubmitSchedulePopover,
  }: {
    group: Group;
    allGroups: Group[];
    allCards: Card[];
    selectedGroupId: string | null;
    selectedCardId: string | null;
    editingGroupId: string | null;
    editingCardId: string | null;
    dropTargetGroupId: string | null;
    dropRejectedGroupId: string | null;
    editGroupTitle: string;
    editGroupColor: string;
    editCardTitle: string;
    editCardNotes: string;
    editCardSourceUrl: string;
    days: ScheduleDay[];
    tripStartDate: string | null;
    schedulePopoverCardId: string | null;
    schedulePopoverSectionId: string;
    schedulePopoverNote: string;
    onEditGroupTitleChange: (value: string) => void;
    onEditGroupColorChange: (value: string) => void;
    onEditCardTitleChange: (value: string) => void;
    onEditCardNotesChange: (value: string) => void;
    onEditCardSourceUrlChange: (value: string) => void;
    onGroupPointerDown: (event: PointerEvent, group: Group) => void;
    onWrapWidthPointerDown: (event: PointerEvent, group: Group) => void;
    onStartEditGroup: (group: Group) => void;
    onSaveEditGroup: (event: SubmitEvent) => void;
    onCancelEditGroup: () => void;
    onCardPointerDown: (event: PointerEvent, card: Card) => void;
    onStartEditCard: (card: Card) => void;
    onSaveEditCard: (event: SubmitEvent) => void;
    onCancelEditCard: () => void;
    onOpenUrl: (url: string) => void;
    resolveImageSrc: (imagePath: string) => string;
    onPickImageCard: (cardId: string) => void;
    onOpenLightbox: (cardId: string) => void;
    onToggleImageFit: (card: Card) => void;
    onResizeCardPointerDown: (event: PointerEvent, card: Card) => void;
    onStartScheduleDrag: (card: Card, clientX: number, clientY: number) => void;
    onBadgeClick: (dayId: string, entryId: string | null) => void;
    onOpenSchedulePopover: (cardId: string) => void;
    onCloseSchedulePopover: () => void;
    onSchedulePopoverSectionChange: (sectionId: string) => void;
    onSchedulePopoverNoteChange: (note: string) => void;
    onSubmitSchedulePopover: (event: SubmitEvent, cardId: string) => void;
  } = $props();

  let isTopLevel = $derived(group.parentGroupId === null);
  let colorStyle = $derived(getGroupColorStyle(group.color));
  let children = $derived(getGroupChildrenOrdered(group.id, allGroups, allCards));
  let isSelected = $derived(selectedGroupId === group.id);
  let isEditing = $derived(editingGroupId === group.id);
  let isDropTarget = $derived(dropTargetGroupId === group.id);
  let isDropRejected = $derived(dropRejectedGroupId === group.id);

  let groupStyle = $derived(
    isTopLevel
      ? `left: ${group.posX}px; top: ${group.posY}px; ${
          group.wrapWidth !== null
            ? `width: ${group.wrapWidth}px;`
            : "min-width: 280px; max-width: 600px;"
        }`
      : "min-width: 220px; max-width: 100%;"
  );
</script>

<section
  data-testid="canvas-group"
  data-group-id={group.id}
  data-group-child-of={!isTopLevel ? group.parentGroupId ?? undefined : undefined}
  data-child-id={!isTopLevel ? group.id : undefined}
  aria-label={group.title}
  onpointerdown={(e) => onGroupPointerDown(e, group)}
  style={groupStyle}
  class="{isTopLevel ? 'absolute' : 'relative'} rounded-2xl border p-3.5 shadow-sm transition-shadow {colorStyle.containerClass} {isDropRejected
    ? 'ring-2 ring-red-500 border-red-400'
    : isDropTarget
      ? 'ring-2 ring-blue-500 border-blue-400'
      : isSelected
        ? 'ring-2 ring-blue-500/40 border-blue-500 shadow-md'
        : ''}"
>
  <div
    data-testid="group-header-{group.id}"
    class="flex items-start justify-between gap-2 mb-2.5 cursor-grab active:cursor-grabbing"
  >
    {#if isEditing}
      <form
        onsubmit={onSaveEditGroup}
        class="w-full space-y-2 bg-white/90 rounded-lg p-2 border border-slate-200"
      >
        <div>
          <label for="group-title-{group.id}" class="sr-only">Group Title</label>
          <input
            id="group-title-{group.id}"
            type="text"
            value={editGroupTitle}
            oninput={(e) => onEditGroupTitleChange((e.currentTarget as HTMLInputElement).value)}
            placeholder="Group name"
            class="w-full px-2 py-1 text-xs font-semibold rounded border border-slate-300 bg-white text-slate-900 focus:outline-none focus:ring-2 focus:ring-blue-500"
          />
        </div>
        <div class="flex flex-wrap items-center gap-1.5" role="group" aria-label="Pastel color">
          {#each GROUP_COLORS as c (c.key)}
            <button
              type="button"
              aria-label="Color {c.key}"
              aria-pressed={editGroupColor === c.key}
              onclick={() => onEditGroupColorChange(c.key)}
              class="w-5 h-5 rounded-full border transition {c.swatchClass} {editGroupColor === c.key
                ? 'ring-2 ring-offset-1 ring-slate-700 border-slate-700'
                : 'border-slate-300 hover:scale-110'}"
              title={c.label}
            ></button>
          {/each}
        </div>
        <div class="flex justify-end gap-1.5">
          <button
            type="button"
            onclick={onCancelEditGroup}
            class="px-2 py-1 text-[11px] rounded border border-slate-300 text-slate-600 bg-white hover:bg-slate-50"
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
      <h2
        ondblclick={(e) => {
          e.stopPropagation();
          onStartEditGroup(group);
        }}
        class="text-xs font-semibold uppercase tracking-wide truncate py-0.5 flex-1"
      >
        {group.title}
      </h2>
      <button
        type="button"
        aria-label="Edit group"
        onclick={(e) => {
          e.stopPropagation();
          onStartEditGroup(group);
        }}
        class="shrink-0 px-1.5 py-0.5 text-[11px] font-medium rounded text-slate-600 hover:text-slate-900 hover:bg-white/70 transition"
      >
        Edit
      </button>
    {/if}
  </div>

  <div
    data-testid="group-children-{group.id}"
    class="flex flex-wrap gap-3 items-start min-h-[56px]"
  >
    {#if children.length === 0}
      <p class="text-[11px] italic opacity-60 py-2 px-1">
        Drop Cards or Groups here
      </p>
    {:else}
      {#each children as child (child.kind === "group" ? child.group.id : child.card.id)}
        {#if child.kind === "group"}
          <GroupContainer
            group={child.group}
            {allGroups}
            {allCards}
            {selectedGroupId}
            {selectedCardId}
            {editingGroupId}
            {editingCardId}
            {dropTargetGroupId}
            {dropRejectedGroupId}
            {editGroupTitle}
            {editGroupColor}
            {editCardTitle}
            {editCardNotes}
            {editCardSourceUrl}
            {onEditGroupTitleChange}
            {onEditGroupColorChange}
            {onEditCardTitleChange}
            {onEditCardNotesChange}
            {onEditCardSourceUrlChange}
            {onGroupPointerDown}
            {onWrapWidthPointerDown}
            {onStartEditGroup}
            {onSaveEditGroup}
            {onCancelEditGroup}
            {onCardPointerDown}
            {onStartEditCard}
            {onSaveEditCard}
            {onCancelEditCard}
            {onOpenUrl}
            {resolveImageSrc}
            {onPickImageCard}
            {onOpenLightbox}
            {onToggleImageFit}
            {onResizeCardPointerDown}
            {days}
            {tripStartDate}
            {schedulePopoverCardId}
            {schedulePopoverSectionId}
            {schedulePopoverNote}
            {onStartScheduleDrag}
            {onBadgeClick}
            {onOpenSchedulePopover}
            {onCloseSchedulePopover}
            {onSchedulePopoverSectionChange}
            {onSchedulePopoverNoteChange}
            {onSubmitSchedulePopover}
          />
        {:else}
          <CardItem
            card={child.card}
            nested={true}
            selected={selectedCardId === child.card.id}
            editing={editingCardId === child.card.id}
            editTitle={editCardTitle}
            editNotes={editCardNotes}
            editSourceUrl={editCardSourceUrl}
            {days}
            {tripStartDate}
            {schedulePopoverCardId}
            {schedulePopoverSectionId}
            {schedulePopoverNote}
            onEditTitleChange={onEditCardTitleChange}
            onEditNotesChange={onEditCardNotesChange}
            onEditSourceUrlChange={onEditCardSourceUrlChange}
            onPointerDown={onCardPointerDown}
            onStartEdit={onStartEditCard}
            onSaveEdit={onSaveEditCard}
            onCancelEdit={onCancelEditCard}
            {onOpenUrl}
            {resolveImageSrc}
            onPickImage={onPickImageCard}
            {onOpenLightbox}
            {onToggleImageFit}
            onResizePointerDown={onResizeCardPointerDown}
            {onStartScheduleDrag}
            {onBadgeClick}
            {onOpenSchedulePopover}
            {onCloseSchedulePopover}
            {onSchedulePopoverSectionChange}
            {onSchedulePopoverNoteChange}
            {onSubmitSchedulePopover}
          />
        {/if}
      {/each}
    {/if}
  </div>

  {#if isTopLevel}
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize group wrap width"
      data-testid="group-wrap-handle-{group.id}"
      onpointerdown={(e) => onWrapWidthPointerDown(e, group)}
      class="absolute top-2 bottom-2 -right-1.5 w-3 cursor-ew-resize flex items-center justify-center group"
      title="Drag to adjust wrap width"
    >
      <span class="w-1 h-8 rounded-full bg-slate-400/50 group-hover:bg-blue-500 transition"></span>
    </div>
  {/if}
</section>
