<script lang="ts">
  import { useCanvas } from "../canvas/canvasContext";
  import { useVault } from "../state/vaultContext";

  const canvas = useCanvas();
  const vault = useVault();
</script>

{#if canvas.lightboxCard && canvas.lightboxCard.imagePath}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="dialog"
    aria-modal="true"
    aria-label="Image Lightbox"
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) canvas.closeLightbox();
    }}
    class="fixed inset-0 z-50 bg-slate-950/85 backdrop-blur-sm flex items-center justify-center p-6"
  >
    <div class="relative max-w-[90vw] max-h-[90vh] flex flex-col items-center">
      <button
        type="button"
        aria-label="Close lightbox"
        onclick={() => canvas.closeLightbox()}
        class="absolute -top-3 -right-3 w-8 h-8 rounded-full bg-white text-slate-800 shadow-lg flex items-center justify-center text-sm font-bold hover:bg-slate-100 transition"
      >
        ✕
      </button>
      <img
        src={vault.resolveImageSrc(canvas.lightboxCard.imagePath)}
        alt={canvas.lightboxCard.title ?? "Trip inspiration"}
        class="max-w-[90vw] max-h-[85vh] object-contain rounded-lg shadow-2xl"
      />
      {#if canvas.lightboxCard.title}
        <p class="mt-3 text-sm font-medium text-white/90">{canvas.lightboxCard.title}</p>
      {/if}
    </div>
  </div>
{/if}
