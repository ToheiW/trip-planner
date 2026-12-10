<script lang="ts">
  import { useCanvas } from "../canvas/canvasContext";
  import { useVault } from "../state/vaultContext";

  const canvas = useCanvas();
  const vault = useVault();

  let dialogEl = $state<HTMLElement | null>(null);
  let closeBtnEl = $state<HTMLButtonElement | null>(null);
  let imageFailed = $state(false);

  let isOpen = $derived(Boolean(canvas.lightboxCard && canvas.lightboxCard.imagePath));

  let imageCards = $derived(vault.cards.filter((c) => c.imagePath !== null));
  let currentIndex = $derived(
    canvas.lightboxCard
      ? imageCards.findIndex((c) => c.id === canvas.lightboxCard?.id)
      : -1,
  );
  let hasMultiple = $derived(imageCards.length > 1 && currentIndex >= 0);

  let sourceHost = $derived.by(() => {
    const raw = canvas.lightboxCard?.sourceUrl;
    if (!raw) return null;
    try {
      return new URL(raw).hostname.replace(/^www\./, "");
    } catch {
      return raw;
    }
  });

  $effect(() => {
    void canvas.lightboxCard?.imagePath;
    imageFailed = false;
  });

  $effect(() => {
    if (!isOpen) return;
    const previouslyFocused = document.activeElement as HTMLElement | null;
    window.addEventListener("keydown", handleWindowKeyDown, true);
    queueMicrotask(() => {
      if (closeBtnEl?.isConnected) {
        closeBtnEl.focus();
      } else {
        dialogEl?.focus();
      }
    });
    return () => {
      window.removeEventListener("keydown", handleWindowKeyDown, true);
      if (previouslyFocused?.isConnected) {
        previouslyFocused.focus();
      }
    };
  });

  function stepImage(delta: number) {
    if (!hasMultiple) return;
    const nextIndex = (currentIndex + delta + imageCards.length) % imageCards.length;
    const target = imageCards[nextIndex];
    if (target) {
      canvas.openLightbox(target.id);
    }
  }

  function handleWindowKeyDown(event: KeyboardEvent) {
    if (event.key === "ArrowLeft" && hasMultiple) {
      event.preventDefault();
      event.stopImmediatePropagation();
      stepImage(-1);
      return;
    }
    if (event.key === "ArrowRight" && hasMultiple) {
      event.preventDefault();
      event.stopImmediatePropagation();
      stepImage(1);
      return;
    }
    if (event.key === "Tab" && dialogEl) {
      const focusables = Array.from(
        dialogEl.querySelectorAll<HTMLElement>(
          'button:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])',
        ),
      );
      if (focusables.length === 0) {
        event.preventDefault();
        dialogEl.focus();
        return;
      }

      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement as HTMLElement | null;

      if (event.shiftKey) {
        if (active === first || active === dialogEl || !dialogEl.contains(active)) {
          event.preventDefault();
          last.focus();
        }
      } else if (active === last || !dialogEl.contains(active)) {
        event.preventDefault();
        first.focus();
      }
      return;
    }

    if (
      event.key !== "Escape" &&
      !(event.target instanceof Node && dialogEl?.contains(event.target))
    ) {
      event.stopImmediatePropagation();
      if (
        event.code === "Space" ||
        event.key === " " ||
        event.key === "Backspace" ||
        event.key === "Delete"
      ) {
        event.preventDefault();
      }
    }
  }
</script>

{#if canvas.lightboxCard && canvas.lightboxCard.imagePath}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    bind:this={dialogEl}
    role="dialog"
    aria-modal="true"
    aria-label="Image Lightbox"
    tabindex="-1"
    onkeydown={(e) => {
      if (e.key !== "Escape") e.stopPropagation();
    }}
    onpointerdown={(e) => e.stopPropagation()}
    onwheel={(e) => e.stopPropagation()}
    onclick={(e) => {
      if (e.target === e.currentTarget) canvas.closeLightbox();
    }}
    class="lightbox-backdrop fixed inset-0 z-50 bg-[var(--scrim-lightbox,rgba(12,10,9,0.9))] backdrop-blur-md flex flex-col"
  >
    <div class="flex items-center justify-between gap-4 px-5 py-3.5 shrink-0 pointer-events-none">
      <div class="flex items-center gap-2.5 min-w-0">
        {#if canvas.lightboxCard.title}
          <p class="text-sm font-medium text-white/95 truncate max-w-[60vw]">
            {canvas.lightboxCard.title}
          </p>
        {/if}
        {#if hasMultiple}
          <span
            class="px-2 py-0.5 rounded-md bg-white/10 border border-white/10 text-[11px] font-medium text-white/80 tabular-nums shrink-0"
          >
            {currentIndex + 1} / {imageCards.length}
          </span>
        {/if}
      </div>

      <button
        bind:this={closeBtnEl}
        type="button"
        aria-label="Close lightbox"
        onclick={() => canvas.closeLightbox()}
        class="pointer-events-auto h-9 px-3 rounded-lg bg-white/10 hover:bg-white/20 text-white border border-white/15 inline-flex items-center gap-1.5 text-xs font-medium shrink-0 transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/80 focus-visible:ring-offset-1 focus-visible:ring-offset-stone-950"
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class="w-3.5 h-3.5 shrink-0"
        >
          <path d="M4 4l8 8M12 4l-8 8" />
        </svg>
        <kbd aria-hidden="true" class="text-[10px] text-white/65 font-sans">Esc</kbd>
      </button>
    </div>

    <div class="relative flex-1 min-h-0 flex items-center justify-center px-14 py-2 pointer-events-none">
      {#if hasMultiple}
        <button
          type="button"
          aria-label="Previous image"
          title="Previous image (←)"
          onclick={() => stepImage(-1)}
          class="pointer-events-auto absolute left-4 top-1/2 -translate-y-1/2 w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white border border-white/15 inline-flex items-center justify-center transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/80 focus-visible:ring-offset-1 focus-visible:ring-offset-stone-950"
        >
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.75"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-4 h-4"
          >
            <path d="M10 3.5L5.5 8 10 12.5" />
          </svg>
        </button>

        <button
          type="button"
          aria-label="Next image"
          title="Next image (→)"
          onclick={() => stepImage(1)}
          class="pointer-events-auto absolute right-4 top-1/2 -translate-y-1/2 w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white border border-white/15 inline-flex items-center justify-center transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/80 focus-visible:ring-offset-1 focus-visible:ring-offset-stone-950"
        >
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.75"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-4 h-4"
          >
            <path d="M6 3.5L10.5 8 6 12.5" />
          </svg>
        </button>
      {/if}

      {#if imageFailed}
        <div
          class="lightbox-stage pointer-events-auto rounded-xl border border-white/15 bg-white/5 px-6 py-8 text-center max-w-sm flex flex-col items-center gap-2"
        >
          <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
            class="w-8 h-8 text-white/50"
          >
            <rect x="3" y="4" width="18" height="16" rx="2" />
            <path d="M3 16l5-5 4 4 3-3 6 6" />
            <path d="M3 3l18 18" />
          </svg>
          <p class="text-sm font-medium text-white/90">Image couldn't be loaded</p>
          <p class="text-xs text-stone-300 leading-relaxed">
            The file may have been moved or removed from your Vault.
          </p>
        </div>
      {:else}
        <img
          src={vault.resolveImageSrc(canvas.lightboxCard.imagePath)}
          alt={canvas.lightboxCard.title ?? "Trip inspiration"}
          onerror={() => (imageFailed = true)}
          class="lightbox-stage pointer-events-auto max-w-full max-h-full object-contain rounded-lg shadow-2xl ring-1 ring-white/10 select-none"
        />
      {/if}
    </div>

    {#if canvas.lightboxCard.notes || canvas.lightboxCard.sourceUrl}
      <div class="shrink-0 px-5 pb-4 pt-2 flex justify-center pointer-events-none">
        <div class="pointer-events-auto max-w-2xl flex flex-col items-center gap-1.5 text-center">
          {#if canvas.lightboxCard.notes}
            <p class="text-xs text-stone-300 line-clamp-2 break-words">
              {canvas.lightboxCard.notes}
            </p>
          {/if}
          {#if canvas.lightboxCard.sourceUrl && sourceHost}
            <button
              type="button"
              onclick={() =>
                canvas.lightboxCard?.sourceUrl && canvas.openUrl(canvas.lightboxCard.sourceUrl)}
              class="inline-flex items-center gap-1 text-xs text-teal-300 hover:text-teal-200 underline-offset-2 hover:underline rounded px-1.5 py-0.5 transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/80 focus-visible:ring-offset-1 focus-visible:ring-offset-stone-950"
            >
              <span class="truncate max-w-md">{sourceHost}</span>
              <svg
                viewBox="0 0 16 16"
                fill="none"
                stroke="currentColor"
                stroke-width="1.75"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
                class="w-3 h-3 shrink-0"
              >
                <path d="M6.5 3.5H3.75a1 1 0 0 0-1 1v7.75a1 1 0 0 0 1 1h7.75a1 1 0 0 0 1-1V9.5M9.5 2.75h3.75v3.75M13.25 2.75L7.5 8.5" />
              </svg>
            </button>
          {/if}
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  @media (prefers-reduced-motion: no-preference) {
    .lightbox-backdrop {
      animation: lightbox-fade-in 160ms cubic-bezier(0.16, 1, 0.3, 1);
    }

    .lightbox-stage {
      animation: lightbox-stage-in 160ms cubic-bezier(0.16, 1, 0.3, 1);
    }

    @keyframes lightbox-fade-in {
      from {
        opacity: 0;
      }
      to {
        opacity: 1;
      }
    }

    @keyframes lightbox-stage-in {
      from {
        opacity: 0;
        transform: scale(0.985);
      }
      to {
        opacity: 1;
        transform: scale(1);
      }
    }
  }
</style>
