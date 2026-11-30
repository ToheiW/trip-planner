<script lang="ts">
  import { useCanvas } from "../canvas/canvasContext";

  const canvas = useCanvas();
</script>

{#if canvas.pendingDeleteCard}
  <div
    class="fixed inset-0 z-50 bg-slate-900/40 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="delete-scheduled-card-heading"
  >
    <div class="w-full max-w-md rounded-xl bg-white shadow-xl border border-slate-200 p-5 space-y-4">
      <h2 id="delete-scheduled-card-heading" class="text-base font-semibold text-slate-900">
        Delete Scheduled Card
      </h2>
      <p class="text-sm text-slate-600">
        <span class="font-medium text-slate-900"
          >"{canvas.pendingDeleteCard.title ?? canvas.pendingDeleteCard.sourceUrl ?? "This Card"}"</span
        >
        is linked to one or more Schedule Entries. Choose what to do with those entries:
      </p>
      <div class="flex flex-col gap-2 pt-1">
        <button
          type="button"
          onclick={() =>
            canvas.pendingDeleteCard &&
            void canvas.confirmDeleteCard(canvas.pendingDeleteCard.id, "delete_entries")}
          class="w-full px-3.5 py-2 text-sm font-medium rounded-lg bg-red-600 text-white hover:bg-red-700 transition"
        >
          Delete Schedule Entries
        </button>
        <button
          type="button"
          onclick={() =>
            canvas.pendingDeleteCard &&
            void canvas.confirmDeleteCard(canvas.pendingDeleteCard.id, "detach_entries")}
          class="w-full px-3.5 py-2 text-sm font-medium rounded-lg border border-slate-300 text-slate-800 bg-white hover:bg-slate-50 transition"
        >
          Keep as Standalone Entries
        </button>
        <button
          type="button"
          onclick={() => canvas.cancelPendingDelete()}
          class="w-full px-3.5 py-2 text-sm font-medium rounded-lg text-slate-600 hover:bg-slate-100 transition"
        >
          Cancel
        </button>
      </div>
    </div>
  </div>
{/if}
