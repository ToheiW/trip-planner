<script lang="ts">
  import type { Group } from "../domain/types";
  import { CANVAS_BOUNDS } from "../canvas/bounds";
  import { GROUP_COLORS, getGroupColorStyle, isGroupDescendant } from "../canvas/groups";
  import CardItem from "./CardItem.svelte";
  import GroupContainer from "./GroupContainer.svelte";
  import { useVault } from "../state/vaultContext";
  import { useCanvas } from "../canvas/canvasContext";

  let { group }: { group: Group } = $props();
  const vault = useVault();
  const canvas = useCanvas();
  let selectedGroupId = $derived(canvas.selectedGroupId);
  let dropTargetGroupId = $derived(canvas.dropTargetGroupId);
  let dropRejectedGroupId = $derived(canvas.dropRejectedGroupId);
  let editingGroupId = $derived(canvas.editingGroupId);
  let editGroupTitle = $state("");
  let editGroupColor = $state("sky");
  let editGroupError = $state<string | null>(null);
  let savingGroup = $state(false);
  let isDragging = $state(false);
  let titleInputEl = $state<HTMLInputElement | null>(null);

  const onEditGroupTitleChange = (value: string) => { editGroupTitle = value; };
  const onEditGroupColorChange = (value: string) => { editGroupColor = value; };
  const onGroupPointerDown = canvas.groupPointerDown.bind(canvas);
  const onWrapWidthPointerDown = canvas.wrapWidthPointerDown.bind(canvas);

  let isTopLevel = $derived(group.parentGroupId === null);
  let colorStyle = $derived(getGroupColorStyle(group.color));
  let children = $derived(vault.childrenOfGroup(group.id));
  let isSelected = $derived(selectedGroupId === group.id);
  let isEditing = $derived(editingGroupId === group.id);
  let isDropTarget = $derived(dropTargetGroupId === group.id);
  let isDropRejected = $derived(dropRejectedGroupId === group.id);

  function isCardInSubtree(cardId: string | null): boolean {
    if (!cardId) return false;
    const targetCard = vault.cards.find((c) => c.id === cardId);
    if (!targetCard?.groupId) return false;
    return isGroupDescendant(vault.groups, group.id, targetCard.groupId);
  }

  function isGroupInSubtree(groupId: string | null): boolean {
    if (!groupId) return false;
    return isGroupDescendant(vault.groups, group.id, groupId);
  }

  let hasActiveOverlayDescendant = $derived(
    isCardInSubtree(canvas.editingCardId) ||
      isCardInSubtree(canvas.schedulePopoverCardId) ||
      isCardInSubtree(canvas.categoryPopoverCardId) ||
      (canvas.editingGroupId !== null &&
        canvas.editingGroupId !== group.id &&
        isGroupInSubtree(canvas.editingGroupId))
  );

  let hasActiveDescendant = $derived(
    isCardInSubtree(canvas.selectedCardId) ||
      (canvas.selectedGroupId !== null &&
        canvas.selectedGroupId !== group.id &&
        isGroupInSubtree(canvas.selectedGroupId))
  );

  $effect(() => {
    if (isEditing && titleInputEl) {
      titleInputEl.focus();
      titleInputEl.select();
    }
  });

  let dragCleanup: (() => void) | null = null;
  $effect(() => {
    return () => {
      dragCleanup?.();
      dragCleanup = null;
    };
  });

  function handleGroupPointerDown(e: PointerEvent) {
    onGroupPointerDown(e, group);
    if (isEditing || e.button !== 0 || canvas.spacePanActive) return;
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

  const onStartEditGroup = (target: Group) => {
    editGroupTitle = target.title;
    editGroupColor = target.color;
    editGroupError = null;
    canvas.editGroup(target);
  };

  const onSaveEditGroup = async (event: SubmitEvent) => {
    event.preventDefault();
    if (savingGroup) return;
    const trimmed = editGroupTitle.trim();
    if (!trimmed) {
      editGroupError = "Group name cannot be empty";
      return;
    }
    savingGroup = true;
    editGroupError = null;
    try {
      await vault.updateGroup({ id: group.id, title: trimmed, color: editGroupColor });
      canvas.closeGroupEditor();
    } catch (error) {
      editGroupError = error instanceof Error ? error.message : String(error);
    } finally {
      savingGroup = false;
    }
  };

  const onCancelEditGroup = canvas.closeGroupEditor.bind(canvas);

  function handleEditFormKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      e.preventDefault();
      onCancelEditGroup();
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

  let groupStyle = $derived(
    isTopLevel
      ? `left: ${group.posX}px; top: ${group.posY}px; ${
          group.wrapWidth !== null
            ? `width: ${group.wrapWidth}px;`
            : `min-width: ${CANVAS_BOUNDS.groupWrapWidth.min}px; max-width: 600px;`
        }`
      : "min-width: 220px; max-width: 100%;"
  );

  const focusBtnClass =
    "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-primary,#0f766e)] focus-visible:ring-offset-1";
  const transitionClass =
    "transition-[box-shadow,border-color,background-color,color,opacity] duration-150 ease-out motion-reduce:transition-none";
</script>

<section
  data-testid="canvas-group"
  data-group-id={group.id}
  data-group-child-of={!isTopLevel ? group.parentGroupId ?? undefined : undefined}
  data-child-id={!isTopLevel ? group.id : undefined}
  aria-label={group.title}
  onpointerdown={handleGroupPointerDown}
  style={groupStyle}
  class="group/grp {isTopLevel
    ? `absolute rounded-2xl p-4 shadow-[0_2px_10px_rgba(28,25,23,0.06)] ${colorStyle.containerClass}`
    : `relative rounded-xl p-3 shadow-none min-w-0 ${colorStyle.nestedContainerClass}`} border {transitionClass} {isEditing ||
  hasActiveOverlayDescendant
    ? 'z-30'
    : isDragging
      ? 'z-40'
      : isSelected || hasActiveDescendant
        ? 'z-20'
        : 'z-0'} {isDropRejected
    ? 'ring-2 ring-red-600 ring-offset-2 ring-offset-[var(--surface-canvas,#f4f2ec)] border-red-500'
    : isDropTarget
      ? 'ring-2 ring-[var(--accent-primary,#0f766e)] ring-offset-2 ring-offset-[var(--surface-canvas,#f4f2ec)] border-[var(--accent-primary,#0f766e)]'
      : isDragging
        ? isTopLevel
          ? 'ring-2 ring-[var(--accent-primary,#0f766e)]/40 border-[var(--accent-primary,#0f766e)]/60 shadow-[var(--shadow-card-lifted,0_10px_28px_rgba(28,25,23,0.14),0_4px_10px_rgba(28,25,23,0.08))]'
          : 'opacity-70 border-dashed border-[var(--accent-primary,#0f766e)] ring-2 ring-[var(--accent-primary,#0f766e)]/35'
        : isSelected
          ? 'ring-2 ring-[var(--accent-ring,rgba(15,118,110,0.3))] border-[var(--accent-primary,#0f766e)] shadow-[var(--shadow-card-hover,0_4px_12px_rgba(28,25,23,0.08),0_10px_24px_rgba(28,25,23,0.06))]'
          : ''}"
>
  <div
    data-testid="group-header-{group.id}"
    class="flex items-center justify-between gap-2 mb-2.5 {isEditing
      ? 'cursor-default'
      : 'cursor-grab active:cursor-grabbing'}"
  >
    {#if isEditing}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <form
        onsubmit={onSaveEditGroup}
        onkeydown={handleEditFormKeyDown}
        class="w-full space-y-2.5 bg-white/95 rounded-xl p-2.5 border border-stone-900/12 shadow-sm"
      >
        {#if editGroupError}
          <p role="alert" class="text-xs text-[var(--danger-ink,#991b1b)] bg-[var(--danger-soft,#fef2f2)] border border-[var(--danger-border,#fecaca)] rounded-md px-2 py-1.5">
            {editGroupError}
          </p>
        {/if}
        <div>
          <label for="group-title-{group.id}" class="block text-[11px] font-medium text-stone-600 mb-1">
            Group Title
          </label>
          <input
            bind:this={titleInputEl}
            id="group-title-{group.id}"
            type="text"
            value={editGroupTitle}
            oninput={(e) => onEditGroupTitleChange((e.currentTarget as HTMLInputElement).value)}
            placeholder="Group name"
            class="w-full px-2.5 py-1.5 text-xs font-semibold rounded-lg border border-stone-300 bg-white text-stone-900 focus:outline-none focus:border-[var(--accent-primary,#0f766e)] focus:ring-2 focus:ring-[var(--accent-ring,rgba(15,118,110,0.25))]"
          />
        </div>
        <div>
          <span class="block text-[11px] font-medium text-stone-600 mb-1">Color</span>
          <div class="flex flex-wrap items-center gap-1.5" role="group" aria-label="Pastel color">
            {#each GROUP_COLORS as c (c.key)}
              <button
                type="button"
                aria-label="Color {c.key}"
                aria-pressed={editGroupColor === c.key}
                onclick={() => onEditGroupColorChange(c.key)}
                class="w-6 h-6 rounded-full border flex items-center justify-center {transitionClass} {focusBtnClass} {c.swatchClass} {editGroupColor === c.key
                  ? 'ring-2 ring-offset-1 ring-stone-800 border-stone-800'
                  : 'hover:scale-105'}"
                title={c.label}
              >
                {#if editGroupColor === c.key}
                  <svg viewBox="0 0 12 12" class="w-3 h-3 {c.swatchCheckClass}" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M2.5 6.2 4.9 8.6 9.5 3.6" />
                  </svg>
                {/if}
              </button>
            {/each}
          </div>
        </div>
        <div class="flex justify-end gap-1.5 pt-0.5">
          <button
            type="button"
            onclick={onCancelEditGroup}
            disabled={savingGroup}
            class="px-2.5 py-1 text-[11px] font-medium rounded-lg border border-stone-300 text-stone-700 bg-white hover:bg-stone-50 disabled:opacity-50 {transitionClass} {focusBtnClass}"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={savingGroup || !editGroupTitle.trim()}
            class="px-3 py-1 text-[11px] font-semibold rounded-lg bg-[var(--accent-primary,#0f766e)] text-white hover:bg-[var(--accent-primary-hover,#115e59)] disabled:opacity-50 {transitionClass} {focusBtnClass}"
          >
            {savingGroup ? "Saving…" : "Save"}
          </button>
        </div>
      </form>
    {:else}
      <div class="flex items-center gap-1.5 min-w-0 flex-1">
        <h2
          ondblclick={(e) => {
            e.stopPropagation();
            onStartEditGroup(group);
          }}
          class="{isTopLevel
            ? 'text-[13px] font-semibold tracking-[-0.01em]'
            : 'text-xs font-semibold'} leading-snug truncate py-0.5"
        >
          {group.title}
        </h2>
        {#if children.length > 0}
          <span
            class="shrink-0 px-1.5 py-0.5 text-[11px] font-medium rounded-full tabular-nums {colorStyle.badgeClass}"
          >
            {children.length}
          </span>
        {/if}
      </div>

      <div class="flex items-center gap-1.5 shrink-0">
        {#if isDropRejected}
          <span
            role="status"
            class="bg-red-600 text-white text-[11px] font-medium px-2 py-0.5 rounded-full inline-flex items-center gap-1"
          >
            <svg viewBox="0 0 16 16" class="w-3 h-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <circle cx="8" cy="8" r="5.5" />
              <path d="M4.5 11.5 11.5 4.5" />
            </svg>
            <span>Can't nest inside itself</span>
          </span>
        {:else if isDropTarget}
          <span
            class="bg-[var(--accent-primary,#0f766e)] text-white text-[11px] font-medium px-2 py-0.5 rounded-full inline-flex items-center gap-1"
          >
            <svg viewBox="0 0 16 16" class="w-3 h-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M8 3.5v7M5 7.5l3 3 3-3" />
              <path d="M3.5 12.5h9" />
            </svg>
            <span>Drop here</span>
          </span>
        {/if}

        <button
          type="button"
          aria-label="Edit group"
          onclick={(e) => {
            e.stopPropagation();
            onStartEditGroup(group);
          }}
          class="shrink-0 px-1.5 py-0.5 text-[11px] font-medium rounded-md {transitionClass} {focusBtnClass} {colorStyle.actionClass} {isSelected
            ? 'opacity-100'
            : 'opacity-75 group-hover/grp:opacity-100 group-focus-within/grp:opacity-100'}"
        >
          Edit
        </button>
      </div>
    {/if}
  </div>

  <div
    data-testid="group-children-{group.id}"
    class="flex flex-wrap gap-3 items-start min-h-[56px]"
  >
    {#if children.length === 0}
      <div
        class="w-full min-h-[64px] rounded-xl border border-dashed flex items-center justify-center px-3 py-4 text-xs font-medium {transitionClass} {isDropTarget
          ? 'border-[var(--accent-primary,#0f766e)] bg-[var(--accent-soft,#e6f4f1)]/70 text-[var(--accent-ink,#115e59)]'
          : `${colorStyle.emptyBorderClass} ${colorStyle.mutedTextClass}`}"
      >
        Drop Cards or Groups here
      </div>
    {:else}
      {#each children as child (child.kind === "group" ? child.group.id : child.card.id)}
        {#if child.kind === "group"}
          <GroupContainer group={child.group} />
        {:else}
          <CardItem card={child.card} nested={true} />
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
      class="absolute top-3 bottom-3 -right-2.5 w-5 cursor-ew-resize flex items-center justify-center group/handle"
      title="Drag to adjust wrap width"
    >
      <span
        class="w-1 h-10 rounded-full transition-[width,height,background-color] duration-150 ease-out motion-reduce:transition-none {colorStyle.handleClass} group-hover/handle:w-1.5 group-hover/handle:h-12"
      ></span>
    </div>
  {/if}
</section>
