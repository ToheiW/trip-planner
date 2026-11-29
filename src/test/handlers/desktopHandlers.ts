import type { DesktopHandlers, ItineraryHandlers } from "../stubServices";
import type { ScenarioData } from "../scenarioData";

export interface DesktopResponseLog {
  openedUrls: string[];
  exportedHtmlCalls: unknown[];
  printedPdfCalls: unknown[];
}

export function desktopHandlers(data: ScenarioData, log: DesktopResponseLog): DesktopHandlers {
  return {
    openExternalUrl: async (url) => { log.openedUrls.push(url); },
    readClipboardText: async () => data.clipboardText,
    readClipboardImage: async () => structuredClone(data.clipboardImage),
    pickImageFiles: async (options) => options?.multiple === false
      ? data.pickedImageFiles.slice(0, 1) : [...data.pickedImageFiles],
    resolveImageSrc: (path) => `asset://${path}`,
    onNativeFileDrop: () => () => {},
  };
}

export function itineraryHandlers(log: DesktopResponseLog): ItineraryHandlers {
  return {
    saveItineraryHtml: async (input) => {
      log.exportedHtmlCalls.push(structuredClone(input));
      return "/tmp/itinerary.html";
    },
    printItineraryPdf: async (input) => { log.printedPdfCalls.push(structuredClone(input)); },
  };
}
