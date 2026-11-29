import { invoke } from "@tauri-apps/api/core";
import type { PlatformAdapter } from "./adapter";
import type { Trip } from "../domain/types";

type HarnessAction = () => Promise<unknown>;

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function installTauriBoundaryHarness(adapter: PlatformAdapter): void {
  let trip: Trip | undefined;
  const root = document.createElement("section");
  root.id = "tauri-boundary-harness";

  const result = document.createElement("pre");
  result.id = "tauri-boundary-result";
  result.dataset.status = "idle";

  const addAction = (name: string, action: HarnessAction) => {
    const button = document.createElement("button");
    button.id = `tauri-boundary-${name}`;
    button.addEventListener("click", async () => {
      result.dataset.status = "running";
      try {
        result.textContent = JSON.stringify(await action());
        result.dataset.status = "done";
      } catch (error) {
        result.textContent = JSON.stringify({
          harnessError: errorMessage(error),
        });
        result.dataset.status = "failed";
      }
    });
    root.append(button);
  };

  addAction("mutation", async () => {
    trip = await adapter.createTrip({
      title: "Boundary Trip",
      startDate: "2030-04-12",
      dayCount: 2,
    });
    return trip;
  });

  addAction("snapshot", async () => {
    if (!trip) throw new Error("Run the mutation action first");
    return adapter.getTripSnapshot(trip.id);
  });

  addAction("errors", async () => {
    let vaultError = "";
    let ipcError = "";

    try {
      await adapter.getTripSnapshot("missing-trip");
    } catch (error) {
      vaultError = errorMessage(error);
    }

    try {
      await invoke("not_a_registered_command");
    } catch (error) {
      ipcError = errorMessage(error);
    }

    return { vaultError, ipcError };
  });

  root.append(result);
  document.body.append(root);
}
