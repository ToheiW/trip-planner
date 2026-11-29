<script lang="ts">
  import type { Group } from "../domain/types";
  import { CANVAS_BOUNDS } from "../canvas/bounds";
  import { GROUP_COLORS, getGroupColorStyle } from "../canvas/groups";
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
  const onEditGroupTitleChange = (value: string) => { editGroupTitle = value; };
  const onEditGroupColorChange = (value: string) => { editGroupColor = value; };
  const onGroupPointerDown = canvas.groupPointerDown.bind(canvas);
  const onWrapWidthPointerDown = canvas.wrapWidthPointerDown.bind(canvas);
  const onStartEditGroup = (target: Group) => {
    editGroupTitle = target.title;
    editGroupColor = target.color;
    editGroupError = null;
    canvas.editGroup(target);
  };
  const onSaveEditGroup = async (event: SubmitEvent) => {
    event.preventDefault();
    try {
      await vault.updateGroup({ id: group.id, title: editGroupTitle, color: editGroupColor });
      canvas.closeGroupEditor();
    } catch (error) { editGroupError = error instanceof Error ? error.message : String(error); }
  };
  const onCancelEditGroup = canvas.closeGroupEditor.bind(canvas);

  let isTopLevel = $derived(group.parentGroupId === null);
  let colorStyle = $derived(getGroupColorStyle(group.color));
  let children = $derived(vault.childrenOfGroup(group.id));
  let isSelected = $derived(selectedGroupId === group.id);
  let isEditing = $derived(editingGroupId === group.id);
  let isDropTarget = $derived(dropTargetGroupId === group.id);
  let isDropRejected = $derived(dropRejectedGroupId === group.id);

  let groupStyle = $derived(
    isTopLevel
      ? `left: ${group.posX}px; top: ${group.posY}px; ${
          group.wrapWidth !== null
            ? `width: ${group.wrapWidth}px;`
            : `min-width: ${CANVAS_BOUNDS.groupWrapWidth.min}px; max-width: 600px;`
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
        {#if editGroupError}
          <p class="text-xs text-red-600">{editGroupError}</p>
        {/if}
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
      class="absolute top-2 bottom-2 -right-1.5 w-3 cursor-ew-resize flex items-center justify-center group"
      title="Drag to adjust wrap width"
    >
      <span class="w-1 h-8 rounded-full bg-slate-400/50 group-hover:bg-blue-500 transition"></span>
    </div>
  {/if}
</section>
