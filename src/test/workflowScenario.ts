import type { FrontendServices } from "../lib/platform/adapter";
import { createScenarioData, type ScenarioData, type ScenarioSeed } from "./scenarioData";
import { createStubServices, type VaultHandlers } from "./stubServices";
import { canvasHandlers } from "./handlers/canvasHandlers";
import { desktopHandlers, itineraryHandlers, type DesktopResponseLog } from "./handlers/desktopHandlers";
import { groupHandlers } from "./handlers/groupHandlers";
import { readScheduleDays, scheduleHandlers } from "./handlers/scheduleHandlers";
import { tripHandlers } from "./handlers/tripHandlers";

export type ScenarioPack = "trips" | "schedule" | "canvas" | "groups" | "desktop" | "itinerary";

export interface WorkflowScenario {
  services: FrontendServices;
  data: ScenarioData;
  log: DesktopResponseLog;
}

export function createWorkflowScenario(seed: ScenarioSeed, packs: ScenarioPack[]): WorkflowScenario {
  const data = createScenarioData(seed);
  const log: DesktopResponseLog = { openedUrls: [], exportedHtmlCalls: [], printedPdfCalls: [] };
  const vault: VaultHandlers = {
    ...(packs.includes("trips") ? tripHandlers(data) : {}),
    ...(packs.includes("schedule") ? scheduleHandlers(data) : {}),
    ...(packs.includes("canvas") ? canvasHandlers(data) : {}),
    ...(packs.includes("groups") ? groupHandlers(data) : {}),
    getTripSnapshot: async (tripId) => ({
      cards: packs.includes("canvas") ? structuredClone(data.cards.filter((card) => card.tripId === tripId)) : [],
      groups: packs.includes("groups") ? structuredClone(data.groups.filter((group) => group.tripId === tripId)) : [],
      scheduleDays: packs.includes("schedule") ? readScheduleDays(data, tripId) : [],
    }),
  };
  const services = createStubServices({
    vault,
    desktop: packs.includes("desktop") ? desktopHandlers(data, log) : undefined,
    itinerary: packs.includes("itinerary") ? itineraryHandlers(log) : undefined,
  });
  return { services, data, log };
}
