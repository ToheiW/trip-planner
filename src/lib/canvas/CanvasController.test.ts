import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Card, Group, Trip, TripSnapshot } from "../domain/types";
import type { CanvasGeometryAdapter, CanvasSurfaceRect } from "./geometry";
import { CanvasController } from "./CanvasController.svelte";
import { VaultState } from "../state/VaultState.svelte";
import { createWorkflowScenario } from "../../test/workflowScenario";
import { makeScheduleDays } from "../../test/stubServices";
import type { ScenarioSeed } from "../../test/scenarioData";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "trip-1",
    title: "Siquijor",
    startDate: "2026-06-12",
    currency: "CNY", budgetMinor: null, cameraX: 0,
    cameraY: 0,
    cameraZoom: 1,
    cameraInitialized: true,
    dayCount: 2,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

export function makeCard(overrides: Partial<Card> = {}): Card {
  return {
    id: "card-1",
    tripId: "trip-1",
    groupId: null,
    categoryId: null,
    sortOrder: 0,
    title: "Coco Grove",
    notes: null,
    sourceUrl: null,
    imagePath: null,
    imageFit: "fill",
    posX: 100,
    posY: 120,
    width: 240,
    imageHeight: 160,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

export function makeGroup(overrides: Partial<Group> = {}): Group {
  return {
    id: "group-1",
    tripId: "trip-1",
    parentGroupId: null,
    title: "Stays",
    color: "sky",
    sortOrder: 0,
    posX: 100,
    posY: 100,
    wrapWidth: null,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function createFakeGeometry(
  surface: CanvasSurfaceRect = { left: 0, top: 0, width: 900, height: 600 },
  overrides: Partial<CanvasGeometryAdapter> = {}
): CanvasGeometryAdapter {
  return {
    measureSurface: () => surface,
    measureGroupWidth: () => null,
    findDropTargetGroup: () => null,
    computeDropTargetIndex: () => null,
    ...overrides,
  };
}

async function setupController(
  seed: ScenarioSeed = {},
  vaultOverrides: Parameters<typeof createWorkflowScenario>[1] = {},
  surface?: CanvasSurfaceRect,
  geometryOverrides?: Partial<CanvasGeometryAdapter>
) {
  const scenario = createWorkflowScenario(seed, vaultOverrides);
  const vault = new VaultState(scenario.services);
  await vault.load();
  const geometry = createFakeGeometry(surface, geometryOverrides);
  const controller = new CanvasController(vault, geometry);
  flushSync();
  return { controller, vault, services: scenario.services, scenario, geometry };
}

describe("CanvasController", () => {
  it("converts client coordinates to world coordinates and calculates center placement", async () => {
    const { controller } = await setupController(
      {
        initialTrips: [
          makeTrip({
            id: "trip-1",
            cameraX: 100,
            cameraY: -50,
            cameraZoom: 2,
            cameraInitialized: true,
          }),
        ],
      },
      {},
      { left: 40, top: 80, width: 800, height: 600 }
    );

    expect(controller.panX).toBe(100);
    expect(controller.panY).toBe(-50);
    expect(controller.zoom).toBe(2);

    // client (240, 180) -> local (200, 100) -> world ((200 - 100) / 2, (100 - (-50)) / 2) = (50, 75)
    expect(controller.clientToWorld(240, 180)).toEqual({ x: 50, y: 75 });

    // center: ((800 / 2 - 100) / 2 - 120, (600 / 2 - (-50)) / 2 - 60) = (30, 115)
    expect(controller.getCenterWorld()).toEqual({ x: 30, y: 115 });

    controller.dispose();
  });

  it("pans on two-finger wheel scroll and coalesces debounced camera saves", async () => {
    vi.useFakeTimers();
    try {
      const { controller, services } = await setupController(
        { initialTrips: [makeTrip({ id: "trip-1", cameraX: 20, cameraY: 30, cameraZoom: 1 })] },
        {
          updateTripCamera: async (input) =>
            makeTrip({
              id: input.tripId,
              cameraX: input.cameraX,
              cameraY: input.cameraY,
              cameraZoom: input.cameraZoom,
              cameraInitialized: true,
            }),
        }
      );

      const preventDefault = vi.fn();
      controller.handleCanvasWheel({
        deltaX: 40,
        deltaY: -15,
        ctrlKey: false,
        metaKey: false,
        clientX: 200,
        clientY: 200,
        preventDefault,
      });

      expect(preventDefault).toHaveBeenCalledTimes(1);
      expect(controller.panX).toBe(-20);
      expect(controller.panY).toBe(45);
      expect(controller.zoom).toBe(1);

      // Second scroll within debounce window coalesces into one save
      await vi.advanceTimersByTimeAsync(50);
      expect(services.vault.updateTripCamera).not.toHaveBeenCalled();

      controller.handleCanvasWheel({
        deltaX: 10,
        deltaY: 25,
        ctrlKey: false,
        metaKey: false,
        clientX: 200,
        clientY: 200,
      });

      expect(controller.panX).toBe(-30);
      expect(controller.panY).toBe(20);

      await vi.advanceTimersByTimeAsync(79);
      expect(services.vault.updateTripCamera).not.toHaveBeenCalled();

      await vi.advanceTimersByTimeAsync(1);
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(1);
      expect(services.vault.updateTripCamera).toHaveBeenCalledWith({
        tripId: "trip-1",
        cameraX: -30,
        cameraY: 20,
        cameraZoom: 1,
      });

      controller.dispose();
    } finally {
      vi.useRealTimers();
    }
  });

  it("zooms anchored at cursor on ctrlKey pinch and metaKey Cmd+scroll and clamps to shared zoom bounds", async () => {
    vi.useFakeTimers();
    try {
      const { controller, services } = await setupController(
        { initialTrips: [makeTrip({ id: "trip-1", cameraX: 0, cameraY: 0, cameraZoom: 1 })] },
        {
          updateTripCamera: async (input) =>
            makeTrip({
              id: input.tripId,
              cameraX: input.cameraX,
              cameraY: input.cameraY,
              cameraZoom: input.cameraZoom,
              cameraInitialized: true,
            }),
        },
        { left: 50, top: 40, width: 900, height: 600 }
      );

      // Trackpad pinch (ctrlKey) zooming in at client (350, 240) -> local (300, 200), world (300, 200)
      const worldBeforePinch = controller.clientToWorld(350, 240);
      controller.handleCanvasWheel({
        deltaX: 0,
        deltaY: -100,
        ctrlKey: true,
        metaKey: false,
        clientX: 350,
        clientY: 240,
      });

      expect(controller.zoom).toBeGreaterThan(1);
      const worldAfterPinch = controller.clientToWorld(350, 240);
      expect(worldAfterPinch.x).toBeCloseTo(worldBeforePinch.x, 0);
      expect(worldAfterPinch.y).toBeCloseTo(worldBeforePinch.y, 0);

      // macOS Cmd+scroll (metaKey) zooming in at client (250, 140)
      const zoomBeforeCmd = controller.zoom;
      const worldBeforeCmd = controller.clientToWorld(250, 140);
      controller.handleCanvasWheel({
        deltaX: 0,
        deltaY: -60,
        ctrlKey: false,
        metaKey: true,
        clientX: 250,
        clientY: 140,
      });

      expect(controller.zoom).toBeGreaterThan(zoomBeforeCmd);
      const worldAfterCmd = controller.clientToWorld(250, 140);
      expect(worldAfterCmd.x).toBeCloseTo(worldBeforeCmd.x, 0);
      expect(worldAfterCmd.y).toBeCloseTo(worldBeforeCmd.y, 0);

      // Huge zoom in clamps to max 3.0
      controller.handleCanvasWheel({
        deltaX: 0,
        deltaY: -1000,
        ctrlKey: false,
        metaKey: true,
        clientX: 250,
        clientY: 140,
      });
      expect(controller.zoom).toBe(3.0);

      // Huge zoom out clamps to min 0.2
      controller.handleCanvasWheel({
        deltaX: 0,
        deltaY: 2000,
        ctrlKey: true,
        metaKey: false,
        clientX: 250,
        clientY: 140,
      });
      expect(controller.zoom).toBe(0.2);

      await vi.advanceTimersByTimeAsync(80);
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(1);
      expect(services.vault.updateTripCamera).toHaveBeenCalledWith(
        expect.objectContaining({ tripId: "trip-1", cameraZoom: 0.2 })
      );

      controller.dispose();
    } finally {
      vi.useRealTimers();
    }
  });

  it("supports toolbar zoomIn, zoomOut, and fitAll with bounds clamping and immediate persistence", async () => {
    vi.useFakeTimers();
    try {
      const { controller, services } = await setupController(
        {
          initialTrips: [makeTrip({ id: "trip-1", cameraX: 0, cameraY: 0, cameraZoom: 2.8 })],
          initialCards: [
            makeCard({ id: "c1", tripId: "trip-1", posX: 0, posY: 0, width: 240, imagePath: null }),
            makeCard({ id: "c2", tripId: "trip-1", groupId: "g1", posX: 9999, posY: 9999 }),
          ],
          initialGroups: [
            makeGroup({ id: "g1", tripId: "trip-1", posX: 500, posY: 300, wrapWidth: 500 }),
          ],
        },
        {
          updateTripCamera: async (input) =>
            makeTrip({
              id: input.tripId,
              cameraX: input.cameraX,
              cameraY: input.cameraY,
              cameraZoom: input.cameraZoom,
              cameraInitialized: true,
            }),
        },
        { left: 0, top: 0, width: 900, height: 600 }
      );

      // Schedule a debounced wheel save first, then immediately zoomIn -> cancels debounce & clamps at 3.0
      controller.handleCanvasWheel({
        deltaX: 10,
        deltaY: 10,
        ctrlKey: false,
        metaKey: false,
        clientX: 0,
        clientY: 0,
      });
      controller.zoomIn();
      expect(controller.zoom).toBe(3.0);
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(1);
      expect(services.vault.updateTripCamera).toHaveBeenLastCalledWith({
        tripId: "trip-1",
        cameraX: -10,
        cameraY: -10,
        cameraZoom: 3.0,
      });

      // Advancing timers must not trigger the superseded debounced save
      await vi.advanceTimersByTimeAsync(200);
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(1);

      // zoomOut from 3.0 -> 2.4
      controller.zoomOut();
      expect(controller.zoom).toBe(2.4);
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(2);

      // fitAll frames root Card c1 [0..240, 0..140] and root Group g1 [500..1000, 300..540]
      // ignoring nested Card c2 at (9999, 9999):
      // bounds: minX=0, maxX=1000 (W=1000), minY=0, maxY=540 (H=540)
      // surface 900x600 with 64px padding -> min((900-128)/1000, (600-128)/540, 1.2) = min(0.772, 0.874, 1.2) -> 0.77
      // center (500, 270) -> panX = round(450 - 500 * 0.77) = 65, panY = round(300 - 270 * 0.77) = 92
      controller.fitAll();
      expect(controller.zoom).toBe(0.77);
      expect(controller.panX).toBe(65);
      expect(controller.panY).toBe(92);
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(3);
      expect(services.vault.updateTripCamera).toHaveBeenLastCalledWith({
        tripId: "trip-1",
        cameraX: 65,
        cameraY: 92,
        cameraZoom: 0.77,
      });

      controller.dispose();
    } finally {
      vi.useRealTimers();
    }
  });

  it("flushes the exact captured camera snapshot on Trip switch and on dispose without firing stale timers", async () => {
    vi.useFakeTimers();
    try {
      const { controller, vault, services } = await setupController(
        {
          initialTrips: [
            makeTrip({ id: "trip-1", cameraX: 10, cameraY: 20, cameraZoom: 1, cameraInitialized: true }),
            makeTrip({ id: "trip-2", cameraX: 300, cameraY: -120, cameraZoom: 1.5, cameraInitialized: true }),
          ],
        },
        {
          updateTripCamera: async (input) =>
            makeTrip({
              id: input.tripId,
              cameraX: input.cameraX,
              cameraY: input.cameraY,
              cameraZoom: input.cameraZoom,
              cameraInitialized: true,
            }),
        }
      );

      // Pan trip-1 -> debounce timer is pending (not yet saved)
      controller.handleCanvasWheel({
        deltaX: 50,
        deltaY: 30,
        ctrlKey: false,
        metaKey: false,
        clientX: 0,
        clientY: 0,
      });
      expect(services.vault.updateTripCamera).not.toHaveBeenCalled();

      // Switch to trip-2 before the 80ms debounce fires
      await vault.selectTrip("trip-2");
      flushSync();

      // Must have flushed trip-1's exact snapshot (-40, -10, 1), NOT trip-2's coordinates
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(1);
      expect(services.vault.updateTripCamera).toHaveBeenCalledWith({
        tripId: "trip-1",
        cameraX: -40,
        cameraY: -10,
        cameraZoom: 1,
      });

      // Trip-2's saved camera is restored
      expect(controller.panX).toBe(300);
      expect(controller.panY).toBe(-120);
      expect(controller.zoom).toBe(1.5);

      // Advancing timers must not fire any stale save from trip-1
      await vi.advanceTimersByTimeAsync(200);
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(1);

      // Now pan trip-2 and dispose before debounce fires -> flushes trip-2 snapshot immediately
      controller.handleCanvasWheel({
        deltaX: 25,
        deltaY: -10,
        ctrlKey: false,
        metaKey: false,
        clientX: 0,
        clientY: 0,
      });
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(1);

      controller.dispose();
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(2);
      expect(services.vault.updateTripCamera).toHaveBeenLastCalledWith({
        tripId: "trip-2",
        cameraX: 275,
        cameraY: -110,
        cameraZoom: 1.5,
      });

      // No stale timers can fire after dispose
      await vi.advanceTimersByTimeAsync(500);
      expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("waits for async Trip snapshot load before auto-fitting uninitialized Trips without persisting", async () => {
    let releaseTripTwo!: (snapshot: TripSnapshot) => void;
    const scenario = createWorkflowScenario({
      initialTrips: [
        makeTrip({ id: "trip-1", cameraX: 200, cameraY: 150, cameraZoom: 1.5, cameraInitialized: true }),
        makeTrip({ id: "trip-2", cameraX: 0, cameraY: 0, cameraZoom: 1, cameraInitialized: false }),
        makeTrip({ id: "trip-3", cameraX: 0, cameraY: 0, cameraZoom: 1, cameraInitialized: false }),
      ],
    });
    const baseGetSnapshot = scenario.services.vault.getTripSnapshot.bind(scenario.services.vault);
    scenario.services.vault.getTripSnapshot = async (tripId: string): Promise<TripSnapshot> => {
      if (tripId === "trip-2") {
        return new Promise<TripSnapshot>((resolve) => {
          releaseTripTwo = resolve;
        });
      }
      return baseGetSnapshot(tripId);
    };

    const vault = new VaultState(scenario.services);
    await vault.load();
    const controller = new CanvasController(
      vault,
      createFakeGeometry({ left: 0, top: 0, width: 900, height: 600 })
    );
    flushSync();

    expect(controller.panX).toBe(200);
    expect(controller.panY).toBe(150);
    expect(controller.zoom).toBe(1.5);

    // Begin switching to uninitialized trip-2 while snapshot is still in flight
    const selectionPromise = vault.selectTrip("trip-2");
    flushSync();

    // Resolve trip-2 with an off-screen root Card [1000..1240, 800..940]
    releaseTripTwo({
      cards: [makeCard({ id: "c-offscreen", tripId: "trip-2", posX: 1000, posY: 800, width: 240 })],
      groups: [],
      categories: [],
      scheduleDays: [],
    });
    await selectionPromise;
    flushSync();

    // Auto-fitted to frame [1000..1240, 800..940] in 900x600:
    // fitZoom = min(772/240, 472/140, 1.2) = 1.2
    // center (1120, 870) -> panX = round(450 - 1120*1.2) = -894, panY = round(300 - 870*1.2) = -744
    expect(controller.zoom).toBe(1.2);
    expect(controller.panX).toBe(-894);
    expect(controller.panY).toBe(-744);
    expect(scenario.services.vault.updateTripCamera).not.toHaveBeenCalled();

    // Empty uninitialized trip-3 resets to default (0, 0, 1) without persisting
    await vault.selectTrip("trip-3");
    flushSync();
    expect(controller.panX).toBe(0);
    expect(controller.panY).toBe(0);
    expect(controller.zoom).toBe(1);
    expect(scenario.services.vault.updateTripCamera).not.toHaveBeenCalled();

    controller.dispose();
  });

  it("ignores wheel, toolbar, and pan camera mutations while an async Trip switch is still loading", async () => {
    vi.useFakeTimers();
    try {
      let releaseTripTwo!: (snapshot: TripSnapshot) => void;
      const scenario = createWorkflowScenario(
        {
          initialTrips: [
            makeTrip({
              id: "trip-1",
              cameraX: 200,
              cameraY: 150,
              cameraZoom: 1.5,
              cameraInitialized: true,
            }),
            makeTrip({
              id: "trip-2",
              cameraX: 0,
              cameraY: 0,
              cameraZoom: 1,
              cameraInitialized: false,
            }),
          ],
        },
        {
          updateTripCamera: async (input) =>
            makeTrip({
              id: input.tripId,
              cameraX: input.cameraX,
              cameraY: input.cameraY,
              cameraZoom: input.cameraZoom,
              cameraInitialized: true,
            }),
        }
      );

      const baseGetSnapshot = scenario.services.vault.getTripSnapshot.bind(scenario.services.vault);
      scenario.services.vault.getTripSnapshot = async (tripId: string): Promise<TripSnapshot> => {
        if (tripId === "trip-2") {
          return new Promise<TripSnapshot>((resolve) => {
            releaseTripTwo = resolve;
          });
        }
        return baseGetSnapshot(tripId);
      };

      const vault = new VaultState(scenario.services);
      await vault.load();
      const controller = new CanvasController(
        vault,
        createFakeGeometry({ left: 0, top: 0, width: 900, height: 600 })
      );
      flushSync();

      // Queue a debounced pan on trip-1 right before switching to trip-2
      controller.handleCanvasWheel({
        deltaX: 20,
        deltaY: 10,
        ctrlKey: false,
        metaKey: false,
        clientX: 100,
        clientY: 100,
      });
      expect(controller.panX).toBe(180);
      expect(controller.panY).toBe(140);
      expect(scenario.services.vault.updateTripCamera).not.toHaveBeenCalled();

      // Begin async switch to trip-2; even before flushSync(), wheel/toolbar must not write to trip-2
      const selectionPromise = vault.selectTrip("trip-2");

      controller.handleCanvasWheel({
        deltaX: 50,
        deltaY: 50,
        ctrlKey: false,
        metaKey: false,
        clientX: 100,
        clientY: 100,
      });
      flushSync();

      // Trip-1's pending save was flushed with its exact pre-switch coordinates (180, 140, 1.5)
      expect(scenario.services.vault.updateTripCamera).toHaveBeenCalledTimes(1);
      expect(scenario.services.vault.updateTripCamera).toHaveBeenCalledWith({
        tripId: "trip-1",
        cameraX: 180,
        cameraY: 140,
        cameraZoom: 1.5,
      });

      // While trip-2 is still loading, wheel, toolbar zoom/fit, and pointer pan are ignored
      const panXBefore = controller.panX;
      const panYBefore = controller.panY;
      const zoomBefore = controller.zoom;

      controller.handleCanvasWheel({
        deltaX: 30,
        deltaY: -20,
        ctrlKey: false,
        metaKey: false,
        clientX: 200,
        clientY: 200,
      });
      controller.handleCanvasWheel({
        deltaX: 0,
        deltaY: -100,
        ctrlKey: true,
        metaKey: false,
        clientX: 200,
        clientY: 200,
      });
      controller.zoomIn();
      controller.zoomOut();
      controller.fitAll();

      controller.handleCanvasPointerDown({ button: 0, clientX: 100, clientY: 100 });
      expect(controller.isPanning).toBe(false);
      controller.handlePointerMove({ clientX: 180, clientY: 160 });
      await controller.handlePointerUp({ clientX: 180, clientY: 160 });

      expect(controller.panX).toBe(panXBefore);
      expect(controller.panY).toBe(panYBefore);
      expect(controller.zoom).toBe(zoomBefore);

      await vi.advanceTimersByTimeAsync(200);
      expect(scenario.services.vault.updateTripCamera).toHaveBeenCalledTimes(1);

      // Now trip-2 finishes loading -> still uninitialized, so it auto-fits cleanly
      releaseTripTwo({
        cards: [makeCard({ id: "c-trip2", tripId: "trip-2", posX: 1000, posY: 800, width: 240 })],
        groups: [],
        categories: [],
        scheduleDays: [],
      });
      await selectionPromise;
      flushSync();

      expect(vault.activeTrip?.cameraInitialized).toBe(false);
      expect(controller.zoom).toBe(1.2);
      expect(controller.panX).toBe(-894);
      expect(controller.panY).toBe(-744);
      expect(scenario.services.vault.updateTripCamera).toHaveBeenCalledTimes(1);

      controller.dispose();
    } finally {
      vi.useRealTimers();
    }
  });

  it("auto-fits an uninitialized Trip when CanvasController mounts before initial Vault load completes", async () => {
    const scenario = createWorkflowScenario({
      initialTrips: [
        makeTrip({ id: "trip-1", cameraX: 0, cameraY: 0, cameraZoom: 1, cameraInitialized: false }),
      ],
      initialGroups: [
        makeGroup({ id: "g-offscreen", tripId: "trip-1", posX: 800, posY: 400, wrapWidth: 400 }),
      ],
    });
    const vault = new VaultState(scenario.services);
    const controller = new CanvasController(
      vault,
      createFakeGeometry({ left: 0, top: 0, width: 900, height: 600 })
    );
    flushSync();

    expect(controller.panX).toBe(0);
    expect(controller.panY).toBe(0);
    expect(controller.zoom).toBe(1);

    await vault.load();
    flushSync();

    // Group bounds [800..1200, 400..640] -> center (1000, 520), fitZoom = 1.2
    expect(controller.zoom).toBe(1.2);
    expect(controller.panX).toBe(-750);
    expect(controller.panY).toBe(-324);
    expect(scenario.services.vault.updateTripCamera).not.toHaveBeenCalled();

    controller.dispose();
  });

  it("reports failed camera saves without snapping live pan or zoom backward", async () => {
    vi.useFakeTimers();
    try {
      const { controller, vault, services } = await setupController({
        initialTrips: [makeTrip({ id: "trip-1", cameraX: 0, cameraY: 0, cameraZoom: 1 })],
      });
      services.vault.updateTripCamera = vi.fn().mockRejectedValue(new Error("vault write locked"));

      controller.handleCanvasWheel({
        deltaX: 60,
        deltaY: 40,
        ctrlKey: false,
        metaKey: false,
        clientX: 100,
        clientY: 100,
      });

      expect(controller.panX).toBe(-60);
      expect(controller.panY).toBe(-40);

      await vi.advanceTimersByTimeAsync(80);
      await Promise.resolve();

      expect(vault.errorMessage).toBe("vault write locked");
      expect(controller.panX).toBe(-60);
      expect(controller.panY).toBe(-40);
      expect(controller.zoom).toBe(1);

      controller.dispose();
    } finally {
      vi.useRealTimers();
    }
  });

  it("manages Canvas-local UI state, suppresses post-drag lightbox clicks, confirms linked Card deletion, and resets on Trip switch", async () => {
    const trip1 = makeTrip({ id: "trip-1" });
    const trip2 = makeTrip({ id: "trip-2", title: "Kyoto" });
    const linkedCard = makeCard({
      id: "card-linked",
      tripId: "trip-1",
      title: "Beach Photo",
      imagePath: "assets/trip-1/beach.png",
    });
    const group = makeGroup({ id: "group-1", tripId: "trip-1" });
    const days = makeScheduleDays(trip1);
    days[0].sections[0].entries = [
      {
        id: "entry-1",
        sectionId: days[0].sections[0].id,
        cardId: linkedCard.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard,
      },
    ];

    const { controller, vault, services } = await setupController(
      {
        initialTrips: [trip1, trip2],
        initialCards: [linkedCard],
        initialGroups: [group],
        scheduleDays: { "trip-1": days },
      },
      {
        deleteCard: async () => undefined,
        getTripScheduleDays: async () => makeScheduleDays(trip1),
      }
    );

    // Selection & inline editor transitions are mutually exclusive
    controller.editCard(linkedCard);
    expect(controller.selectedCardId).toBe("card-linked");
    expect(controller.editingCardId).toBe("card-linked");
    expect(controller.hasSelection).toBe(true);

    controller.openSchedulePopover("card-linked");
    expect(controller.editingCardId).toBeNull();
    expect(controller.schedulePopoverCardId).toBe("card-linked");

    controller.editGroup(group);
    expect(controller.selectedGroupId).toBe("group-1");
    expect(controller.selectedCardId).toBeNull();
    expect(controller.editingGroupId).toBe("group-1");
    expect(controller.schedulePopoverCardId).toBeNull();

    // Post-drag image click suppression blocks one openLightbox call after dragging an image Card, then allows the next
    controller.closeGroupEditor();
    controller.cardPointerDown({ button: 0, clientX: 100, clientY: 100 }, linkedCard);
    controller.handlePointerMove({ clientX: 140, clientY: 130 });
    await controller.handlePointerUp({ clientX: 140, clientY: 130 });
    controller.openLightbox("card-linked");
    expect(controller.lightboxCardId).toBeNull();

    controller.openLightbox("card-linked");
    expect(controller.lightboxCardId).toBe("card-linked");
    expect(controller.lightboxCard?.id).toBe("card-linked");
    controller.closeLightbox();
    expect(controller.lightboxCardId).toBeNull();

    // Deleting a linked Card opens pendingDeleteCard confirmation instead of deleting immediately
    controller.selectCard("card-linked");
    await controller.deleteSelected();
    expect(controller.pendingDeleteCard?.id).toBe("card-linked");
    expect(services.vault.deleteCard).not.toHaveBeenCalled();

    // Switching Trips clears all Canvas-local transient UI state
    controller.openLightbox("card-linked");
    controller.openSchedulePopover("card-linked");
    await vault.selectTrip("trip-2");
    flushSync();

    expect(controller.selectedCardId).toBeNull();
    expect(controller.selectedGroupId).toBeNull();
    expect(controller.editingCardId).toBeNull();
    expect(controller.editingGroupId).toBeNull();
    expect(controller.schedulePopoverCardId).toBeNull();
    expect(controller.lightboxCardId).toBeNull();
    expect(controller.pendingDeleteCard).toBeNull();
    expect(controller.dropTargetGroupId).toBeNull();
    expect(controller.dropRejectedGroupId).toBeNull();

    // Switching back and confirming delete removes the Card and clears pendingDeleteCard
    await vault.selectTrip("trip-1");
    flushSync();
    controller.selectCard("card-linked");
    await controller.deleteSelected();
    expect(controller.pendingDeleteCard?.id).toBe("card-linked");
    await controller.confirmDeleteCard("card-linked", "delete_entries");
    expect(services.vault.deleteCard).toHaveBeenCalledWith("card-linked", "delete_entries");
    expect(controller.pendingDeleteCard).toBeNull();
    expect(controller.selectedCardId).toBeNull();

    controller.dispose();
  });

  it("pans on empty-Canvas left-drag, Space+drag over items, and middle-mouse drag while suppressing Space inside editable targets", async () => {
    const card = makeCard({ id: "card-1", tripId: "trip-1", posX: 100, posY: 120 });
    const group = makeGroup({ id: "group-1", tripId: "trip-1", posX: 300, posY: 200 });
    const { controller, vault, services } = await setupController(
      {
        initialTrips: [makeTrip({ id: "trip-1", cameraX: 10, cameraY: 20, cameraZoom: 1 })],
        initialCards: [card],
        initialGroups: [group],
      },
      {
        updateTripCamera: async (input) =>
          makeTrip({
            id: input.tripId,
            cameraX: input.cameraX,
            cameraY: input.cameraY,
            cameraZoom: input.cameraZoom,
            cameraInitialized: true,
          }),
      }
    );

    // 1. Empty-Canvas left-drag clears selection & editors and pans
    controller.editCard(card);
    expect(controller.selectedCardId).toBe("card-1");
    expect(controller.editingCardId).toBe("card-1");

    controller.handleCanvasPointerDown({ button: 0, clientX: 100, clientY: 100 });
    expect(controller.selectedCardId).toBeNull();
    expect(controller.editingCardId).toBeNull();
    expect(controller.isPanning).toBe(true);

    controller.handlePointerMove({ clientX: 140, clientY: 75 });
    expect(controller.panX).toBe(50);
    expect(controller.panY).toBe(-5);

    await controller.handlePointerUp({ clientX: 140, clientY: 75 });
    expect(controller.isPanning).toBe(false);
    expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(1);
    expect(services.vault.updateTripCamera).toHaveBeenLastCalledWith({
      tripId: "trip-1",
      cameraX: 50,
      cameraY: -5,
      cameraZoom: 1,
    });

    // Clicking empty Canvas without dragging does not persist camera
    controller.handleCanvasPointerDown({ button: 0, clientX: 200, clientY: 200 });
    await controller.handlePointerUp({ clientX: 200, clientY: 200 });
    expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(1);

    // 2. Holding Space activates spacePanActive and left-dragging over a Card pans without moving the Card or clearing selection
    controller.selectCard("card-1");
    const spacePreventDefault = vi.fn();
    controller.handleKeyDown({ key: " ", code: "Space", preventDefault: spacePreventDefault });
    expect(spacePreventDefault).toHaveBeenCalledTimes(1);
    expect(controller.spacePanActive).toBe(true);

    controller.cardPointerDown({ button: 0, clientX: 200, clientY: 200 }, card);
    expect(controller.isPanning).toBe(true);
    controller.handlePointerMove({ clientX: 230, clientY: 240 });
    expect(controller.panX).toBe(80);
    expect(controller.panY).toBe(35);
    expect(vault.cards[0].posX).toBe(100);
    expect(vault.cards[0].posY).toBe(120);
    expect(controller.selectedCardId).toBe("card-1");

    await controller.handlePointerUp({ clientX: 230, clientY: 240 });
    expect(controller.isPanning).toBe(false);
    expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(2);
    expect(services.vault.updateCardPosition).not.toHaveBeenCalled();

    controller.handleKeyUp({ key: " ", code: "Space" });
    expect(controller.spacePanActive).toBe(false);

    // 3. Space inside input, textarea, select, and contenteditable never activates spacePanActive
    const input = document.createElement("input");
    const textarea = document.createElement("textarea");
    const select = document.createElement("select");
    const editableDiv = document.createElement("div");
    editableDiv.setAttribute("contenteditable", "true");
    for (const target of [input, textarea, select, editableDiv]) {
      const preventDefault = vi.fn();
      controller.handleKeyDown({ key: " ", code: "Space", target, preventDefault });
      expect(controller.spacePanActive).toBe(false);
      expect(preventDefault).not.toHaveBeenCalled();
    }

    // 4. Middle-mouse drag over a Group pans without moving the Group or clearing selection
    controller.selectGroup("group-1");
    controller.groupPointerDown({ button: 1, clientX: 300, clientY: 300 }, group);
    expect(controller.isPanning).toBe(true);
    controller.handlePointerMove({ clientX: 260, clientY: 280 });
    expect(controller.panX).toBe(40);
    expect(controller.panY).toBe(15);
    expect(vault.groups[0].posX).toBe(300);
    expect(vault.groups[0].posY).toBe(200);
    expect(controller.selectedGroupId).toBe("group-1");

    await controller.handlePointerUp({ clientX: 260, clientY: 280 });
    expect(controller.isPanning).toBe(false);
    expect(services.vault.updateTripCamera).toHaveBeenCalledTimes(3);
    expect(services.vault.updateGroupPosition).not.toHaveBeenCalled();

    controller.dispose();
  });

  it("drags Cards in world coordinates, reparents into Groups, extracts nested Cards, and suppresses post-drag lightbox click", async () => {
    let hoveredGroupId: string | null = null;
    let computedIndex: number | null = 2;

    const imageCard = makeCard({
      id: "card-img",
      tripId: "trip-1",
      posX: 100,
      posY: 120,
      imagePath: "assets/trip-1/photo.png",
    });
    const nestedCard = makeCard({
      id: "card-nested",
      tripId: "trip-1",
      groupId: "group-1",
      posX: 0,
      posY: 0,
    });
    const group = makeGroup({ id: "group-1", tripId: "trip-1", posX: 300, posY: 200 });

    const { controller, vault, services } = await setupController(
      {
        initialTrips: [makeTrip({ id: "trip-1", cameraX: 50, cameraY: 40, cameraZoom: 2 })],
        initialCards: [imageCard, nestedCard],
        initialGroups: [group],
      },
      {
        updateCardPosition: async (input) => ({
          ...imageCard,
          posX: input.posX,
          posY: input.posY,
        }),
        moveCard: async (input) => ({
          ...(input.cardId === "card-img" ? imageCard : nestedCard),
          groupId: input.targetGroupId,
          posX: input.posX ?? 0,
          posY: input.posY ?? 0,
        }),
      },
      { left: 10, top: 20, width: 900, height: 600 },
      {
        findDropTargetGroup: () => hoveredGroupId,
        computeDropTargetIndex: () => computedIndex,
      }
    );

    // Clicking an image Card without dragging must NOT suppress lightbox
    controller.cardPointerDown({ button: 0, clientX: 100, clientY: 100 }, imageCard);
    await controller.handlePointerUp({ clientX: 100, clientY: 100 });
    expect(services.vault.updateCardPosition).not.toHaveBeenCalled();
    controller.openLightbox("card-img");
    expect(controller.lightboxCardId).toBe("card-img");
    controller.closeLightbox();

    // Dragging a root Card scales client delta by zoom=2: (+80, +40) client -> (+40, +20) world
    controller.cardPointerDown({ button: 0, clientX: 100, clientY: 100 }, imageCard);
    controller.handlePointerMove({ clientX: 180, clientY: 140 });
    expect(vault.cards.find((c) => c.id === "card-img")).toMatchObject({ posX: 140, posY: 140 });

    await controller.handlePointerUp({ clientX: 180, clientY: 140 });
    expect(services.vault.updateCardPosition).toHaveBeenCalledWith({
      id: "card-img",
      posX: 140,
      posY: 140,
    });

    // Stray click immediately after completed Card drag is suppressed once, then allowed
    controller.openLightbox("card-img");
    expect(controller.lightboxCardId).toBeNull();
    controller.openLightbox("card-img");
    expect(controller.lightboxCardId).toBe("card-img");
    controller.closeLightbox();

    // Dragging a Card over a Group highlights dropTargetGroupId and commits moveCard with targetIndex
    hoveredGroupId = "group-1";
    computedIndex = 1;
    controller.cardPointerDown({ button: 0, clientX: 200, clientY: 200 }, vault.cards[0]);
    controller.handlePointerMove({ clientX: 360, clientY: 260 });
    expect(controller.dropTargetGroupId).toBe("group-1");
    expect(controller.dropRejectedGroupId).toBeNull();

    await controller.handlePointerUp({ clientX: 360, clientY: 260 });
    expect(controller.dropTargetGroupId).toBeNull();
    expect(services.vault.moveCard).toHaveBeenCalledWith(
      expect.objectContaining({
        cardId: "card-img",
        targetGroupId: "group-1",
        targetIndex: 1,
      })
    );

    // Dragging a nested Card out onto empty Canvas extracts it to root world coordinates
    // client (260, 220), surface left=10, top=20 -> local (250, 200), pan (50, 40), zoom=2 -> world (100, 80)
    hoveredGroupId = null;
    controller.cardPointerDown({ button: 0, clientX: 200, clientY: 200 }, nestedCard);
    controller.handlePointerMove({ clientX: 260, clientY: 220 });
    await controller.handlePointerUp({ clientX: 260, clientY: 220 });
    expect(services.vault.moveCard).toHaveBeenLastCalledWith({
      cardId: "card-nested",
      targetGroupId: null,
      targetIndex: undefined,
      posX: 100,
      posY: 80,
    });

    controller.dispose();
  });

  it("scopes image lightbox click suppression to dragged image Cards and moved pans without leaking to subsequent clicks", async () => {
    const textCard = makeCard({
      id: "card-text",
      tripId: "trip-1",
      title: "Text Note",
      imagePath: null,
      posX: 100,
      posY: 100,
    });
    const imageCard = makeCard({
      id: "card-img",
      tripId: "trip-1",
      title: "Photo",
      imagePath: "assets/trip-1/photo.png",
      posX: 360,
      posY: 100,
    });

    const { controller } = await setupController(
      {
        initialTrips: [makeTrip({ id: "trip-1", cameraX: 0, cameraY: 0, cameraZoom: 1 })],
        initialCards: [textCard, imageCard],
      },
      {
        updateCardPosition: async (input) => ({
          ...(input.id === "card-img" ? imageCard : textCard),
          posX: input.posX,
          posY: input.posY,
        }),
        updateTripCamera: async (input) =>
          makeTrip({
            id: input.tripId,
            cameraX: input.cameraX,
            cameraY: input.cameraY,
            cameraZoom: input.cameraZoom,
            cameraInitialized: true,
          }),
      }
    );

    const lightboxButton = document.createElement("button");

    // (a) Dragging a text-only Card must NOT swallow the next image Card lightbox click
    controller.cardPointerDown({ button: 0, clientX: 110, clientY: 110 }, textCard);
    controller.handlePointerMove({ clientX: 170, clientY: 150 });
    await controller.handlePointerUp({ clientX: 170, clientY: 150 });

    controller.openLightbox("card-img");
    expect(controller.lightboxCardId).toBe("card-img");
    controller.closeLightbox();

    // (b) Dragging an image Card suppresses its immediate post-drag stray click
    controller.cardPointerDown({ button: 0, clientX: 370, clientY: 110 }, imageCard);
    controller.handlePointerMove({ clientX: 430, clientY: 160 });
    await controller.handlePointerUp({ clientX: 430, clientY: 160 });

    controller.openLightbox("card-img");
    expect(controller.lightboxCardId).toBeNull();

    // If a dragged image Card had NO stray click, a subsequent fresh click (pointerdown on <button> -> click) must still open lightbox
    controller.cardPointerDown({ button: 0, clientX: 430, clientY: 160 }, imageCard);
    controller.handlePointerMove({ clientX: 470, clientY: 190 });
    await controller.handlePointerUp({ clientX: 470, clientY: 190 });

    controller.cardPointerDown(
      { button: 0, clientX: 475, clientY: 195, target: lightboxButton },
      imageCard
    );
    await controller.handlePointerUp({ clientX: 475, clientY: 195 });
    controller.openLightbox("card-img");
    expect(controller.lightboxCardId).toBe("card-img");
    controller.closeLightbox();

    // (c) Moving a Space+pan over an image Card suppresses its immediate post-pan stray click,
    // while a subsequent fresh click on the image button opens the lightbox
    controller.handleKeyDown({ key: " ", code: "Space" });
    controller.cardPointerDown(
      { button: 0, clientX: 480, clientY: 200, target: lightboxButton },
      imageCard
    );
    controller.handlePointerMove({ clientX: 520, clientY: 240 });
    await controller.handlePointerUp({ clientX: 520, clientY: 240 });
    controller.handleKeyUp({ key: " ", code: "Space" });

    // Immediate stray click after Space+pan release is suppressed
    controller.openLightbox("card-img");
    expect(controller.lightboxCardId).toBeNull();

    // Subsequent fresh click on the image button opens lightbox
    controller.cardPointerDown(
      { button: 0, clientX: 520, clientY: 240, target: lightboxButton },
      imageCard
    );
    await controller.handlePointerUp({ clientX: 520, clientY: 240 });
    controller.openLightbox("card-img");
    expect(controller.lightboxCardId).toBe("card-img");
    controller.closeLightbox();

    // Even when a moved pan finishes on empty Canvas (no stray click), a subsequent fresh click on the image button opens lightbox
    controller.handleCanvasPointerDown({ button: 0, clientX: 20, clientY: 20 });
    controller.handlePointerMove({ clientX: 60, clientY: 50 });
    await controller.handlePointerUp({ clientX: 60, clientY: 50 });

    controller.cardPointerDown(
      { button: 0, clientX: 520, clientY: 240, target: lightboxButton },
      imageCard
    );
    await controller.handlePointerUp({ clientX: 520, clientY: 240 });
    controller.openLightbox("card-img");
    expect(controller.lightboxCardId).toBe("card-img");
    controller.closeLightbox();

    controller.dispose();
  });

  it("drags Groups, reparents, extracts nested Groups, and rejects self or descendant drops with rollback", async () => {
    let hoveredGroupId: string | null = null;
    let computedIndex: number | null = 0;

    const rootA = makeGroup({ id: "g-root", tripId: "trip-1", posX: 100, posY: 100 });
    const childA = makeGroup({
      id: "g-child",
      tripId: "trip-1",
      parentGroupId: "g-root",
      posX: 0,
      posY: 0,
    });
    const otherRoot = makeGroup({ id: "g-other", tripId: "trip-1", posX: 500, posY: 200 });

    const findDropTargetSpy = vi.fn(() => hoveredGroupId);

    const { controller, vault, services } = await setupController(
      {
        initialTrips: [makeTrip({ id: "trip-1", cameraX: 0, cameraY: 0, cameraZoom: 1 })],
        initialGroups: [rootA, childA, otherRoot],
      },
      {
        updateGroupPosition: async (input) => ({
          ...rootA,
          posX: input.posX,
          posY: input.posY,
        }),
        moveGroup: async (input) => ({
          ...(input.groupId === "g-child" ? childA : rootA),
          parentGroupId: input.targetParentGroupId,
          posX: input.posX ?? 0,
          posY: input.posY ?? 0,
        }),
      },
      { left: 0, top: 0, width: 900, height: 600 },
      {
        findDropTargetGroup: findDropTargetSpy,
        computeDropTargetIndex: () => computedIndex,
      }
    );

    // 1. Dragging rootA onto its descendant g-child rejects drop, rolls back preview, and reports error
    hoveredGroupId = "g-child";
    controller.groupPointerDown({ button: 0, clientX: 120, clientY: 120 }, rootA);
    controller.handlePointerMove({ clientX: 180, clientY: 170 });
    expect(findDropTargetSpy).toHaveBeenLastCalledWith(180, 170, {
      excludeGroupId: "g-root",
      excludeDescendants: true,
    });
    expect(controller.dropTargetGroupId).toBeNull();
    expect(controller.dropRejectedGroupId).toBe("g-child");
    expect(vault.groups.find((g) => g.id === "g-root")).toMatchObject({ posX: 160, posY: 150 });

    await controller.handlePointerUp({ clientX: 180, clientY: 170 });
    expect(controller.dropRejectedGroupId).toBeNull();
    expect(vault.errorMessage).toBe("Cannot move a group into itself or its descendants");
    expect(vault.groups.find((g) => g.id === "g-root")).toMatchObject({ posX: 100, posY: 100 });
    expect(services.vault.moveGroup).not.toHaveBeenCalled();
    expect(services.vault.updateGroupPosition).not.toHaveBeenCalled();

    // 2. Dragging rootA onto empty Canvas commits updateGroupPosition
    vault.clearError();
    hoveredGroupId = null;
    controller.groupPointerDown({ button: 0, clientX: 120, clientY: 120 }, rootA);
    controller.handlePointerMove({ clientX: 155, clientY: 145 });
    await controller.handlePointerUp({ clientX: 155, clientY: 145 });
    expect(services.vault.updateGroupPosition).toHaveBeenCalledWith({
      id: "g-root",
      posX: 135,
      posY: 125,
    });

    // 3. Dragging rootA onto valid target g-other reparents with targetIndex
    hoveredGroupId = "g-other";
    computedIndex = 2;
    controller.groupPointerDown({ button: 0, clientX: 155, clientY: 145 }, vault.groups[0]);
    controller.handlePointerMove({ clientX: 520, clientY: 220 });
    expect(controller.dropTargetGroupId).toBe("g-other");
    expect(controller.dropRejectedGroupId).toBeNull();
    await controller.handlePointerUp({ clientX: 520, clientY: 220 });
    expect(services.vault.moveGroup).toHaveBeenCalledWith(
      expect.objectContaining({
        groupId: "g-root",
        targetParentGroupId: "g-other",
        targetIndex: 2,
      })
    );

    // 4. Dragging nested g-child onto empty Canvas extracts it to root world coordinates
    hoveredGroupId = null;
    controller.groupPointerDown({ button: 0, clientX: 140, clientY: 140 }, childA);
    controller.handlePointerMove({ clientX: 410, clientY: 320 });
    expect(findDropTargetSpy).toHaveBeenLastCalledWith(410, 320, {
      excludeGroupId: "g-child",
      excludeDescendants: false,
    });
    await controller.handlePointerUp({ clientX: 410, clientY: 320 });
    expect(services.vault.moveGroup).toHaveBeenLastCalledWith({
      groupId: "g-child",
      targetParentGroupId: null,
      targetIndex: undefined,
      posX: 410,
      posY: 320,
    });

    controller.dispose();
  });

  it("resizes Cards within shared bounds and scales auto-width Group wrap-width measurement by zoom", async () => {
    let measuredScreenWidth: number | null = 800;
    const card = makeCard({
      id: "card-1",
      tripId: "trip-1",
      width: 240,
      imageHeight: 160,
    });
    const autoGroup = makeGroup({
      id: "group-auto",
      tripId: "trip-1",
      wrapWidth: null,
    });

    const { controller, vault, services } = await setupController(
      {
        initialTrips: [makeTrip({ id: "trip-1", cameraX: 0, cameraY: 0, cameraZoom: 2 })],
        initialCards: [card],
        initialGroups: [autoGroup],
      },
      {
        updateCardSize: async (input) => ({
          ...card,
          width: input.width,
          imageHeight: input.imageHeight,
        }),
        updateGroupWrapWidth: async (input) => ({
          ...autoGroup,
          wrapWidth: input.wrapWidth,
        }),
      },
      { left: 0, top: 0, width: 900, height: 600 },
      {
        measureGroupWidth: (groupId) => (groupId === "group-auto" ? measuredScreenWidth : null),
      }
    );

    // 1. Card resize scales client deltas by zoom=2 and clamps to shared bounds [180..640], [100..600]
    controller.resizeCardPointerDown({ button: 0, clientX: 200, clientY: 200 }, card);
    controller.handlePointerMove({ clientX: 2000, clientY: 10 });
    expect(vault.cards[0]).toMatchObject({ width: 640, imageHeight: 100 });

    controller.handlePointerMove({ clientX: 300, clientY: 320 });
    // dx = +100 / 2 = +50 -> width 290; dy = +120 / 2 = +60 -> imageHeight 220
    expect(vault.cards[0]).toMatchObject({ width: 290, imageHeight: 220 });

    await controller.handlePointerUp({ clientX: 300, clientY: 320 });
    expect(services.vault.updateCardSize).toHaveBeenCalledWith({
      id: "card-1",
      width: 290,
      imageHeight: 220,
    });

    // 2. Auto-width Group at zoom=2 with 800px measured screen width starts at 800 / 2 = 400px world width
    controller.wrapWidthPointerDown({ button: 0, clientX: 500, clientY: 150 }, autoGroup);
    // Drag +40 client px -> +20 world px -> 420px (no jump from 800px!)
    controller.handlePointerMove({ clientX: 540, clientY: 150 });
    expect(vault.groups[0].wrapWidth).toBe(420);

    // Clamp to shared groupWrapWidth bounds [280..1400]
    controller.handlePointerMove({ clientX: -500, clientY: 150 });
    expect(vault.groups[0].wrapWidth).toBe(280);
    controller.handlePointerMove({ clientX: 5000, clientY: 150 });
    expect(vault.groups[0].wrapWidth).toBe(1400);

    controller.handlePointerMove({ clientX: 540, clientY: 150 });
    await controller.handlePointerUp({ clientX: 540, clientY: 150 });
    expect(services.vault.updateGroupWrapWidth).toHaveBeenCalledWith({
      id: "group-auto",
      wrapWidth: 420,
    });

    // 3. Auto-width Group at zoom=0.5 with 200px measured screen width starts at 200 / 0.5 = 400px world width
    vault.groups = [makeGroup({ id: "group-auto", tripId: "trip-1", wrapWidth: null })];
    controller.zoom = 0.5;
    measuredScreenWidth = 200;
    controller.wrapWidthPointerDown({ button: 0, clientX: 300, clientY: 150 }, vault.groups[0]);
    // Drag +20 client px at zoom=0.5 -> +40 world px -> 440px
    controller.handlePointerMove({ clientX: 320, clientY: 150 });
    expect(vault.groups[0].wrapWidth).toBe(440);
    await controller.handlePointerUp({ clientX: 320, clientY: 150 });
    expect(services.vault.updateGroupWrapWidth).toHaveBeenLastCalledWith({
      id: "group-auto",
      wrapWidth: 440,
    });

    // 4. Unmeasured auto-width Group falls back to 480px world width
    vault.groups = [makeGroup({ id: "group-auto", tripId: "trip-1", wrapWidth: null })];
    controller.zoom = 1;
    measuredScreenWidth = null;
    controller.wrapWidthPointerDown({ button: 0, clientX: 300, clientY: 150 }, vault.groups[0]);
    controller.handlePointerMove({ clientX: 320, clientY: 150 });
    expect(vault.groups[0].wrapWidth).toBe(500);
    await controller.handlePointerUp({ clientX: 320, clientY: 150 });

    controller.dispose();
  });

  it("blocks overlapping gestures while active or committing and ignores stale commit resolution after Trip switch", async () => {
    let resolvePosition!: (card: Card) => void;
    let rejectStaleCommit!: (err: Error) => void;
    const card = makeCard({ id: "card-1", tripId: "trip-1", posX: 100, posY: 100, width: 240 });
    const group = makeGroup({ id: "group-1", tripId: "trip-1", posX: 400, posY: 200 });
    const trip2Card = makeCard({ id: "card-2", tripId: "trip-2", posX: 50, posY: 50 });

    let callCount = 0;
    const { controller, vault, services } = await setupController(
      {
        initialTrips: [
          makeTrip({ id: "trip-1", cameraX: 0, cameraY: 0, cameraZoom: 1 }),
          makeTrip({ id: "trip-2", cameraX: 0, cameraY: 0, cameraZoom: 1 }),
        ],
        initialCards: [card, trip2Card],
        initialGroups: [group],
      },
      {
        updateCardPosition: async () => {
          callCount += 1;
          if (callCount === 1) {
            return new Promise<Card>((resolve) => {
              resolvePosition = resolve;
            });
          }
          return new Promise<Card>((_resolve, reject) => {
            rejectStaleCommit = reject;
          });
        },
      }
    );

    // 1. While dragging card-1, attempting to start a resize, group drag, or pan is ignored
    controller.cardPointerDown({ button: 0, clientX: 100, clientY: 100 }, card);
    controller.resizeCardPointerDown({ button: 0, clientX: 200, clientY: 200 }, card);
    controller.groupPointerDown({ button: 0, clientX: 400, clientY: 200 }, group);
    controller.handleCanvasPointerDown({ button: 0, clientX: 10, clientY: 10 });
    expect(controller.gestureKind).toBe("dragCard");

    controller.handlePointerMove({ clientX: 160, clientY: 150 });
    expect(vault.cards[0]).toMatchObject({ posX: 160, posY: 150, width: 240 });

    // 2. Release enters committing; any new pointer start while committing is ignored
    const commitPromise = controller.handlePointerUp({ clientX: 160, clientY: 150 });
    expect(controller.gestureKind).toBe("committing");

    controller.cardPointerDown({ button: 0, clientX: 160, clientY: 150 }, card);
    controller.groupPointerDown({ button: 0, clientX: 400, clientY: 200 }, group);
    controller.wrapWidthPointerDown({ button: 0, clientX: 500, clientY: 200 }, group);
    controller.resizeCardPointerDown({ button: 0, clientX: 200, clientY: 200 }, card);
    controller.handleCanvasPointerDown({ button: 0, clientX: 20, clientY: 20 });
    expect(controller.gestureKind).toBe("committing");
    expect(controller.isPanning).toBe(false);

    // Resolve first commit -> returns cleanly to idle
    resolvePosition({ ...card, posX: 160, posY: 150 });
    await commitPromise;
    expect(controller.gestureKind).toBe("idle");
    expect(services.vault.updateCardPosition).toHaveBeenCalledTimes(1);

    // 3. Trip switch mid-commit resets machine to idle and ignores stale rejection
    controller.cardPointerDown({ button: 0, clientX: 160, clientY: 150 }, vault.cards[0]);
    controller.handlePointerMove({ clientX: 200, clientY: 190 });
    const staleCommitPromise = controller.handlePointerUp({ clientX: 200, clientY: 190 });
    expect(controller.gestureKind).toBe("committing");

    await vault.selectTrip("trip-2");
    flushSync();
    expect(controller.gestureKind).toBe("idle");

    rejectStaleCommit(new Error("stale trip-1 save failed"));
    await staleCommitPromise;
    expect(vault.errorMessage).toBeNull();
    expect(controller.gestureKind).toBe("idle");

    controller.dispose();
  });

  it("rolls back Card/Group state via PreviewSession, reports error, and returns to idle on failed Vault saves", async () => {
    let hoveredGroupId: string | null = null;
    const card = makeCard({
      id: "card-1",
      tripId: "trip-1",
      posX: 100,
      posY: 120,
      width: 240,
      imageHeight: 160,
    });
    const group = makeGroup({
      id: "group-1",
      tripId: "trip-1",
      posX: 300,
      posY: 200,
      wrapWidth: 400,
    });

    const { controller, vault } = await setupController(
      {
        initialTrips: [makeTrip({ id: "trip-1", cameraX: 0, cameraY: 0, cameraZoom: 1 })],
        initialCards: [card],
        initialGroups: [group],
      },
      {
        updateCardPosition: async () => {
          throw new Error("position save failed");
        },
        moveCard: async () => {
          throw new Error("reparent save failed");
        },
        updateCardSize: async () => {
          throw new Error("resize save failed");
        },
        updateGroupWrapWidth: async () => {
          throw new Error("wrap width save failed");
        },
      },
      { left: 0, top: 0, width: 900, height: 600 },
      {
        findDropTargetGroup: () => hoveredGroupId,
        computeDropTargetIndex: () => 0,
      }
    );

    // 1. Failed Card position drag rolls back to (100, 120)
    controller.cardPointerDown({ button: 0, clientX: 100, clientY: 100 }, card);
    controller.handlePointerMove({ clientX: 180, clientY: 160 });
    expect(vault.cards[0]).toMatchObject({ posX: 180, posY: 180 });
    await controller.handlePointerUp({ clientX: 180, clientY: 160 });
    expect(vault.cards[0]).toMatchObject({ posX: 100, posY: 120 });
    expect(vault.errorMessage).toBe("position save failed");
    expect(controller.gestureKind).toBe("idle");

    // 2. Failed Card reparent rolls back cleanly
    vault.clearError();
    hoveredGroupId = "group-1";
    controller.cardPointerDown({ button: 0, clientX: 100, clientY: 100 }, card);
    controller.handlePointerMove({ clientX: 320, clientY: 220 });
    await controller.handlePointerUp({ clientX: 320, clientY: 220 });
    expect(vault.cards[0]).toMatchObject({ groupId: null, posX: 100, posY: 120 });
    expect(vault.errorMessage).toBe("reparent save failed");
    expect(controller.gestureKind).toBe("idle");

    // 3. Failed Card resize rolls back width & imageHeight
    vault.clearError();
    controller.resizeCardPointerDown({ button: 0, clientX: 200, clientY: 200 }, card);
    controller.handlePointerMove({ clientX: 280, clientY: 260 });
    expect(vault.cards[0]).toMatchObject({ width: 320, imageHeight: 220 });
    await controller.handlePointerUp({ clientX: 280, clientY: 260 });
    expect(vault.cards[0]).toMatchObject({ width: 240, imageHeight: 160 });
    expect(vault.errorMessage).toBe("resize save failed");
    expect(controller.gestureKind).toBe("idle");

    // 4. Failed Group wrap-width resize rolls back wrapWidth
    vault.clearError();
    controller.wrapWidthPointerDown({ button: 0, clientX: 400, clientY: 200 }, group);
    controller.handlePointerMove({ clientX: 520, clientY: 200 });
    expect(vault.groups[0].wrapWidth).toBe(520);
    await controller.handlePointerUp({ clientX: 520, clientY: 200 });
    expect(vault.groups[0].wrapWidth).toBe(400);
    expect(vault.errorMessage).toBe("wrap width save failed");
    expect(controller.gestureKind).toBe("idle");

    controller.dispose();
  });

  it("cancels and rolls back active gestures on Escape, pointercancel, window blur, Trip switch, and dispose", async () => {
    let hoveredGroupId: string | null = "group-1";
    const card = makeCard({
      id: "card-1",
      tripId: "trip-1",
      posX: 100,
      posY: 120,
      width: 240,
      imageHeight: 160,
    });
    const group = makeGroup({
      id: "group-1",
      tripId: "trip-1",
      posX: 300,
      posY: 200,
      wrapWidth: 400,
    });
    const { controller, vault, services } = await setupController(
      {
        initialTrips: [
          makeTrip({ id: "trip-1", cameraX: 25, cameraY: 35, cameraZoom: 1 }),
          makeTrip({ id: "trip-2", cameraX: 0, cameraY: 0, cameraZoom: 1 }),
        ],
        initialCards: [card],
        initialGroups: [group],
      },
      {},
      { left: 0, top: 0, width: 900, height: 600 },
      {
        findDropTargetGroup: () => hoveredGroupId,
      }
    );

    // 1. Escape cancels active dragCard, restores pre-gesture position, and clears drop highlight
    controller.cardPointerDown({ button: 0, clientX: 100, clientY: 100 }, card);
    controller.handlePointerMove({ clientX: 220, clientY: 200 });
    expect(vault.cards[0]).toMatchObject({ posX: 220, posY: 220 });
    expect(controller.dropTargetGroupId).toBe("group-1");

    const escPreventDefault = vi.fn();
    controller.handleKeyDown({ key: "Escape", preventDefault: escPreventDefault });
    expect(escPreventDefault).toHaveBeenCalledTimes(1);
    expect(controller.gestureKind).toBe("idle");
    expect(controller.dropTargetGroupId).toBeNull();
    expect(vault.cards[0]).toMatchObject({ posX: 100, posY: 120 });

    // 2. Escape cancels active pan and restores pre-pan camera without persisting
    controller.handleCanvasPointerDown({ button: 0, clientX: 100, clientY: 100 });
    controller.handlePointerMove({ clientX: 190, clientY: 160 });
    expect(controller.panX).toBe(115);
    expect(controller.panY).toBe(95);
    controller.handleKeyDown({ key: "Escape" });
    expect(controller.gestureKind).toBe("idle");
    expect(controller.panX).toBe(25);
    expect(controller.panY).toBe(35);
    expect(services.vault.updateTripCamera).not.toHaveBeenCalled();

    // 3. pointercancel cancels active resizeCard, restores baseline, and clears spacePanActive
    controller.handleKeyDown({ key: " ", code: "Space" });
    expect(controller.spacePanActive).toBe(true);
    controller.handleKeyUp({ key: " ", code: "Space" });
    controller.resizeCardPointerDown({ button: 0, clientX: 200, clientY: 200 }, card);
    controller.handlePointerMove({ clientX: 350, clientY: 280 });
    expect(vault.cards[0]).toMatchObject({ width: 390, imageHeight: 240 });
    controller.handleKeyDown({ key: " ", code: "Space" });
    expect(controller.spacePanActive).toBe(true);

    controller.handlePointerCancel();
    expect(controller.gestureKind).toBe("idle");
    expect(controller.spacePanActive).toBe(false);
    expect(vault.cards[0]).toMatchObject({ width: 240, imageHeight: 160 });

    // 4. window blur cancels active resizeGroupWrapWidth, restores baseline, and exits Space-pan mode
    controller.wrapWidthPointerDown({ button: 0, clientX: 400, clientY: 200 }, group);
    controller.handlePointerMove({ clientX: 550, clientY: 200 });
    expect(vault.groups[0].wrapWidth).toBe(550);
    controller.handleKeyDown({ key: " ", code: "Space" });
    expect(controller.spacePanActive).toBe(true);

    controller.handleWindowBlur();
    expect(controller.gestureKind).toBe("idle");
    expect(controller.spacePanActive).toBe(false);
    expect(vault.groups[0].wrapWidth).toBe(400);

    // 5. Trip switch cancels active dragGroup and exits Space-pan mode
    hoveredGroupId = null;
    controller.groupPointerDown({ button: 0, clientX: 300, clientY: 200 }, group);
    controller.handlePointerMove({ clientX: 380, clientY: 260 });
    controller.handleKeyDown({ key: " ", code: "Space" });
    expect(vault.groups[0]).toMatchObject({ posX: 380, posY: 260 });

    await vault.selectTrip("trip-2");
    flushSync();
    expect(controller.gestureKind).toBe("idle");
    expect(controller.spacePanActive).toBe(false);

    // 6. dispose() cancels active dragCard and rolls back preview
    await vault.selectTrip("trip-1");
    flushSync();
    controller.cardPointerDown({ button: 0, clientX: 100, clientY: 100 }, vault.cards[0]);
    controller.handlePointerMove({ clientX: 170, clientY: 170 });
    controller.handleKeyDown({ key: " ", code: "Space" });
    expect(vault.cards[0]).toMatchObject({ posX: 170, posY: 190 });

    controller.dispose();
    expect(controller.gestureKind).toBe("idle");
    expect(controller.spacePanActive).toBe(false);
    expect(vault.cards[0]).toMatchObject({ posX: 100, posY: 120 });
  });

  it("dismisses Canvas overlays on idle Escape in priority order even when an input has focus", async () => {
    const trip = makeTrip({ id: "trip-1" });
    const card = makeCard({
      id: "card-1",
      tripId: "trip-1",
      imagePath: "assets/trip-1/photo.png",
    });
    const group = makeGroup({ id: "group-1", tripId: "trip-1" });
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      {
        id: "entry-1",
        sectionId: days[0].sections[0].id,
        cardId: card.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard: card,
      },
    ];

    const { controller } = await setupController({
      initialTrips: [trip],
      initialCards: [card],
      initialGroups: [group],
      scheduleDays: { "trip-1": days },
    });

    // Open all four overlays simultaneously to test strict priority order
    controller.editCard(card);
    controller.schedulePopoverCardId = card.id;
    controller.pendingDeleteCard = card;
    controller.openLightbox(card.id);

    const input = document.createElement("input");

    // Priority 1: Lightbox
    controller.handleKeyDown({ key: "Escape", target: input });
    expect(controller.lightboxCardId).toBeNull();
    expect(controller.pendingDeleteCard?.id).toBe("card-1");
    expect(controller.schedulePopoverCardId).toBe("card-1");
    expect(controller.editingCardId).toBe("card-1");

    // Priority 2: Scheduled-Card delete confirmation
    controller.handleKeyDown({ key: "Escape", target: input });
    expect(controller.pendingDeleteCard).toBeNull();
    expect(controller.schedulePopoverCardId).toBe("card-1");
    expect(controller.editingCardId).toBe("card-1");

    // Priority 3: Schedule popover
    controller.handleKeyDown({ key: "Escape", target: input });
    expect(controller.schedulePopoverCardId).toBeNull();
    expect(controller.editingCardId).toBe("card-1");

    // Priority 4: Inline Card editor (works even with input target!)
    controller.handleKeyDown({ key: "Escape", target: input });
    expect(controller.editingCardId).toBeNull();

    // Also closes inline Group editor on Escape
    controller.editGroup(group);
    expect(controller.editingGroupId).toBe("group-1");
    controller.handleKeyDown({ key: "Escape", target: input });
    expect(controller.editingGroupId).toBeNull();

    controller.dispose();
  });

  it("creates centered Cards and Groups, imports/drops images, and routes Cmd+V through VaultState", async () => {
    let createdIndex = 0;
    const { controller, vault, services } = await setupController(
      {
        initialTrips: [
          makeTrip({
            id: "trip-1",
            cameraX: 100,
            cameraY: 50,
            cameraZoom: 2,
            cameraInitialized: true,
          }),
        ],
        pickedImageFiles: ["/tmp/beach.png", "/tmp/readme.txt", "/tmp/cafe.jpg"],
        clipboardText: "Pack reef-safe sunscreen",
      },
      {
        createCard: async (input) =>
          makeCard({
            id: `card-${++createdIndex}`,
            tripId: input.tripId,
            title: input.title,
            notes: input.notes,
            sourceUrl: input.sourceUrl,
            posX: input.posX,
            posY: input.posY,
          }),
        createGroup: async (input) =>
          makeGroup({
            id: `group-${++createdIndex}`,
            tripId: input.tripId,
            title: input.title,
            color: input.color ?? "sky",
            posX: input.posX,
            posY: input.posY,
          }),
        createCardFromImageFile: async (input) =>
          makeCard({
            id: `file-card-${++createdIndex}`,
            tripId: input.tripId,
            imagePath: `assets/trip-1/${input.filePath.split("/").pop()}`,
            posX: input.posX,
            posY: input.posY,
          }),
        createCardFromImageBytes: async (input) =>
          makeCard({
            id: `drop-card-${++createdIndex}`,
            tripId: input.tripId,
            imagePath: `assets/trip-1/drop.${input.extension}`,
            posX: input.posX,
            posY: input.posY,
          }),
      },
      { left: 100, top: 40, width: 800, height: 600 }
    );

    // Center world for surface 800x600 at pan=(100,50), zoom=2:
    // x = round((400 - 100) / 2 - 120) = 30
    // y = round((300 - 50) / 2 - 60) = 65
    await controller.addBlankCard();
    expect(services.vault.createCard).toHaveBeenCalledWith(
      expect.objectContaining({ tripId: "trip-1", posX: 30, posY: 65 })
    );
    expect(controller.selectedCardId).toBe("card-1");

    await controller.addGroup();
    expect(services.vault.createGroup).toHaveBeenCalledWith(
      expect.objectContaining({
        tripId: "trip-1",
        title: "New Group",
        color: "sky",
        posX: 30,
        posY: 65,
      })
    );
    expect(controller.selectedGroupId).toBe("group-2");
    expect(controller.selectedCardId).toBeNull();

    // Toolbar image picker imports only supported images via VaultState and selects the last created Card
    await controller.importImages();
    expect(services.vault.createCardFromImageFile).toHaveBeenCalledTimes(2);
    expect(services.vault.createCardFromImageFile).toHaveBeenNthCalledWith(1, {
      tripId: "trip-1",
      filePath: "/tmp/beach.png",
      posX: 30,
      posY: 65,
    });
    expect(services.vault.createCardFromImageFile).toHaveBeenNthCalledWith(2, {
      tripId: "trip-1",
      filePath: "/tmp/cafe.jpg",
      posX: 54,
      posY: 89,
    });
    expect(controller.selectedCardId).toBe("file-card-4");

    // Native file drop converts client coords (left=100, top=40, pan=(100,50), zoom=2) -> world (50, 75)
    // clientX=300 => localX=200 => (200-100)/2 = 50; clientY=240 => localY=200 => (200-50)/2 = 75
    await controller.importNativeDroppedFiles(["/tmp/cliff.webp", "/tmp/ignore.pdf"], {
      x: 300,
      y: 240,
    });
    expect(services.vault.createCardFromImageFile).toHaveBeenCalledTimes(3);
    expect(services.vault.createCardFromImageFile).toHaveBeenLastCalledWith({
      tripId: "trip-1",
      filePath: "/tmp/cliff.webp",
      posX: 50,
      posY: 75,
    });
    expect(controller.selectedCardId).toBe("file-card-5");

    // Browser drag-and-drop uses clientToWorld and VaultState.importDroppedImages
    const droppedFile = new File([new Uint8Array([9, 8, 7])], "sunset.png", {
      type: "image/png",
    });
    Object.defineProperty(droppedFile, "arrayBuffer", {
      value: async () => new Uint8Array([9, 8, 7]).buffer,
    });
    const dropPreventDefault = vi.fn();
    await controller.handleCanvasDrop({
      clientX: 300,
      clientY: 240,
      dataTransfer: { files: [droppedFile] },
      preventDefault: dropPreventDefault,
    });
    expect(dropPreventDefault).toHaveBeenCalledTimes(1);
    expect(services.vault.createCardFromImageBytes).toHaveBeenCalledWith({
      tripId: "trip-1",
      bytes: [9, 8, 7],
      extension: "png",
      posX: 50,
      posY: 75,
    });
    expect(controller.selectedCardId).toBe("drop-card-6");

    // Cmd+V ignored in editable target
    const input = document.createElement("input");
    const ignoredPreventDefault = vi.fn();
    expect(
      controller.handleKeyDown({
        key: "v",
        metaKey: true,
        target: input,
        preventDefault: ignoredPreventDefault,
      })
    ).toBe(false);
    expect(ignoredPreventDefault).not.toHaveBeenCalled();

    // Cmd+V outside editable target pastes at center (offset = (vault.cards.length % 5) * 20)
    const pastePreventDefault = vi.fn();
    expect(
      controller.handleKeyDown({
        key: "v",
        metaKey: true,
        preventDefault: pastePreventDefault,
      })
    ).toBe(true);
    expect(pastePreventDefault).toHaveBeenCalledTimes(1);
    await vi.waitFor(() => {
      expect(services.vault.createCard).toHaveBeenCalledWith(
        expect.objectContaining({
          tripId: "trip-1",
          notes: "Pack reef-safe sunscreen",
        })
      );
    });
    expect(controller.selectedCardId).toBe("card-7");
    expect(vault.cards).toHaveLength(6);

    controller.dispose();
  });

  it("preserves Canvas camera and valid selections on external Vault reloads, clears stale deleted selections, and defers reloads while inline Card or Group editors are open", async () => {
    const trip = makeTrip({
      id: "trip-1",
      cameraX: 145,
      cameraY: -80,
      cameraZoom: 1.5,
      cameraInitialized: true,
    });
    const card1 = makeCard({ id: "card-1", tripId: "trip-1", title: "Coco Grove" });
    const group1 = makeGroup({ id: "group-1", tripId: "trip-1", title: "Stays" });
    const days = makeScheduleDays(trip);

    let currentTrips: Trip[] = [trip];
    let currentCards: Card[] = [card1];
    let currentGroups: Group[] = [group1];
    const listeners = new Set<() => void>();
    const emitVaultChanged = () => {
      for (const listener of listeners) listener();
    };

    const scenario = createWorkflowScenario(
      {},
      {
        listTrips: async () => structuredClone(currentTrips),
        getTripSnapshot: async () => ({
          cards: structuredClone(currentCards),
          groups: structuredClone(currentGroups),
          categories: [],
          scheduleDays: structuredClone(days),
        }),
      },
      {
        onVaultChanged: (handler) => {
          listeners.add(handler);
          return () => { listeners.delete(handler); };
        },
      },
    );

    const vault = new VaultState(scenario.services);
    await vault.load();
    const controller = new CanvasController(vault, createFakeGeometry());
    flushSync();

    // Pan camera slightly so it differs from the DB value too
    controller.setPan(210, -115);
    controller.selectCard("card-1");

    // 1. External reload adds a Card and updates card-1 -> camera & valid selection preserved
    const updatedCard1 = makeCard({ id: "card-1", tripId: "trip-1", title: "Coco Grove Resort" });
    const card2 = makeCard({ id: "card-2", tripId: "trip-1", title: "Paliton Beach", posX: 400, posY: 120 });
    currentCards = [updatedCard1, card2];
    emitVaultChanged();
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-1", "card-2"]);
    });
    flushSync();

    expect(controller.panX).toBe(210);
    expect(controller.panY).toBe(-115);
    expect(controller.zoom).toBe(1.5);
    expect(controller.selectedCardId).toBe("card-1");

    // 2. External reload deletes selected card-1 -> stale selection & lightbox clear cleanly
    controller.openLightbox("card-1");
    currentCards = [card2];
    emitVaultChanged();
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-2"]);
    });
    flushSync();

    expect(controller.panX).toBe(210);
    expect(controller.panY).toBe(-115);
    expect(controller.zoom).toBe(1.5);
    expect(controller.selectedCardId).toBeNull();
    expect(controller.lightboxCardId).toBeNull();
    expect(controller.schedulePopoverCardId).toBeNull();

    // 3. Inline Card edit defers external reload until closeCardEditor()
    vi.mocked(scenario.services.vault.listTrips).mockClear();
    controller.editCard(card2);
    const card3 = makeCard({ id: "card-3", tripId: "trip-1", title: "Added During Card Edit" });
    currentCards = [card2, card3];
    emitVaultChanged();
    await Promise.resolve();
    await Promise.resolve();
    expect(scenario.services.vault.listTrips).not.toHaveBeenCalled();
    expect(vault.cards.map((c) => c.id)).toEqual(["card-2"]);

    controller.closeCardEditor();
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-2", "card-3"]);
    });

    // 4. Inline Group edit defers external reload until Escape closes the editor
    vi.mocked(scenario.services.vault.listTrips).mockClear();
    controller.editGroup(group1);
    const card4 = makeCard({ id: "card-4", tripId: "trip-1", title: "Added During Group Edit" });
    currentCards = [card2, card3, card4];
    emitVaultChanged();
    await Promise.resolve();
    await Promise.resolve();
    expect(scenario.services.vault.listTrips).not.toHaveBeenCalled();

    expect(controller.handleKeyDown({ key: "Escape" })).toBe(true);
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-2", "card-3", "card-4"]);
    });

    // 5. Open Schedule popover defers external reload until closed
    vi.mocked(scenario.services.vault.listTrips).mockClear();
    controller.openSchedulePopover("card-2");
    flushSync();
    const card5 = makeCard({ id: "card-5", tripId: "trip-1", title: "Added During Schedule Popover" });
    currentCards = [card2, card3, card4, card5];
    emitVaultChanged();
    await Promise.resolve();
    await Promise.resolve();
    expect(scenario.services.vault.listTrips).not.toHaveBeenCalled();
    expect(vault.cards.map((c) => c.id)).toEqual(["card-2", "card-3", "card-4"]);

    controller.closeSchedulePopover();
    flushSync();
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-2", "card-3", "card-4", "card-5"]);
    });

    controller.dispose();
    vault.dispose();
  });
});
