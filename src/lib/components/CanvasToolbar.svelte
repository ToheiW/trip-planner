<script lang="ts">
  import { useCanvas } from "../canvas/canvasContext";

  const canvas = useCanvas();
</script>

<div
  class="h-11 px-4 border-b border-slate-200 bg-white/95 backdrop-blur flex items-center justify-between gap-3 shrink-0 z-10"
  role="toolbar"
  aria-label="Canvas Toolbar"
>
  <div class="flex items-center gap-2">
    <button
      type="button"
      onclick={() => void canvas.addBlankCard()}
      class="px-3 py-1.5 text-xs font-medium rounded-lg bg-blue-600 text-white hover:bg-blue-700 transition"
    >
      + Add Card
    </button>
    <button
      type="button"
      onclick={() => void canvas.addGroup()}
      class="px-3 py-1.5 text-xs font-medium rounded-lg border border-slate-300 bg-white text-slate-700 hover:bg-slate-50 transition"
    >
      + Add Group
    </button>
    <button
      type="button"
      onclick={() => void canvas.importImages()}
      class="px-3 py-1.5 text-xs font-medium rounded-lg border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
    >
      Import Images
    </button>
  </div>

  <div class="flex items-center gap-1.5">
    <button
      type="button"
      aria-label="Zoom Out"
      onclick={() => canvas.zoomOut()}
      class="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
    >
      −
    </button>
    <span
      class="w-12 text-center text-xs font-medium text-slate-600 tabular-nums"
      data-testid="zoom-indicator"
    >
      {Math.round(canvas.zoom * 100)}%
    </span>
    <button
      type="button"
      aria-label="Zoom In"
      onclick={() => canvas.zoomIn()}
      class="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
    >
      +
    </button>
    <button
      type="button"
      onclick={() => canvas.fitAll()}
      class="px-2.5 py-1 text-xs font-medium rounded-md border border-slate-300 text-slate-700 bg-white hover:bg-slate-50 transition"
    >
      Fit All
    </button>
    <div class="w-px h-4 bg-slate-200 mx-1"></div>
    <button
      type="button"
      disabled={!canvas.hasSelection}
      onclick={() => void canvas.deleteSelected()}
      class="px-2.5 py-1 text-xs font-medium rounded-md border border-red-200 text-red-600 bg-white hover:bg-red-50 disabled:opacity-40 disabled:pointer-events-none transition"
    >
      Delete
    </button>
  </div>
</div>
