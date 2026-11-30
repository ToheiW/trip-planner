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
    cameraX: 0,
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
  surface: CanvasSurfaceRect = { left: 0, top: 0, width: 900, height: 600 }
): CanvasGeometryAdapter {
  return {
    measureSurface: () => surface,
    measureGroupWidth: () => null,
    findDropTargetGroup: () => null,
    computeDropTargetIndex: () => null,
  };
}

async function setupController(
  seed: ScenarioSeed = {},
  vaultOverrides: Parameters<typeof createWorkflowScenario>[1] = {},
  surface?: CanvasSurfaceRect
) {
  const scenario = createWorkflowScenario(seed, vaultOverrides);
  const vault = new VaultState(scenario.services);
  await vault.load();
  const geometry = createFakeGeometry(surface);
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

    // Post-drag image click suppression blocks one openLightbox call, then allows the next
    controller.suppressNextImageLightbox();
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
});
