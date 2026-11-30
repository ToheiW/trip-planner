import { describe, expect, it, vi } from "vitest";
import type { Card, ScheduleDay, Trip, TripSnapshot } from "../domain/types";
import { createWorkflowScenario } from "../../test/workflowScenario";
import type { ScenarioSeed } from "../../test/scenarioData";
import { VaultState } from "./VaultState.svelte";
import { makeScheduleDays } from "../../test/stubServices";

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

function makeCard(overrides: Partial<Card> = {}): Card {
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
    posX: 10,
    posY: 20,
    width: 240,
    imageHeight: 160,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function stateScenario(seed: ScenarioSeed = {}, vault: Parameters<typeof createWorkflowScenario>[1] = {}) {
  const test = createWorkflowScenario(seed, vault);
  return Object.assign(test.services, { test });
}

describe("VaultState", () => {
  it("loads one coherent active Trip and refreshes linked Schedule Entries after a Card edit", async () => {
    const trip = makeTrip();
    const card = makeCard();
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [{
      id: "entry-1", sectionId: days[0].sections[0].id, cardId: card.id,
      title: null, notes: null, sortOrder: 0, linkedCard: card,
    }];
    const updatedCard = makeCard({ title: "Coco Grove Resort" });
    const updatedDays = structuredClone(days);
    updatedDays[0].sections[0].entries[0].linkedCard = updatedCard;
    const adapter = stateScenario({
      initialTrips: [trip], initialCards: [card], scheduleDays: { "trip-1": days },
    }, {
      updateCard: async () => updatedCard,
      getTripScheduleDays: async () => updatedDays,
    });

    const vault = new VaultState(adapter);
    await vault.load();

    expect(vault.activeTrip?.id).toBe("trip-1");
    expect(vault.loadedTripId).toBe("trip-1");
    expect(vault.cards).toHaveLength(1);
    expect(vault.scheduleDays).toHaveLength(2);
    expect(vault.cardScheduleMap.get("card-1")?.badge).toBe("Day 1");

    await vault.updateCard({
      id: "card-1",
      title: "Coco Grove Resort",
      notes: null,
      sourceUrl: null,
    });

    const linked = vault.scheduleDays[0].sections[0].entries[0];
    expect(linked.linkedCard?.title).toBe("Coco Grove Resort");
  });

  it("previews clamped geometry and restores the baseline when persistence rejects", async () => {
    const adapter = stateScenario({
      initialTrips: [makeTrip()],
      initialCards: [makeCard({ posX: 10, posY: 20 })],
    });
    adapter.vault.updateCardPosition = vi.fn().mockRejectedValue(new Error("disk full"));
    const vault = new VaultState(adapter);
    await vault.load();

    const clampedPreview = vault.beginCardPreview("card-1");
    clampedPreview.preview({ posX: 32.126, posY: 41.987, width: 900, imageHeight: 20 });
    expect(vault.cards[0]).toMatchObject({
      posX: 32.13,
      posY: 41.99,
      width: 640,
      imageHeight: 100,
    });
    clampedPreview.cancel();

    const preview = vault.beginCardPreview("card-1");
    preview.preview({ posX: 32.126, posY: 41.987 });
    await expect(preview.commit({ kind: "position" })).rejects.toThrow("disk full");
    expect(vault.cards[0]).toMatchObject({
      posX: 10,
      posY: 20,
      width: 240,
      imageHeight: 160,
    });
    expect(vault.errorMessage).toBeNull();
    vault.reportError(new Error("disk full"));
    expect(vault.errorMessage).toBe("disk full");
  });

  it("requires typed confirmation before trimming scheduled days or deleting a linked Card", async () => {
    const trip = makeTrip();
    const card = makeCard();
    const days = makeScheduleDays(trip);
    days[1].sections[0].entries = [{
      id: "entry-1", sectionId: days[1].sections[0].id, cardId: card.id,
      title: null, notes: null, sortOrder: 0, linkedCard: card,
    }];
    const detachedDays = structuredClone(days);
    detachedDays[1].sections[0].entries[0] = {
      ...detachedDays[1].sections[0].entries[0], cardId: null,
      title: "Coco Grove", linkedCard: null,
    };
    const adapter = stateScenario({
      initialTrips: [trip], initialCards: [card], scheduleDays: { "trip-1": days },
    }, {
      deleteCard: async () => undefined,
      getTripScheduleDays: async () => detachedDays,
    });
    const vault = new VaultState(adapter);
    await vault.load();

    await expect(vault.updateTrip({
      id: "trip-1",
      title: "Siquijor",
      startDate: null,
      dayCount: 1,
    })).resolves.toEqual({
      status: "needs_trim_confirmation",
      trimmedDayCount: 1,
      affectedEntryCount: 1,
    });
    expect(vault.activeTrip?.dayCount).toBe(2);

    await expect(vault.deleteCard("card-1")).resolves.toEqual({
      status: "needs_delete_mode",
      linkedEntryCount: 1,
    });
    expect(vault.cards).toHaveLength(1);

    await expect(vault.deleteCard("card-1", "detach_entries")).resolves.toEqual({ status: "deleted" });
    expect(vault.cards).toHaveLength(0);
    expect(vault.scheduleDays[1].sections[0].entries[0].cardId).toBeNull();
  });

  it("resets the two-second Schedule highlight timer and cancels it on disposal", async () => {
    vi.useFakeTimers();
    const vault = new VaultState(stateScenario());
    vault.showScheduleEntry("day-1", "entry-1");
    await vi.advanceTimersByTimeAsync(1500);
    vault.showScheduleEntry("day-2", "entry-2");
    await vi.advanceTimersByTimeAsync(1000);
    expect(vault.highlightedEntryId).toBe("entry-2");
    vault.dispose();
    await vi.runAllTimersAsync();
    expect(vault.highlightedEntryId).toBeNull();
    vi.useRealTimers();
  });

  it("discards a slower superseded Trip load", async () => {
    let releaseTripTwo!: (snapshot: TripSnapshot) => void;
    const adapter = stateScenario({
      initialTrips: [makeTrip(), makeTrip({ id: "trip-2", title: "Kyoto" })],
      initialCards: [
        makeCard(),
        makeCard({ id: "card-2", tripId: "trip-2", title: "Gion" }),
      ],
    });
    const getSnapshot = adapter.vault.getTripSnapshot.bind(adapter.vault);
    let holdTripTwo = false;
    adapter.vault.getTripSnapshot = async (tripId: string): Promise<TripSnapshot> => {
      if (holdTripTwo && tripId === "trip-2") {
        return new Promise<TripSnapshot>((resolve) => { releaseTripTwo = resolve; });
      }
      return getSnapshot(tripId);
    };
    const vault = new VaultState(adapter);
    await vault.load();
    holdTripTwo = true;

    const slowSelection = vault.selectTrip("trip-2");
    await Promise.resolve();
    await vault.selectTrip("trip-1");
    releaseTripTwo({
      cards: [makeCard({ id: "stale", tripId: "trip-2" })],
      groups: [],
      scheduleDays: [],
    });
    await slowSelection;

    expect(vault.activeTripId).toBe("trip-1");
    expect(vault.loadedTripId).toBe("trip-1");
    expect(vault.cards.map((card) => card.id)).toEqual(["card-1"]);
  });

  it("syncs every linked Card media path while skipping Schedule reloads for unscheduled Cards", async () => {
    const trip = makeTrip();
    const linkedCard = makeCard();
    const looseCard = makeCard({ id: "card-2", title: "Loose idea" });
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [{
      id: "entry-1", sectionId: days[0].sections[0].id, cardId: linkedCard.id,
      title: null, notes: null, sortOrder: 0, linkedCard,
    }];
    const adapter = stateScenario({
      initialTrips: [trip], initialCards: [linkedCard, looseCard], scheduleDays: { "trip-1": days },
      clipboardImage: { bytes: [1, 2, 3], extension: "png" },
      pickedImageFiles: ["/tmp/replacement.webp"],
    }, {
      attachImageBytesToCard: async () => makeCard({ imagePath: "assets/clipboard.png" }),
      attachImageFileToCard: async () => makeCard({ imagePath: "assets/replacement.webp" }),
      updateCardImageFit: async () => makeCard({ imageFit: "fit" }),
      updateCard: async () => makeCard({ id: "card-2", title: "Loose idea edited" }),
      getTripScheduleDays: async () => days,
    });
    const getSchedule = adapter.vault.getTripScheduleDays.bind(adapter.vault);
    let scheduleLoads = 0;
    adapter.vault.getTripScheduleDays = async (tripId: string) => {
      scheduleLoads += 1;
      return getSchedule(tripId);
    };
    const vault = new VaultState(adapter);
    await vault.load();
    scheduleLoads = 0;

    await vault.pasteFromClipboard("card-1", { x: 0, y: 0 });
    await vault.pickAndAttachImage("card-1");
    await vault.updateCardImageFit({ id: "card-1", imageFit: "fit" });
    expect(scheduleLoads).toBe(3);

    await vault.updateCard({ id: "card-2", title: "Loose idea edited", notes: null, sourceUrl: null });
    expect(scheduleLoads).toBe(3);
  });

  it("keeps ordered Group children indexed and rolls failed Group previews back", async () => {
    const adapter = stateScenario({
      initialTrips: [makeTrip()],
      initialGroups: [
        {
          id: "group-1", tripId: "trip-1", parentGroupId: null, title: "Root", color: "sky",
          sortOrder: 0, posX: 10, posY: 20, wrapWidth: 400,
          createdAt: "2026-01-01T00:00:00Z", updatedAt: "2026-01-01T00:00:00Z",
        },
        {
          id: "group-2", tripId: "trip-1", parentGroupId: "group-1", title: "Nested", color: "mint",
          sortOrder: 1, posX: 0, posY: 0, wrapWidth: null,
          createdAt: "2026-01-01T00:00:00Z", updatedAt: "2026-01-01T00:00:00Z",
        },
      ],
      initialCards: [makeCard({ groupId: "group-1", sortOrder: 0 })],
    });
    adapter.vault.moveGroup = vi.fn().mockRejectedValue(new Error("move failed"));
    const vault = new VaultState(adapter);
    await vault.load();
    expect(vault.childrenOfGroup("group-1").map((child) => child.kind)).toEqual(["card", "group"]);

    const preview = vault.beginGroupPreview("group-2");
    preview.preview({ parentGroupId: null, posX: 99 });
    await expect(preview.commit({ kind: "move", targetParentGroupId: null })).rejects.toThrow("move failed");
    expect(vault.groups.find((group) => group.id === "group-2")).toMatchObject({ parentGroupId: "group-1", posX: 0 });
  });

  it("follows through a confirmed trim and makes Schedule drag commits idempotent", async () => {
    const trip = makeTrip();
    const card = makeCard();
    const days = makeScheduleDays(trip);
    days[1].sections[0].entries = [{
      id: "existing-entry", sectionId: days[1].sections[0].id, cardId: card.id,
      title: null, notes: null, sortOrder: 0, linkedCard: card,
    }];
    const trimmedDays: ScheduleDay[] = [structuredClone(days[0])];
    trimmedDays[0].sections[0].entries = [{
      ...days[1].sections[0].entries[0], sectionId: trimmedDays[0].sections[0].id,
    }];
    const scheduledDays = structuredClone(trimmedDays);
    scheduledDays[0].sections[0].entries.push({
      id: "new-entry", sectionId: scheduledDays[0].sections[0].id, cardId: card.id,
      title: null, notes: null, sortOrder: 1, linkedCard: card,
    });
    const scheduleResponses = [trimmedDays, scheduledDays];
    const adapter = stateScenario({
      initialTrips: [trip], initialCards: [card], scheduleDays: { "trip-1": days },
    }, {
      updateTrip: async (input) => makeTrip({ dayCount: input.dayCount }),
      createLinkedEntry: async () => scheduledDays[0].sections[0].entries[1],
      getTripScheduleDays: async () => scheduleResponses.shift() ?? scheduledDays,
    });
    const vault = new VaultState(adapter);
    await vault.load();

    const result = await vault.updateTrip({
      id: "trip-1", title: "Siquijor", startDate: null, dayCount: 1,
      trimMode: "move_to_last_day_all_day",
    });
    expect(result.status).toBe("updated");
    expect(vault.scheduleDays).toHaveLength(1);

    vault.startScheduleDrag(vault.cards[0], 10, 20);
    await vault.commitScheduleDrag(vault.scheduleDays[0].sections[0].id);
    await vault.commitScheduleDrag(vault.scheduleDays[0].sections[0].id);
    expect(vault.scheduleDays[0].sections[0].entries).toHaveLength(2);
  });

  it("imports dropped image files by supported extension or image MIME type while skipping non-images", async () => {
    let createdCount = 0;
    const adapter = stateScenario(
      {
        initialTrips: [makeTrip()],
      },
      {
        createCardFromImageBytes: async (input) =>
          makeCard({
            id: `dropped-${++createdCount}`,
            tripId: input.tripId,
            imagePath: `assets/${input.tripId}/img-${createdCount}.${input.extension}`,
            posX: input.posX,
            posY: input.posY,
          }),
      }
    );

    const vault = new VaultState(adapter);
    await vault.load();

    const makeDroppedFile = (name: string, bytes: number[], type: string): File => {
      const file = new File([new Uint8Array(bytes)], name, { type });
      Object.defineProperty(file, "arrayBuffer", {
        value: async () => new Uint8Array(bytes).buffer,
      });
      return file;
    };

    const files = [
      makeDroppedFile("notes.txt", [65, 66], "text/plain"),
      makeDroppedFile("lagoon.WEBP", [1, 2, 3], ""),
      makeDroppedFile("clipboard", [4, 5, 6], "image/png"),
    ];

    const created = await vault.importDroppedImages(files, { x: 100, y: 200 });

    expect(created.map((card) => card.id)).toEqual(["dropped-1", "dropped-2"]);
    expect(adapter.vault.createCardFromImageBytes).toHaveBeenCalledTimes(2);
    expect(adapter.vault.createCardFromImageBytes).toHaveBeenNthCalledWith(1, {
      tripId: "trip-1",
      bytes: [1, 2, 3],
      extension: "webp",
      posX: 100,
      posY: 200,
    });
    expect(adapter.vault.createCardFromImageBytes).toHaveBeenNthCalledWith(2, {
      tripId: "trip-1",
      bytes: [4, 5, 6],
      extension: "png",
      posX: 124,
      posY: 224,
    });
    expect(vault.cards.map((card) => card.id)).toEqual(["dropped-1", "dropped-2"]);
  });
});
