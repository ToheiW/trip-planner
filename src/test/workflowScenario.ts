import type { ExportItineraryInput } from "../lib/domain/types";
import type { FrontendServices } from "../lib/platform/adapter";
import { snapshotFixtures, type ScenarioSeed } from "./scenarioData";
import {
  createStubServices,
  type DesktopHandlers,
  type ItineraryHandlers,
  type MapHandlers,
  type VaultHandlers,
} from "./stubServices";

export interface ResponseLog {
  openedUrls: string[];
  exportedHtmlCalls: ExportItineraryInput[];
  printedPdfCalls: ExportItineraryInput[];
}

export interface WorkflowScenario { services: FrontendServices; log: ResponseLog }

/** Immutable initial reads; each test opts into the exact Vault commands it uses. */
export function createWorkflowScenario(
  seed: ScenarioSeed = {},
  vault: VaultHandlers = {},
  desktop: DesktopHandlers = {},
  itinerary: ItineraryHandlers = {},
  maps: MapHandlers = {},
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
      maps,
    }),
    log,
  };
}
