<script lang="ts">
  import Canvas from "../lib/components/Canvas.svelte";
  import { setVaultContext } from "../lib/state/vaultContext";
  import type { VaultState } from "../lib/state/VaultState.svelte";

  let { vault }: { vault: VaultState } = $props();
  // svelte-ignore state_referenced_locally
  setVaultContext(vault);
</script>

<div class="h-screen w-screen flex flex-col">
  <Canvas />
</div>
