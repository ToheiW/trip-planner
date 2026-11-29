import type { FrontendServices } from "../lib/platform/adapter";
import { snapshotFixtures, type ScenarioSeed } from "./scenarioData";
import { createStubServices, type DesktopHandlers, type ItineraryHandlers, type VaultHandlers } from "./stubServices";

export interface ResponseLog {
  openedUrls: string[];
  exportedHtmlCalls: Array<{ tripId: string; includeBackupIdeas: boolean; defaultFilename?: string }>;
  printedPdfCalls: Array<{ tripId: string; includeBackupIdeas: boolean }>;
}

export interface WorkflowScenario { services: FrontendServices; log: ResponseLog }

/** Immutable initial reads; each test opts into the exact Vault commands it uses. */
export function createWorkflowScenario(
  seed: ScenarioSeed = {},
  vault: VaultHandlers = {},
  desktop: DesktopHandlers = {},
  itinerary: ItineraryHandlers = {},
): WorkflowScenario {
  const { trips, snapshots } = snapshotFixtures(seed);
  const log: ResponseLog = { openedUrls: [], exportedHtmlCalls: [], printedPdfCalls: [] };
  return {
    services: createStubServices({
      vaultPath: seed.vaultPath, trips, snapshots, vault,
      desktop: {
        readClipboardText: async () => seed.clipboardText ?? null,
        readClipboardImage: async () => seed.clipboardImage ?? null,
        pickImageFiles: async () => [...(seed.pickedImageFiles ?? [])],
        openExternalUrl: async (url) => { log.openedUrls.push(url); },
        ...desktop,
      },
      itinerary: {
        saveItineraryHtml: async (input) => {
          log.exportedHtmlCalls.push(input);
          return "/tmp/itinerary.html";
        },
        printItineraryPdf: async (input) => { log.printedPdfCalls.push(input); },
        ...itinerary,
      },
    }),
    log,
  };
}
