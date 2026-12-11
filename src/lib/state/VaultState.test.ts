import { describe, expect, it, vi } from "vitest";
import type { Card, Group, ScheduleDay, Trip, TripSnapshot } from "../domain/types";
import { createWorkflowScenario } from "../../test/workflowScenario";
import type { ScenarioSeed } from "../../test/scenarioData";
import { VaultState } from "./VaultState.svelte";
import { makeScheduleDays } from "../../test/stubServices";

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

function makeCard(overrides: Partial<Card> = {}): Card {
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
    posX: 10,
    posY: 20,
    width: 240,
    imageHeight: 160,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function createVaultChangeChannel() {
  let listener: (() => void) | null = null;
  const unsubscribe = vi.fn(() => {
    listener = null;
  });
  return {
    onVaultChanged: (handler: () => void) => {
      listener = handler;
      return unsubscribe;
    },
    emit: () => {
      listener?.();
    },
    isSubscribed: () => listener !== null,
    unsubscribe,
  };
}

function stateScenario(
  seed: ScenarioSeed = {},
  vault: Parameters<typeof createWorkflowScenario>[1] = {},
  desktop: Parameters<typeof createWorkflowScenario>[2] = {},
) {
  const test = createWorkflowScenario(seed, vault, desktop);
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
    vault.jumpToScheduleEntry("day-1", "entry-1");
    await vi.advanceTimersByTimeAsync(1500);
    vault.jumpToScheduleEntry("day-2", "entry-2");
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
      categories: [],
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

    await vault.createLinkedEntry({
      sectionId: vault.scheduleDays[0].sections[0].id,
      cardId: vault.cards[0].id,
    });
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

  it("reloads Trips and active Trip snapshot on external Vault changes and unsubscribes on dispose", async () => {
    const trip1 = makeTrip({ id: "trip-1", title: "Siquijor" });
    const card1 = makeCard({ id: "card-1", tripId: "trip-1", title: "Coco Grove" });
    const initialDays = makeScheduleDays(trip1);

    let currentTrips: Trip[] = [trip1];
    let currentSnapshot: TripSnapshot = {
      cards: [card1],
      groups: [],
      categories: [],
      scheduleDays: initialDays,
    };

    const channel = createVaultChangeChannel();

    const adapter = stateScenario(
      {},
      {
        listTrips: async () => structuredClone(currentTrips),
        getTripSnapshot: async () => structuredClone(currentSnapshot),
      },
      { onVaultChanged: channel.onVaultChanged },
    );

    const vault = new VaultState(adapter);
    await vault.load();
    expect(channel.isSubscribed()).toBe(true);

    // Simulate external MCP commit adding a Trip, a Card, a Group, and a Schedule Entry
    const updatedTrip1 = makeTrip({ id: "trip-1", title: "Siquijor Island" });
    const trip2 = makeTrip({ id: "trip-2", title: "Kyoto" });
    const card2 = makeCard({ id: "card-2", tripId: "trip-1", title: "Salagdoong Beach" });
    const updatedDays = structuredClone(initialDays);
    updatedDays[1].sections[0].entries = [
      {
        id: "entry-mcp",
        sectionId: updatedDays[1].sections[0].id,
        cardId: card2.id,
        title: null,
        notes: "Afternoon swim",
        sortOrder: 0,
        linkedCard: card2,
      },
    ];
    currentTrips = [updatedTrip1, trip2];
    currentSnapshot = {
      cards: [card1, card2],
      groups: [
        {
          id: "group-mcp",
          tripId: "trip-1",
          parentGroupId: null,
          title: "Beaches",
          color: "sky",
          sortOrder: 0,
          posX: 80,
          posY: 80,
          wrapWidth: null,
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        },
      ],
      categories: [],
      scheduleDays: updatedDays,
    };

    channel.emit();
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-1", "card-2"]);
    });

    expect(vault.trips.map((t) => `${t.id}:${t.title}`)).toEqual([
      "trip-1:Siquijor Island",
      "trip-2:Kyoto",
    ]);
    expect(vault.groups.map((g) => g.id)).toEqual(["group-mcp"]);
    expect(vault.scheduleDays[1].sections[0].entries.map((e) => e.id)).toEqual(["entry-mcp"]);

    const listTripsCallsBeforeDispose = vi.mocked(adapter.vault.listTrips).mock.calls.length;
    vault.dispose();
    expect(channel.unsubscribe).toHaveBeenCalledTimes(1);
    channel.emit();
    await Promise.resolve();
    expect(vi.mocked(adapter.vault.listTrips).mock.calls.length).toBe(listTripsCallsBeforeDispose);
  });

  it("recovers cleanly on external Vault changes when the active Trip is deleted, shortened, or created from an empty Vault", async () => {
    const trip1 = makeTrip({ id: "trip-1", title: "Siquijor", dayCount: 2 });
    const trip2 = makeTrip({ id: "trip-2", title: "Kyoto", dayCount: 1 });
    const trip1Days = makeScheduleDays(trip1);
    const trip2Days = makeScheduleDays(trip2);
    const card1 = makeCard({ id: "card-1", tripId: "trip-1" });
    const card2 = makeCard({ id: "card-2", tripId: "trip-2", title: "Gion" });

    let currentTrips: Trip[] = [trip1, trip2];
    const snapshots: Record<string, TripSnapshot> = {
      "trip-1": { cards: [card1], groups: [], categories: [], scheduleDays: trip1Days },
      "trip-2": { cards: [card2], groups: [], categories: [], scheduleDays: trip2Days },
    };

    const channel = createVaultChangeChannel();
    const adapter = stateScenario(
      {},
      {
        listTrips: async () => structuredClone(currentTrips),
        getTripSnapshot: async (tripId) => {
          const snap = snapshots[tripId];
          if (!snap) throw new Error(`Trip ${tripId} not found`);
          return structuredClone(snap);
        },
      },
      { onVaultChanged: channel.onVaultChanged },
    );

    const vault = new VaultState(adapter);
    await vault.load();

    // 1. Active Trip shortened to 1 day -> scheduleDays reflects Day 1 only
    currentTrips = [makeTrip({ id: "trip-1", title: "Siquijor", dayCount: 1 }), trip2];
    snapshots["trip-1"] = { cards: [card1], groups: [], categories: [], scheduleDays: [trip1Days[0]] };
    channel.emit();
    await vi.waitFor(() => {
      expect(vault.scheduleDays).toHaveLength(1);
    });
    expect(vault.scheduleDays[0].id).toBe(trip1Days[0].id);

    // 2. Active Trip deleted externally -> falls back cleanly to trip-2
    currentTrips = [trip2];
    delete snapshots["trip-1"];
    channel.emit();
    await vi.waitFor(() => {
      expect(vault.activeTripId).toBe("trip-2");
      expect(vault.loadedTripId).toBe("trip-2");
    });
    expect(vault.cards.map((c) => c.id)).toEqual(["card-2"]);
    expect(vault.errorMessage).toBeNull();

    // 3. Last Trip deleted externally -> clears active Trip cleanly
    currentTrips = [];
    delete snapshots["trip-2"];
    channel.emit();
    await vi.waitFor(() => {
      expect(vault.activeTripId).toBeNull();
    });
    expect(vault.cards).toEqual([]);
    expect(vault.groups).toEqual([]);
    expect(vault.scheduleDays).toEqual([]);
    expect(vault.errorMessage).toBeNull();

    // 4. First Trip created externally in an empty Vault -> automatically selected & loaded
    const trip3 = makeTrip({ id: "trip-3", title: "Oaxaca", dayCount: 1 });
    const card3 = makeCard({ id: "card-3", tripId: "trip-3", title: "Mezcaleria" });
    currentTrips = [trip3];
    snapshots["trip-3"] = { cards: [card3], groups: [], categories: [], scheduleDays: makeScheduleDays(trip3) };
    channel.emit();
    await vi.waitFor(() => {
      expect(vault.activeTripId).toBe("trip-3");
      expect(vault.loadedTripId).toBe("trip-3");
    });
    expect(vault.cards.map((c) => c.id)).toEqual(["card-3"]);

    vault.dispose();
  });

  it("defers external Vault reloads during active Card/Group drag or resize previews and Schedule drags until commit or cancel", async () => {
    const trip = makeTrip({ id: "trip-1" });
    const card1 = makeCard({ id: "card-1", tripId: "trip-1", posX: 10, posY: 20 });
    const group1: Group = {
      id: "group-1",
      tripId: "trip-1",
      parentGroupId: null,
      title: "Stays",
      color: "sky",
      sortOrder: 0,
      posX: 100,
      posY: 100,
      wrapWidth: 400,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const days = makeScheduleDays(trip);

    let currentCards: Card[] = [card1];
    let currentGroups: Group[] = [group1];
    const channel = createVaultChangeChannel();

    const adapter = stateScenario(
      {},
      {
        listTrips: async () => [trip],
        getTripSnapshot: async () => ({
          cards: structuredClone(currentCards),
          groups: structuredClone(currentGroups),
          categories: [],
          scheduleDays: structuredClone(days),
        }),
        updateGroupWrapWidth: async (input) => {
          const updated: Group = { ...group1, wrapWidth: input.wrapWidth };
          currentGroups = [updated];
          return updated;
        },
      },
      { onVaultChanged: channel.onVaultChanged },
    );

    const vault = new VaultState(adapter);
    await vault.load();
    vi.mocked(adapter.vault.listTrips).mockClear();

    // 1. Active Card drag preview defers external reload until cancel()
    const cardPreview = vault.beginCardPreview("card-1");
    cardPreview.preview({ posX: 150, posY: 180 });

    const externalCard = makeCard({ id: "card-mcp", tripId: "trip-1", title: "External" });
    currentCards = [card1, externalCard];
    channel.emit();
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();
    expect(vault.cards).toHaveLength(1);
    expect(vault.cards[0].posX).toBe(150);

    cardPreview.cancel();
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-1", "card-mcp"]);
    });
    expect(vault.cards[0].posX).toBe(10);

    // 2. Active Group resize preview defers external reload until commit() finishes
    vi.mocked(adapter.vault.listTrips).mockClear();
    const groupPreview = vault.beginGroupPreview("group-1");
    groupPreview.preview({ wrapWidth: 520 });

    const externalCard2 = makeCard({ id: "card-mcp-2", tripId: "trip-1", title: "External 2" });
    currentCards = [card1, externalCard, externalCard2];
    channel.emit();
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();

    await groupPreview.commit({ kind: "wrapWidth" });
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-1", "card-mcp", "card-mcp-2"]);
    });
    expect(vault.groups[0].wrapWidth).toBe(520);

    // 3. Active Schedule board inline-edit/drag scope defers external reload until cleared
    vi.mocked(adapter.vault.listTrips).mockClear();
    vault.setInlineEditing("schedule", true);
    const externalCard3 = makeCard({ id: "card-mcp-3", tripId: "trip-1", title: "External 3" });
    currentCards = [card1, externalCard, externalCard2, externalCard3];
    channel.emit();
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();

    vault.setInlineEditing("schedule", false);
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual([
        "card-1",
        "card-mcp",
        "card-mcp-2",
        "card-mcp-3",
      ]);
    });

    vault.dispose();
  });

  it("defers external Vault reloads during inline edits and avoids clobbering an interaction started while a reload is in flight", async () => {
    const trip = makeTrip({ id: "trip-1" });
    const card1 = makeCard({ id: "card-1", tripId: "trip-1", title: "Original", posX: 10, posY: 20 });
    const days = makeScheduleDays(trip);

    let currentCards: Card[] = [card1];
    const channel = createVaultChangeChannel();
    let releaseSnapshot: ((snapshot: TripSnapshot) => void) | null = null;
    let holdNextSnapshot = false;

    const adapter = stateScenario(
      {},
      {
        listTrips: async () => [trip],
        getTripSnapshot: async () => {
          if (holdNextSnapshot) {
            holdNextSnapshot = false;
            return new Promise<TripSnapshot>((resolve) => {
              releaseSnapshot = resolve;
            });
          }
          return {
            cards: structuredClone(currentCards),
            groups: [],
            categories: [],
            scheduleDays: structuredClone(days),
          };
        },
      },
      { onVaultChanged: channel.onVaultChanged },
    );

    const vault = new VaultState(adapter);
    await vault.load();
    vi.mocked(adapter.vault.listTrips).mockClear();

    // 1. Inline edit lock defers reload until cleared
    vault.setInlineEditing("canvas", true);
    currentCards = [makeCard({ id: "card-1", tripId: "trip-1", title: "Updated by MCP", posX: 10, posY: 20 })];
    channel.emit();
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();
    expect(vault.cards[0].title).toBe("Original");

    vault.setInlineEditing("canvas", false);
    await vi.waitFor(() => {
      expect(vault.cards[0].title).toBe("Updated by MCP");
    });

    // 2. If a drag preview starts while an external reload is already in flight, do not overwrite live preview
    holdNextSnapshot = true;
    const mcpCard = makeCard({ id: "card-2", tripId: "trip-1", title: "Added Mid-Flight" });
    currentCards = [...currentCards, mcpCard];
    channel.emit();
    await vi.waitFor(() => {
      expect(releaseSnapshot).not.toBeNull();
    });

    const preview = vault.beginCardPreview("card-1");
    preview.preview({ posX: 333, posY: 444 });

    releaseSnapshot!({
      cards: structuredClone(currentCards),
      groups: [],
      categories: [],
      scheduleDays: structuredClone(days),
    });
    await Promise.resolve();
    await Promise.resolve();

    // Preview must remain intact until cancelled/committed
    expect(vault.cards).toHaveLength(1);
    expect(vault.cards[0].posX).toBe(333);

    preview.cancel();
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-1", "card-2"]);
    });

    vault.dispose();
  });

  it("discards stale in-flight external reloads when a local mutation commits and re-syncs without clobbering local writes", async () => {
    const trip = makeTrip({ id: "trip-1" });
    const card1 = makeCard({ id: "card-1", tripId: "trip-1", title: "Existing" });
    const days = makeScheduleDays(trip);

    let dbCards: Card[] = [card1];
    const channel = createVaultChangeChannel();
    let releaseStaleSnapshot: ((snapshot: TripSnapshot) => void) | null = null;
    let holdNextSnapshot = false;

    const adapter = stateScenario(
      {},
      {
        listTrips: async () => [trip],
        getTripSnapshot: async () => {
          if (holdNextSnapshot) {
            holdNextSnapshot = false;
            return new Promise<TripSnapshot>((resolve) => {
              releaseStaleSnapshot = resolve;
            });
          }
          return {
            cards: structuredClone(dbCards),
            groups: [],
            categories: [],
            scheduleDays: structuredClone(days),
          };
        },
        createCard: async (input) => {
          const created = makeCard({
            id: "card-local",
            tripId: input.tripId,
            title: input.title,
            posX: input.posX,
            posY: input.posY,
          });
          dbCards = [...dbCards, created];
          return created;
        },
      },
      { onVaultChanged: channel.onVaultChanged },
    );

    const vault = new VaultState(adapter);
    await vault.load();

    // Start an external reload whose snapshot predates the local mutation
    const externalCard = makeCard({ id: "card-mcp", tripId: "trip-1", title: "From MCP" });
    dbCards = [card1, externalCard];
    const stalePreWriteSnapshot: TripSnapshot = {
      cards: structuredClone(dbCards),
      groups: [],
      categories: [],
      scheduleDays: structuredClone(days),
    };
    holdNextSnapshot = true;
    channel.emit();
    await vi.waitFor(() => {
      expect(releaseStaleSnapshot).not.toBeNull();
    });

    // Local write commits while the external reload is still in flight
    await vault.createCard({
      tripId: "trip-1",
      title: "Fresh Local Card",
      notes: null,
      sourceUrl: null,
      posX: 40,
      posY: 50,
    });
    expect(vault.cards.map((c) => c.id)).toEqual(["card-1", "card-local"]);

    // Resolve the stale external snapshot -> MUST NOT clobber card-local; must re-fetch merged DB state
    releaseStaleSnapshot!(stalePreWriteSnapshot);
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-1", "card-mcp", "card-local"]);
    });

    vault.dispose();
  });

  it("flushes pendingExternalReload even when reloadCanvas rejects inside beginPreview().commit()", async () => {
    const trip = makeTrip({ id: "trip-1" });
    const card1 = makeCard({ id: "card-1", tripId: "trip-1", title: "Initial", posX: 10, posY: 20 });
    const group1: Group = {
      id: "group-1",
      tripId: "trip-1",
      parentGroupId: null,
      title: "Stops",
      color: "sky",
      sortOrder: 0,
      posX: 0,
      posY: 0,
      wrapWidth: null,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const days = makeScheduleDays(trip);

    let dbCards: Card[] = [card1];
    let failNextListCards = false;
    const channel = createVaultChangeChannel();

    const adapter = stateScenario(
      {},
      {
        listTrips: async () => [trip],
        getTripSnapshot: async () => ({
          cards: structuredClone(dbCards),
          groups: [group1],
          categories: [],
          scheduleDays: structuredClone(days),
        }),
        moveCard: async () => card1,
        listCards: async () => {
          if (failNextListCards) {
            failNextListCards = false;
            throw new Error("transient listCards failure");
          }
          return structuredClone(dbCards);
        },
        listGroups: async () => [group1],
      },
      { onVaultChanged: channel.onVaultChanged },
    );

    const vault = new VaultState(adapter);
    await vault.load();

    const preview = vault.beginCardPreview("card-1");
    preview.preview({ posX: 100, posY: 120 });

    // Queue an external reload while the preview is active
    const externalCard = makeCard({ id: "card-mcp-after-fail", tripId: "trip-1", title: "External" });
    dbCards = [card1, externalCard];
    channel.emit();

    failNextListCards = true;
    await expect(
      preview.commit({ kind: "move", targetGroupId: "group-1", targetIndex: 0 }),
    ).rejects.toThrow("transient listCards failure");

    // Pending external reload must NOT be stranded after reloadCanvas throws
    await vi.waitFor(() => {
      expect(vault.cards.map((c) => c.id)).toEqual(["card-1", "card-mcp-after-fail"]);
    });

    vault.dispose();
  });

  it("manages Trip Categories, categoryMap, Card category assignment, and non-destructive Category deletion", async () => {
    const trip = makeTrip({ id: "trip-1" });
    const goCat = {
      id: "cat-go",
      tripId: "trip-1",
      name: "Places to Go",
      color: "sky",
      sortOrder: 0,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const eatCat = {
      id: "cat-eat",
      tripId: "trip-1",
      name: "Places to Eat",
      color: "peach",
      sortOrder: 1,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const card1 = makeCard({ id: "card-1", tripId: "trip-1", title: "Kiyomizu", categoryId: null });
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [{
      id: "entry-1",
      sectionId: days[0].sections[0].id,
      cardId: card1.id,
      title: null,
      notes: null,
      sortOrder: 0,
      linkedCard: card1,
    }];

    let scheduleCallCount = 0;
    const transitCat = {
      id: "cat-transit",
      tripId: "trip-1",
      name: "Transit",
      color: "mint",
      sortOrder: 2,
      createdAt: "2026-01-02T00:00:00Z",
      updatedAt: "2026-01-02T00:00:00Z",
    };
    const renamedTransit = { ...transitCat, name: "Trains", color: "lemon" };
    const categorizedCard = { ...card1, categoryId: transitCat.id };

    const adapter = stateScenario(
      {
        initialTrips: [trip],
        initialCards: [card1],
        initialCategories: [goCat, eatCat],
        scheduleDays: { "trip-1": days },
      },
      {
        createCategory: async () => transitCat,
        updateCategory: async () => renamedTransit,
        updateCardCategory: async () => categorizedCard,
        deleteCategory: async () => undefined,
        getTripScheduleDays: async () => {
          scheduleCallCount += 1;
          return structuredClone(days);
        },
      },
    );

    const vault = new VaultState(adapter);
    await vault.load();

    expect(vault.categories.map((c) => c.id)).toEqual(["cat-go", "cat-eat"]);
    expect(vault.categoryMap.get("cat-go")?.name).toBe("Places to Go");

    const created = await vault.createCategory({ tripId: "trip-1", name: "Transit", color: "mint" });
    expect(created.id).toBe("cat-transit");
    expect(vault.categories).toHaveLength(3);
    expect(vault.categoryMap.get("cat-transit")?.color).toBe("mint");

    const updated = await vault.updateCategory({ id: "cat-transit", name: "Trains", color: "lemon" });
    expect(updated.name).toBe("Trains");
    expect(vault.categoryMap.get("cat-transit")?.color).toBe("lemon");

    // Assign category to a scheduled card -> updates card and reloads schedule
    await vault.setCardCategory("card-1", "cat-transit");
    expect(vault.cards[0].categoryId).toBe("cat-transit");
    expect(scheduleCallCount).toBe(1);

    // Filter by the category, then delete it -> clears filter, resets card categoryId to null, reloads schedule
    vault.setCanvasCategoryFilter("cat-transit");
    expect(vault.activeCanvasCategoryFilter).toBe("cat-transit");

    await vault.deleteCategory("cat-transit");
    expect(vault.categories.map((c) => c.id)).toEqual(["cat-go", "cat-eat"]);
    expect(vault.cards[0].categoryId).toBeNull();
    expect(vault.activeCanvasCategoryFilter).toBeNull();
    expect(scheduleCallCount).toBe(2);

    vault.dispose();
  });

  it("manages activeTab, addDay, and tab-aware jump helpers", async () => {
    const trip1 = makeTrip({ id: "trip-1", dayCount: 2 });
    const trip2 = makeTrip({ id: "trip-2", title: "Kyoto", dayCount: 1 });
    const days1 = makeScheduleDays(trip1);
    const addedDay: ScheduleDay = {
      id: "trip-1-day-3",
      tripId: "trip-1",
      sortOrder: 2,
      sections: [{
        id: "trip-1-day-3-all-day",
        dayId: "trip-1-day-3",
        name: "All-Day",
        isDefaultAllDay: true,
        sortOrder: 0,
        entries: [],
      }],
    };

    const adapter = stateScenario(
      {
        initialTrips: [trip1, trip2],
        scheduleDays: { "trip-1": days1, "trip-2": makeScheduleDays(trip2) },
      },
      {
        addDay: async () => addedDay,
      },
    );

    const vault = new VaultState(adapter);
    await vault.load();

    expect(vault.activeTab).toBe("canvas");
    vault.setActiveTab("schedule");
    expect(vault.activeTab).toBe("schedule");
    vault.toggleActiveTab();
    expect(vault.activeTab).toBe("map");
    vault.toggleActiveTab();
    expect(vault.activeTab).toBe("canvas");

    const day3 = await vault.addDay();
    expect(day3.id).toBe("trip-1-day-3");
    expect(vault.scheduleDays).toHaveLength(3);
    expect(vault.activeTrip?.dayCount).toBe(3);

    // Jump from Canvas to Schedule Entry
    vault.jumpToScheduleEntry("trip-1-day-2", "entry-42");
    expect(vault.activeTab).toBe("schedule");
    expect(vault.highlightedEntryId).toBe("entry-42");

    // Jump from Schedule back to Canvas Card
    vault.jumpToCanvasCard("card-9");
    expect(vault.activeTab).toBe("canvas");
    expect(vault.pendingCanvasFocusCardId).toBe("card-9");
    vault.clearPendingCanvasFocusCard();
    expect(vault.pendingCanvasFocusCardId).toBeNull();

    // Switching trips clears canvas category filter & pending focus
    vault.setCanvasCategoryFilter("uncategorized");
    vault.jumpToCanvasCard("card-9");
    await vault.selectTrip("trip-2");
    expect(vault.activeCanvasCategoryFilter).toBeNull();
    expect(vault.pendingCanvasFocusCardId).toBeNull();

    vault.dispose();
  });

  it("refreshes categories on external vault-changed, clears stale deleted filter, and defers during inline edits", async () => {
    const trip = makeTrip({ id: "trip-1" });
    const goCat = {
      id: "cat-go",
      tripId: "trip-1",
      name: "Places to Go",
      color: "sky",
      sortOrder: 0,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const eatCat = {
      id: "cat-eat",
      tripId: "trip-1",
      name: "Places to Eat",
      color: "peach",
      sortOrder: 1,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    let dbCategories = [goCat, eatCat];
    const days = makeScheduleDays(trip);
    const channel = createVaultChangeChannel();

    const adapter = stateScenario(
      {},
      {
        listTrips: async () => [trip],
        getTripSnapshot: async () => ({
          cards: [],
          groups: [],
          categories: structuredClone(dbCategories),
          scheduleDays: structuredClone(days),
        }),
      },
      { onVaultChanged: channel.onVaultChanged },
    );

    const vault = new VaultState(adapter);
    await vault.load();
    vault.setCanvasCategoryFilter("cat-eat");

    // External delete of cat-eat while inline editing categories -> must defer
    vault.setInlineEditing("categories", true);
    dbCategories = [goCat];
    channel.emit();
    await new Promise((r) => setTimeout(r, 15));
    expect(vault.categories.map((c) => c.id)).toEqual(["cat-go", "cat-eat"]);
    expect(vault.activeCanvasCategoryFilter).toBe("cat-eat");

    // Ending inline edit flushes reload -> updates categories & clears stale deleted filter
    vault.setInlineEditing("categories", false);
    await vi.waitFor(() => {
      expect(vault.categories.map((c) => c.id)).toEqual(["cat-go"]);
    });
    expect(vault.activeCanvasCategoryFilter).toBeNull();

    vault.dispose();
  });

  it("evicts cached Canvas camera entry when a Trip is deleted", async () => {
    const trip1 = makeTrip({ id: "trip-1", title: "Kyoto" });
    const trip2 = makeTrip({ id: "trip-2", title: "Osaka" });
    const adapter = stateScenario(
      { initialTrips: [trip1, trip2] },
      { deleteTrip: async () => undefined },
    );

    const vault = new VaultState(adapter);
    await vault.load();
    vault.setCachedCanvasCamera("trip-1", { panX: 120, panY: -40, zoom: 1.5 });
    vault.setCachedCanvasCamera("trip-2", { panX: 10, panY: 20, zoom: 0.9 });
    expect(vault.getCachedCanvasCamera("trip-1")).toEqual({ panX: 120, panY: -40, zoom: 1.5 });

    await vault.deleteTrip("trip-1");

    expect(vault.getCachedCanvasCamera("trip-1")).toBeNull();
    expect(vault.getCachedCanvasCamera("trip-2")).toEqual({ panX: 10, panY: 20, zoom: 0.9 });
    vault.dispose();
  });

  it("computes reactive budgetSummary and syncs schedule when updating card price or deleting standalone entry category", async () => {
    const trip = makeTrip({ id: "trip-1", title: "Kyoto", currency: "CNY", budgetMinor: 100_000 });
    const stayCat = {
      id: "cat-stay",
      tripId: "trip-1",
      name: "Places to Stay",
      color: "lavender",
      sortOrder: 0,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const eatCat = {
      id: "cat-eat",
      tripId: "trip-1",
      name: "Places to Eat",
      color: "peach",
      sortOrder: 1,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    let hotel = makeCard({
      id: "card-hotel",
      tripId: "trip-1",
      categoryId: stayCat.id,
      priceMinMinor: 40_000,
      priceMaxMinor: 50_000,
    });
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      {
        id: "entry-hotel",
        sectionId: days[0].sections[0].id,
        cardId: hotel.id,
        title: null,
        notes: null,
        priceMinMinor: null,
        priceMaxMinor: null,
        categoryId: null,
        sortOrder: 0,
        linkedCard: hotel,
      },
      {
        id: "entry-ramen",
        sectionId: days[0].sections[0].id,
        cardId: null,
        title: "Ramen",
        notes: null,
        priceMinMinor: 10_000,
        priceMaxMinor: 15_000,
        categoryId: eatCat.id,
        sortOrder: 1,
        linkedCard: null,
      },
    ];

    const adapter = stateScenario(
      {
        initialTrips: [trip],
        initialCards: [hotel],
        initialCategories: [stayCat, eatCat],
        scheduleDays: { "trip-1": days },
      },
      {
        updateCardPrice: async (input) => {
          hotel = { ...hotel, priceMinMinor: input.priceMinMinor, priceMaxMinor: input.priceMaxMinor };
          days[0].sections[0].entries[0] = {
            ...days[0].sections[0].entries[0],
            linkedCard: hotel,
          };
          return hotel;
        },
        deleteCategory: async (categoryId) => {
          for (const day of days) {
            for (const sec of day.sections) {
              sec.entries = sec.entries.map((e) =>
                e.categoryId === categoryId ? { ...e, categoryId: null } : e,
              );
            }
          }
        },
        getTripScheduleDays: async () => structuredClone(days),
      },
    );

    const vault = new VaultState(adapter);
    await vault.load();

    expect(vault.budgetSummary.total).toEqual({
      minMinor: 50_000,
      maxMinor: 65_000,
      pricedCount: 2,
      unpricedCount: 0,
    });
    expect(vault.budgetSummary.status).toEqual({
      kind: "within",
      remainingMinMinor: 35_000,
      remainingMaxMinor: 50_000,
    });
    expect(vault.dayBudgetMap.get(days[0].id)?.rollup.minMinor).toBe(50_000);
    expect(vault.sectionBudgetMap.get(days[0].sections[0].id)?.rollup.maxMinor).toBe(65_000);

    // Updating linked card price reloads schedule and updates reactive budgetSummary
    await vault.updateCardPrice({
      cardId: hotel.id,
      priceMinMinor: 95_000,
      priceMaxMinor: 120_000,
    });
    expect(vault.budgetSummary.total).toEqual({
      minMinor: 105_000,
      maxMinor: 135_000,
      pricedCount: 2,
      unpricedCount: 0,
    });
    expect(vault.budgetSummary.status).toEqual({
      kind: "over",
      overageMinMinor: 5_000,
      overageMaxMinor: 35_000,
    });

    // Deleting a category used only by a standalone entry still triggers reloadSchedule
    await vault.deleteCategory(eatCat.id);
    expect(adapter.vault.getTripScheduleDays).toHaveBeenCalled();
    expect(vault.budgetSummary.categories.map((c) => c.categoryName)).toEqual([
      "Places to Stay",
      "Uncategorized",
    ]);

    // Export forwards includeBudget flag
    await vault.saveItineraryHtml(false, true);
    expect(adapter.itinerary.saveItineraryHtml).toHaveBeenCalledWith({
      tripId: "trip-1",
      includeBackupIdeas: false,
      includeBudget: true,
      defaultFilename: "kyoto.html",
    });

    vault.dispose();
  });

  it("hydrates cached routes on Trip load, enforces max-2 concurrency, and negatively caches unroutable pairs", async () => {
    const locA = { name: "Kyoto Station", address: null, latitude: 34.98585, longitude: 135.75877 };
    const locB = { name: "Fushimi Inari", address: null, latitude: 34.96714, longitude: 135.77267 };
    const locC = { name: "Kiyomizu-dera", address: null, latitude: 34.99486, longitude: 135.78505 };
    const locD = { name: "Arashiyama", address: null, latitude: 35.01164, longitude: 135.67676 };

    const trip = makeTrip({ defaultTravelMode: "driving", distanceUnit: "km" });
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      { id: "e1", sectionId: days[0].sections[0].id, cardId: null, title: "Station", notes: null, location: locA, sortOrder: 0 },
      { id: "e2", sectionId: days[0].sections[0].id, cardId: null, title: "Inari", notes: null, location: locB, sortOrder: 1 },
      { id: "e3", sectionId: days[0].sections[0].id, cardId: null, title: "Kiyomizu", notes: null, location: locC, sortOrder: 2 },
      { id: "e4", sectionId: days[0].sections[0].id, cardId: null, title: "Arashiyama", notes: null, location: locD, sortOrder: 3 },
    ];

    let inFlight = 0;
    let maxInFlight = 0;
    const resolvers: Array<() => void> = [];
    const resolveRoute = vi.fn(async (query) => {
      inFlight += 1;
      maxInFlight = Math.max(maxInFlight, inFlight);
      await new Promise<void>((resolve) => resolvers.push(resolve));
      inFlight -= 1;
      // Make C->D unroutable (straight_line_fallback)
      if (Math.round(query.destLat * 100_000) === 3501164) {
        return {
          originLatE5: Math.round(query.originLat * 100_000),
          originLngE5: Math.round(query.originLng * 100_000),
          destLatE5: Math.round(query.destLat * 100_000),
          destLngE5: Math.round(query.destLng * 100_000),
          travelMode: query.travelMode,
          distanceMeters: 9_800,
          durationSeconds: null,
          source: "straight_line_fallback" as const,
          fetchedAt: null,
        };
      }
      return {
        originLatE5: Math.round(query.originLat * 100_000),
        originLngE5: Math.round(query.originLng * 100_000),
        destLatE5: Math.round(query.destLat * 100_000),
        destLngE5: Math.round(query.destLng * 100_000),
        travelMode: query.travelMode,
        distanceMeters: 4_500,
        durationSeconds: 720,
        source: "mapkit" as const,
        fetchedAt: "2026-01-01T00:00:00Z",
      };
    });

    const test = createWorkflowScenario(
      { initialTrips: [trip], scheduleDays: { "trip-1": days } },
      {},
      {},
      {},
      {
        getCachedRoutes: async () => [
          {
            originLatE5: 3498585,
            originLngE5: 13575877,
            destLatE5: 3496714,
            destLngE5: 13577267,
            travelMode: "driving",
            distanceMeters: 3_100,
            durationSeconds: 540,
            source: "cache",
            fetchedAt: "2026-01-01T00:00:00Z",
          },
        ],
        resolveRoute,
      },
    );

    const vault = new VaultState(test.services);
    await vault.load();
    // Flush microtask for hydrateTripRoutes
    await Promise.resolve();
    await Promise.resolve();

    // A->B came from SQLite cache immediately; B->C and C->D are queued with max 2 in-flight
    expect(vault.scheduleTravelLegsMap.get("e2")?.distanceMeters).toBe(3_100);
    expect(vault.scheduleTravelLegsMap.get("e2")?.isEstimate).toBe(false);
    expect(maxInFlight).toBeLessThanOrEqual(2);
    expect(resolveRoute).toHaveBeenCalledTimes(2);

    while (resolvers.length > 0) {
      resolvers.shift()?.();
      await Promise.resolve();
      await Promise.resolve();
    }

    expect(vault.scheduleTravelLegsMap.get("e3")?.distanceMeters).toBe(4_500);
    expect(vault.scheduleTravelLegsMap.get("e3")?.durationSeconds).toBe(720);
    expect(vault.scheduleTravelLegsMap.get("e4")?.isEstimate).toBe(true);
    expect(vault.dayTravelSummaryMap.get(days[0].id)?.legCount).toBe(3);

    // Re-queueing C->D should NOT hit resolveRoute again due to session negative cache
    vault.queueRouteResolutions([
      { originLat: locC.latitude, originLng: locC.longitude, destLat: locD.latitude, destLng: locD.longitude, travelMode: "driving" },
    ]);
    await Promise.resolve();
    expect(resolveRoute).toHaveBeenCalledTimes(2);

    vault.dispose();
  });

  it("updates Card location with untitled auto-fill, per-leg travel mode, and Trip default travel mode", async () => {
    const trip = makeTrip({ defaultTravelMode: "driving", distanceUnit: "km" });
    const untitledCard = makeCard({ id: "card-1", title: null, location: null });
    const sensoji = {
      name: "Senso-ji",
      address: "Asakusa, Tokyo",
      latitude: 35.71476,
      longitude: 139.79665,
    };
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      { id: "e1", sectionId: days[0].sections[0].id, cardId: null, title: "Stop 1", notes: null, location: sensoji, sortOrder: 0 },
    ];

    const updatedCard = { ...untitledCard, title: "Senso-ji", location: sensoji };
    const updatedTrip = { ...trip, defaultTravelMode: "walking" as const };
    const updatedDays = structuredClone(days);
    updatedDays[0].sections[0].entries[0].travelModeOverride = "transit";

    const test = createWorkflowScenario(
      { initialTrips: [trip], initialCards: [untitledCard], scheduleDays: { "trip-1": days } },
      {
        updateCard: async () => updatedCard,
        updateTrip: async () => updatedTrip,
        updateScheduleEntryTravelMode: async () => updatedDays[0].sections[0].entries[0],
        getTripScheduleDays: async () => updatedDays,
      },
    );

    const vault = new VaultState(test.services);
    await vault.load();

    // Auto-fills title on untitled card
    await vault.updateCardLocation("card-1", sensoji, { autoFillTitle: true });
    expect(test.services.vault.updateCard).toHaveBeenCalledWith(
      expect.objectContaining({ id: "card-1", title: "Senso-ji", location: sensoji }),
    );
    expect(vault.cards[0].location).toEqual(sensoji);
    expect(vault.tripLocationRegion).not.toBeNull();

    // Updates per-leg travel mode override
    await vault.updateScheduleEntryTravelMode("e1", "transit");
    expect(test.services.vault.updateScheduleEntryTravelMode).toHaveBeenCalledWith({
      entryId: "e1",
      travelModeOverride: "transit",
    });

    // Switches Trip default travel mode
    await vault.setTripDefaultTravelMode("walking");
    expect(vault.defaultTravelMode).toBe("walking");

    vault.dispose();
  });

  it("hydrates Canvas cached routes in batch and drops stale Canvas anchor queries on switch or clear", async () => {
    vi.useFakeTimers();
    try {
      const locA = { name: "A", address: null, latitude: 34.98585, longitude: 135.75877 };
      const locB = { name: "B", address: null, latitude: 34.96714, longitude: 135.77267 };
      const locC = { name: "C", address: null, latitude: 34.99486, longitude: 135.78505 };

      const trip = makeTrip({ defaultTravelMode: "driving", distanceUnit: "km" });
      const getCachedRoutes = vi.fn(async () => [
        {
          originLatE5: 3498585,
          originLngE5: 13575877,
          destLatE5: 3496714,
          destLngE5: 13577267,
          travelMode: "driving" as const,
          distanceMeters: 3_100,
          durationSeconds: 540,
          source: "cache" as const,
          fetchedAt: "2026-01-01T00:00:00Z",
        },
      ]);
      const resolveRoute = vi.fn(async (query) => ({
        originLatE5: Math.round(query.originLat * 100_000),
        originLngE5: Math.round(query.originLng * 100_000),
        destLatE5: Math.round(query.destLat * 100_000),
        destLngE5: Math.round(query.destLng * 100_000),
        travelMode: query.travelMode,
        distanceMeters: 4_000,
        durationSeconds: 600,
        source: "mapkit" as const,
        fetchedAt: "2026-01-01T00:00:00Z",
      }));

      const test = createWorkflowScenario(
        { initialTrips: [trip] },
        {},
        {},
        {},
        { getCachedRoutes, resolveRoute },
      );

      const vault = new VaultState(test.services);
      await vault.load();

      // Batch hydrate A->B from SQLite cache
      await vault.hydrateCachedRoutes([
        {
          originLat: locA.latitude,
          originLng: locA.longitude,
          destLat: locB.latitude,
          destLng: locB.longitude,
          travelMode: "driving",
        },
      ]);
      expect(getCachedRoutes).toHaveBeenCalledTimes(1);
      expect(vault.getRouteEstimate(locA, locB, "driving")?.distanceMeters).toBe(3_100);

      // Queue Canvas anchor A->C with 200ms debounce, then switch anchor to B->C before debounce fires
      vault.replaceCanvasRouteQueue(
        [
          {
            originLat: locA.latitude,
            originLng: locA.longitude,
            destLat: locC.latitude,
            destLng: locC.longitude,
            travelMode: "driving",
          },
        ],
        { debounceMs: 200 },
      );
      vault.replaceCanvasRouteQueue(
        [
          {
            originLat: locB.latitude,
            originLng: locB.longitude,
            destLat: locC.latitude,
            destLng: locC.longitude,
            travelMode: "driving",
          },
        ],
        { debounceMs: 200 },
      );

      await vi.advanceTimersByTimeAsync(250);
      expect(resolveRoute).toHaveBeenCalledTimes(1);
      expect(resolveRoute).toHaveBeenCalledWith(
        expect.objectContaining({ originLat: locB.latitude, destLat: locC.latitude }),
      );

      // Queue another Canvas pair and clear before debounce fires -> 0 additional resolveRoute calls
      vault.replaceCanvasRouteQueue(
        [
          {
            originLat: locC.latitude,
            originLng: locC.longitude,
            destLat: locA.latitude,
            destLng: locA.longitude,
            travelMode: "driving",
          },
        ],
        { debounceMs: 200 },
      );
      vault.clearCanvasRouteQueue();
      await vi.advanceTimersByTimeAsync(250);
      expect(resolveRoute).toHaveBeenCalledTimes(1);

      vault.dispose();
    } finally {
      vi.useRealTimers();
    }
  });

  it("hydrates cached route polylines and lazily upgrades legacy polyline-less Driving/Walking legs", async () => {
    const locA = { name: "Kyoto Station", address: null, latitude: 34.98585, longitude: 135.75877 };
    const locB = { name: "Fushimi Inari", address: null, latitude: 34.96714, longitude: 135.77267 };
    const locC = { name: "Kiyomizu-dera", address: null, latitude: 34.99486, longitude: 135.78505 };
    const locD = { name: "Arashiyama", address: null, latitude: 35.01164, longitude: 135.67676 };
    const locE = { name: "Kinkaku-ji", address: null, latitude: 35.03937, longitude: 135.72924 };

    const trip = makeTrip({ defaultTravelMode: "driving", distanceUnit: "km" });
    const days = makeScheduleDays(trip);
    const secId = days[0].sections[0].id;
    days[0].sections[0].entries = [
      { id: "e1", sectionId: secId, cardId: null, title: "Station", notes: null, location: locA, sortOrder: 0 },
      { id: "e2", sectionId: secId, cardId: null, title: "Inari", notes: null, location: locB, sortOrder: 1 },
      { id: "e3", sectionId: secId, cardId: null, title: "Kiyomizu", notes: null, location: locC, travelModeOverride: "walking", sortOrder: 2 },
      { id: "e4", sectionId: secId, cardId: null, title: "Arashiyama", notes: null, location: locD, travelModeOverride: "transit", sortOrder: 3 },
      { id: "e5", sectionId: secId, cardId: null, title: "Kinkaku-ji", notes: null, location: locE, sortOrder: 4 },
    ];

    const cachedPolylineAB: Array<[number, number]> = [
      [locA.latitude, locA.longitude],
      [34.9765, 135.7657],
      [locB.latitude, locB.longitude],
    ];
    const upgradedPolylineBC: Array<[number, number]> = [
      [locB.latitude, locB.longitude],
      [34.981, 135.779],
      [locC.latitude, locC.longitude],
    ];

    const getCachedRoutes = vi.fn(async () => [
      {
        originLatE5: 3498585,
        originLngE5: 13575877,
        destLatE5: 3496714,
        destLngE5: 13577267,
        travelMode: "driving" as const,
        distanceMeters: 3_100,
        durationSeconds: 540,
        source: "cache" as const,
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: cachedPolylineAB,
      },
      {
        originLatE5: 3496714,
        originLngE5: 13577267,
        destLatE5: 3499486,
        destLngE5: 13578505,
        travelMode: "walking" as const,
        distanceMeters: 4_200,
        durationSeconds: 3_100,
        source: "cache" as const,
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: null,
      },
      {
        originLatE5: 3499486,
        originLngE5: 13578505,
        destLatE5: 3501164,
        destLngE5: 13567676,
        travelMode: "transit" as const,
        distanceMeters: 10_500,
        durationSeconds: 2_100,
        source: "cache" as const,
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: null,
      },
      {
        originLatE5: 3501164,
        originLngE5: 13567676,
        destLatE5: 3503937,
        destLngE5: 13572924,
        travelMode: "driving" as const,
        distanceMeters: 6_400,
        durationSeconds: 960,
        source: "cache" as const,
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: null,
      },
    ]);

    const resolveRoute = vi.fn(async (query) => {
      // B->C walking upgrades with a polyline
      if (query.travelMode === "walking") {
        return {
          originLatE5: 3496714,
          originLngE5: 13577267,
          destLatE5: 3499486,
          destLngE5: 13578505,
          travelMode: "walking" as const,
          distanceMeters: 4_250,
          durationSeconds: 3_120,
          source: "mapkit" as const,
          fetchedAt: "2026-01-02T00:00:00Z",
          polyline: upgradedPolylineBC,
        };
      }
      // D->E driving fails offline and returns the cached metrics without a polyline
      return {
        originLatE5: 3501164,
        originLngE5: 13567676,
        destLatE5: 3503937,
        destLngE5: 13572924,
        travelMode: "driving" as const,
        distanceMeters: 6_400,
        durationSeconds: 960,
        source: "cache" as const,
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: null,
      };
    });

    const test = createWorkflowScenario(
      { initialTrips: [trip], scheduleDays: { "trip-1": days } },
      {},
      {},
      {},
      { getCachedRoutes, resolveRoute },
    );

    const vault = new VaultState(test.services);
    await vault.load();
    await Promise.resolve();
    await Promise.resolve();

    // All 4 legs were hydrated from SQLite cache on load -> 0 resolveRoute calls initially
    expect(resolveRoute).toHaveBeenCalledTimes(0);
    expect(vault.getRouteEstimate(locA, locB, "driving")?.polyline).toEqual(cachedPolylineAB);
    expect(vault.getRouteEstimate(locB, locC, "walking")?.polyline).toBeNull();

    // Now request Day 1 polylines: A->B already has polyline, C->D is transit (skipped),
    // B->C (walking) and D->E (driving) are queued with includePolyline: true
    await vault.hydrateDayRoutePolylines(days[0].id);
    await Promise.resolve();
    await Promise.resolve();

    expect(resolveRoute).toHaveBeenCalledTimes(2);
    expect(resolveRoute).toHaveBeenCalledWith(
      expect.objectContaining({
        originLat: locB.latitude,
        destLat: locC.latitude,
        travelMode: "walking",
        includePolyline: true,
      }),
    );
    expect(resolveRoute).toHaveBeenCalledWith(
      expect.objectContaining({
        originLat: locD.latitude,
        destLat: locE.latitude,
        travelMode: "driving",
        includePolyline: true,
      }),
    );

    // B->C now has its upgraded polyline; D->E kept its cached metrics; A->B kept its polyline
    expect(vault.getRouteEstimate(locA, locB, "driving")?.polyline).toEqual(cachedPolylineAB);
    expect(vault.getRouteEstimate(locB, locC, "walking")?.polyline).toEqual(upgradedPolylineBC);
    expect(vault.getRouteEstimate(locC, locD, "transit")?.polyline).toBeNull();
    expect(vault.getRouteEstimate(locD, locE, "driving")?.distanceMeters).toBe(6_400);
    expect(vault.getRouteEstimate(locD, locE, "driving")?.polyline).toBeNull();

    // Calling hydrateDayRoutePolylines again does NOT spin-retry D->E
    await vault.hydrateDayRoutePolylines(days[0].id);
    await Promise.resolve();
    expect(resolveRoute).toHaveBeenCalledTimes(2);

    vault.dispose();
  });

  it("re-enqueues a polyline upgrade after an in-flight non-polyline fetch completes", async () => {
    const locA = { name: "Kyoto Station", address: null, latitude: 34.98585, longitude: 135.75877 };
    const locB = { name: "Fushimi Inari", address: null, latitude: 34.96714, longitude: 135.77267 };
    const polylineAB: Array<[number, number]> = [
      [locA.latitude, locA.longitude],
      [34.9765, 135.7657],
      [locB.latitude, locB.longitude],
    ];

    const trip = makeTrip({ defaultTravelMode: "driving", distanceUnit: "km" });
    const days = makeScheduleDays(trip);
    const secId = days[0].sections[0].id;
    days[0].sections[0].entries = [
      { id: "e1", sectionId: secId, cardId: null, title: "Station", notes: null, location: locA, sortOrder: 0 },
      { id: "e2", sectionId: secId, cardId: null, title: "Inari", notes: null, location: locB, sortOrder: 1 },
    ];

    let releaseFirstFetch!: () => void;
    const resolveRoute = vi.fn(async (query) => {
      if (!query.includePolyline) {
        await new Promise<void>((resolve) => {
          releaseFirstFetch = resolve;
        });
        return {
          originLatE5: 3498585,
          originLngE5: 13575877,
          destLatE5: 3496714,
          destLngE5: 13577267,
          travelMode: "driving" as const,
          distanceMeters: 3_100,
          durationSeconds: 540,
          source: "mapkit" as const,
          fetchedAt: "2026-01-01T00:00:00Z",
          polyline: null,
        };
      }
      return {
        originLatE5: 3498585,
        originLngE5: 13575877,
        destLatE5: 3496714,
        destLngE5: 13577267,
        travelMode: "driving" as const,
        distanceMeters: 3_100,
        durationSeconds: 540,
        source: "mapkit" as const,
        fetchedAt: "2026-01-02T00:00:00Z",
        polyline: polylineAB,
      };
    });

    const test = createWorkflowScenario(
      { initialTrips: [trip], scheduleDays: { "trip-1": days } },
      {},
      {},
      {},
      { getCachedRoutes: async () => [], resolveRoute },
    );

    const vault = new VaultState(test.services);
    await vault.load();
    await Promise.resolve();
    await Promise.resolve();

    // Non-polyline Schedule fetch from hydrateTripRoutes is now in-flight
    expect(resolveRoute).toHaveBeenCalledTimes(1);
    expect(vault.isRouteResolving(locA, locB, "driving")).toBe(true);

    // User opens Map while the non-polyline fetch is still in-flight
    await vault.hydrateDayRoutePolylines(days[0].id);
    expect(resolveRoute).toHaveBeenCalledTimes(1);

    // Complete the first (non-polyline) fetch -> pending polyline upgrade must auto-dispatch
    releaseFirstFetch();
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(resolveRoute).toHaveBeenCalledTimes(2);
    expect(resolveRoute).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({
        originLat: locA.latitude,
        destLat: locB.latitude,
        travelMode: "driving",
        includePolyline: true,
      }),
    );
    expect(vault.getRouteEstimate(locA, locB, "driving")?.polyline).toEqual(polylineAB);

    vault.dispose();
  });

  it("initializes MapSessionState route defaults and hydrates polylines across days via hydrateAllDayRoutePolylines", async () => {
    const trip = makeTrip({ id: "trip-1", dayCount: 2, defaultTravelMode: "driving" });
    const days = makeScheduleDays(trip);
    const locA = { name: "A", address: null, latitude: 34.9858, longitude: 135.7588 };
    const locB = { name: "B", address: null, latitude: 34.9671, longitude: 135.7727 };
    const locC = { name: "C", address: null, latitude: 35.0116, longitude: 135.7681 };
    days[0].sections[0].entries = [
      { id: "e1", sectionId: days[0].sections[0].id, cardId: null, title: "A", notes: null, location: locA, sortOrder: 0, linkedCard: null },
      { id: "e2", sectionId: days[0].sections[0].id, cardId: null, title: "B", notes: null, location: locB, sortOrder: 1, linkedCard: null },
    ];
    days[1].sections[0].entries = [
      { id: "e3", sectionId: days[1].sections[0].id, cardId: null, title: "B", notes: null, location: locB, sortOrder: 0, linkedCard: null },
      { id: "e4", sectionId: days[1].sections[0].id, cardId: null, title: "C", notes: null, location: locC, sortOrder: 1, linkedCard: null },
    ];

    const resolveRoute = vi.fn(async (query: { originLat: number; originLng: number; destLat: number; destLng: number; travelMode: "driving" | "transit" | "walking"; includePolyline?: boolean }) => ({
      originLatE5: Math.round(query.originLat * 100_000),
      originLngE5: Math.round(query.originLng * 100_000),
      destLatE5: Math.round(query.destLat * 100_000),
      destLngE5: Math.round(query.destLng * 100_000),
      travelMode: query.travelMode,
      distanceMeters: 2500,
      durationSeconds: 480,
      source: "mapkit" as const,
      fetchedAt: "2026-01-02T00:00:00Z",
      polyline: query.includePolyline
        ? [
            [query.originLat, query.originLng] as [number, number],
            [(query.originLat + query.destLat) / 2, (query.originLng + query.destLng) / 2] as [number, number],
            [query.destLat, query.destLng] as [number, number],
          ]
        : null,
    }));

    const test = createWorkflowScenario(
      { initialTrips: [trip], scheduleDays: { "trip-1": days } },
      {},
      {},
      {},
      { getCachedRoutes: async () => [], resolveRoute },
    );

    const vault = new VaultState(test.services);
    await vault.load();

    const defaults = vault.getMapSession("trip-1");
    expect(defaults.routesEnabledInAll).toBe(false);
    expect(defaults.routesEnabledInDay).toBe(true);
    expect(defaults.focusedLegId).toBeNull();

    await vault.hydrateAllDayRoutePolylines();
    await new Promise((resolve) => setTimeout(resolve, 10));

    expect(vault.getRouteEstimate(locA, locB, "driving")?.polyline).toHaveLength(3);
    expect(vault.getRouteEstimate(locB, locC, "driving")?.polyline).toHaveLength(3);

    vault.dispose();
  });
});
