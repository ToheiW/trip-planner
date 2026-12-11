<script lang="ts">
  export type TravelIconKind =
    | "pin"
    | "driving"
    | "transit"
    | "walking"
    | "route"
    | "external-link";

  interface Props {
    kind: TravelIconKind;
    size?: number;
    class?: string;
  }

  let { kind, size = 14, class: className = "" }: Props = $props();
</script>

{#if kind === "pin"}
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    class={className}
  >
    <path d="M8 14.2s4.5-3.7 4.5-7.4a4.5 4.5 0 1 0-9 0c0 3.7 4.5 7.4 4.5 7.4Z" />
    <circle cx="8" cy="6.8" r="1.6" />
  </svg>
{:else if kind === "driving"}
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    class={className}
  >
    <path d="M2.5 9.5 3.8 5.6A1.5 1.5 0 0 1 5.2 4.5h5.6a1.5 1.5 0 0 1 1.4 1.1l1.3 3.9" />
    <rect x="2" y="9" width="12" height="3.5" rx="1" />
    <circle cx="4.5" cy="12.8" r="0.9" />
    <circle cx="11.5" cy="12.8" r="0.9" />
  </svg>
{:else if kind === "transit"}
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    class={className}
  >
    <rect x="3.2" y="2.2" width="9.6" height="9.6" rx="2" />
    <path d="M3.2 7.2h9.6" />
    <path d="M5.5 11.8 4 14" />
    <path d="M10.5 11.8 12 14" />
    <circle cx="5.6" cy="9.6" r="0.6" fill="currentColor" stroke="none" />
    <circle cx="10.4" cy="9.6" r="0.6" fill="currentColor" stroke="none" />
  </svg>
{:else if kind === "walking"}
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    class={className}
  >
    <circle cx="8.5" cy="2.8" r="1.3" />
    <path d="M8.2 5.2 6.8 9.2l2.7 1.8.8 3.2" />
    <path d="M6.8 9.2 5 14.2" />
    <path d="M5.4 7.3 7.8 5.6l2.5 1.6 1.5-.6" />
  </svg>
{:else if kind === "route"}
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    class={className}
  >
    <circle cx="3.5" cy="12" r="1.7" />
    <circle cx="12.5" cy="4" r="1.7" />
    <path d="M5.2 12H8a2 2 0 0 0 0-4H7.5a2 2 0 0 1 0-4h3.3" />
  </svg>
{:else}
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    class={className}
  >
    <path d="M9.5 2.5h4v4" />
    <path d="M13.5 2.5 7.5 8.5" />
    <path d="M12 9.2v3.3a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h3.3" />
  </svg>
{/if}
