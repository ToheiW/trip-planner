import { describe, expect, it, vi } from "vitest";
import { createStubServices, makeScheduleDays } from "../../test/stubServices";
import type { DesktopOperations, ItineraryOperations, MapOperations } from "./adapter";
import { VaultState } from "../state/VaultState.svelte";
import type { Trip } from "../domain/types";

const trip: Trip = {
  id: "trip-1",
  title: "Siquijor Island",
  startDate: "2026-06-12",
  currency: "CNY", budgetMinor: null, cameraX: 0,
  cameraY: 0,
  cameraZoom: 1,
  cameraInitialized: true,
  dayCount: 2,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

describe("frontend service boundaries", () => {
  it("routes desktop and Itinerary workflows through interfaces separate from Vault persistence", async () => {
    const vault = createStubServices({
      trips: [trip],
      snapshots: { "trip-1": { cards: [], groups: [], scheduleDays: makeScheduleDays(trip) } },
    });
    const desktop: DesktopOperations = {
      openExternalUrl: vi.fn().mockResolvedValue(undefined),
      readClipboardText: vi.fn().mockResolvedValue(null),
      readClipboardImage: vi.fn().mockResolvedValue(null),
      pickImageFiles: vi.fn().mockResolvedValue([]),
      resolveImageSrc: vi.fn((path: string) => `asset://${path}`),
      onNativeFileDrop: vi.fn(() => () => {}),
    };
    const itinerary: ItineraryOperations = {
      saveItineraryHtml: vi.fn().mockResolvedValue("/tmp/siquijor-island.html"),
      printItineraryPdf: vi.fn().mockResolvedValue(undefined),
    };
    const state = new VaultState({ vault: vault.vault, desktop, itinerary });

    await state.load();
    expect(state.resolveImageSrc("assets/card.png")).toBe("asset://assets/card.png");
    await state.openExternalUrl("https://example.com");
    await expect(state.saveItineraryHtml(true)).resolves.toBe("/tmp/siquijor-island.html");
    await state.printItineraryPdf(false);

    expect(desktop.openExternalUrl).toHaveBeenCalledWith("https://example.com");
    expect(itinerary.saveItineraryHtml).toHaveBeenCalledWith({
      tripId: "trip-1",
      includeBackupIdeas: true,
      includeBudget: false,
      defaultFilename: "siquijor-island.html",
    });
    expect(itinerary.printItineraryPdf).toHaveBeenCalledWith({
      tripId: "trip-1",
      includeBackupIdeas: false,
      includeBudget: false,
    });
  });

  it("preserves service rejection values for callers to distinguish", async () => {
    const services = createStubServices({
      trips: [trip],
      snapshots: { "trip-1": { cards: [], groups: [], scheduleDays: makeScheduleDays(trip) } },
    });
    const expectedFailure = { kind: "vault", message: "Trip trip-1 not found" };
    const itinerary: ItineraryOperations = {
      saveItineraryHtml: vi.fn().mockRejectedValue(expectedFailure),
      printItineraryPdf: vi.fn().mockResolvedValue(undefined),
    };
    const state = new VaultState({
      vault: services.vault,
      desktop: services.desktop,
      itinerary,
    });
    await state.load();

    await expect(state.saveItineraryHtml(false)).rejects.toBe(expectedFailure);
  });

  it("routes location search and cached route lookups through MapOperations", async () => {
    const services = createStubServices({
      trips: [trip],
      snapshots: { "trip-1": { cards: [], groups: [], scheduleDays: makeScheduleDays(trip) } },
    });
    const maps: MapOperations = {
      searchLocations: vi.fn().mockResolvedValue([
        { name: "Senso-ji", address: "Tokyo", latitude: 35.7148, longitude: 139.7967 },
      ]),
      resolveRoute: vi.fn().mockResolvedValue({
        originLatE5: 3571480,
        originLngE5: 13979670,
        destLatE5: 3565948,
        destLngE5: 13970056,
        travelMode: "transit",
        distanceMeters: 11200,
        durationSeconds: 1800,
        source: "mapkit",
        fetchedAt: "2026-01-01T00:00:00Z",
      }),
      getCachedRoutes: vi.fn().mockResolvedValue([]),
    };
    const state = new VaultState({
      vault: services.vault,
      desktop: services.desktop,
      itinerary: services.itinerary,
      maps,
    });
    await state.load();

    const results = await state.searchLocations("Senso-ji");
    expect(results).toHaveLength(1);
    expect(maps.searchLocations).toHaveBeenCalledWith("Senso-ji", null);
    state.dispose();
  });
});
