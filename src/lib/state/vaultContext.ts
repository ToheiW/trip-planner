import { getContext, setContext } from "svelte";
import type { VaultState } from "./VaultState.svelte";

const VAULT_CONTEXT = Symbol("VaultState");

export function setVaultContext(vault: VaultState): VaultState {
  setContext(VAULT_CONTEXT, vault);
  return vault;
}

export function useVault(): VaultState {
  const vault = getContext<VaultState | undefined>(VAULT_CONTEXT);
  if (!vault) {
    throw new Error("VaultState is unavailable outside the root provider");
  }
  return vault;
}
