import { describe, expect, it, vi } from "vitest";
import type { Card, Trip, TripSnapshot } from "../domain/types";
import { InMemoryPlatformAdapter } from "../platform/inMemoryAdapter";
import { VaultState } from "./VaultState.svelte";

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

describe("VaultState", () => {
  it("loads one coherent active Trip and refreshes linked Schedule Entries after a Card edit", async () => {
    const adapter = new InMemoryPlatformAdapter({
      initialTrips: [makeTrip()],
      initialCards: [makeCard()],
    });
    const firstDay = (await adapter.getTripScheduleDays("trip-1"))[0];
    await adapter.createLinkedEntry({
      sectionId: firstDay.sections[0].id,
      cardId: "card-1",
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
    class RejectingAdapter extends InMemoryPlatformAdapter {
      override async updateCardPosition(): Promise<Card> {
        throw new Error("disk full");
      }
    }
    const adapter = new RejectingAdapter({
      initialTrips: [makeTrip()],
      initialCards: [makeCard({ posX: 10, posY: 20 })],
    });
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
    const adapter = new InMemoryPlatformAdapter({
      initialTrips: [makeTrip()],
      initialCards: [makeCard()],
    });
    const days = await adapter.getTripScheduleDays("trip-1");
    await adapter.createLinkedEntry({ sectionId: days[1].sections[0].id, cardId: "card-1" });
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
    const vault = new VaultState(new InMemoryPlatformAdapter());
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
    class ControlledAdapter extends InMemoryPlatformAdapter {
      holdTripTwo = false;
      override async getTripSnapshot(tripId: string): Promise<TripSnapshot> {
        if (this.holdTripTwo && tripId === "trip-2") {
          return new Promise<TripSnapshot>((resolve) => { releaseTripTwo = resolve; });
        }
        return super.getTripSnapshot(tripId);
      }
    }
    const adapter = new ControlledAdapter({
      initialTrips: [makeTrip(), makeTrip({ id: "trip-2", title: "Kyoto" })],
      initialCards: [
        makeCard(),
        makeCard({ id: "card-2", tripId: "trip-2", title: "Gion" }),
      ],
    });
    const vault = new VaultState(adapter);
    await vault.load();
    adapter.holdTripTwo = true;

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
    class CountingAdapter extends InMemoryPlatformAdapter {
      scheduleLoads = 0;
      override async getTripScheduleDays(tripId: string) {
        this.scheduleLoads += 1;
        return super.getTripScheduleDays(tripId);
      }
    }
    const adapter = new CountingAdapter({
      initialTrips: [makeTrip()],
      initialCards: [makeCard(), makeCard({ id: "card-2", title: "Loose idea" })],
      clipboardImage: { bytes: [1, 2, 3], extension: "png" },
      pickedImageFiles: ["/tmp/replacement.webp"],
    });
    const firstDay = (await adapter.getTripScheduleDays("trip-1"))[0];
    await adapter.createLinkedEntry({ sectionId: firstDay.sections[0].id, cardId: "card-1" });
    const vault = new VaultState(adapter);
    await vault.load();
    adapter.scheduleLoads = 0;

    await vault.pasteFromClipboard("card-1", { x: 0, y: 0 });
    await vault.pickAndAttachImage("card-1");
    await vault.updateCardImageFit({ id: "card-1", imageFit: "fit" });
    expect(adapter.scheduleLoads).toBe(3);

    await vault.updateCard({ id: "card-2", title: "Loose idea edited", notes: null, sourceUrl: null });
    expect(adapter.scheduleLoads).toBe(3);
  });

  it("keeps ordered Group children indexed and rolls failed Group previews back", async () => {
    class RejectingMoveAdapter extends InMemoryPlatformAdapter {
      override async moveGroup(): Promise<never> { throw new Error("move failed"); }
    }
    const adapter = new RejectingMoveAdapter({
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
    const vault = new VaultState(adapter);
    await vault.load();
    expect(vault.childrenOfGroup("group-1").map((child) => child.kind)).toEqual(["card", "group"]);

    const preview = vault.beginGroupPreview("group-2");
    preview.preview({ parentGroupId: null, posX: 99 });
    await expect(preview.commit({ kind: "move", targetParentGroupId: null })).rejects.toThrow("move failed");
    expect(vault.groups.find((group) => group.id === "group-2")).toMatchObject({ parentGroupId: "group-1", posX: 0 });
  });

  it("follows through a confirmed trim and makes Schedule drag commits idempotent", async () => {
    const adapter = new InMemoryPlatformAdapter({
      initialTrips: [makeTrip()],
      initialCards: [makeCard()],
    });
    const days = await adapter.getTripScheduleDays("trip-1");
    await adapter.createLinkedEntry({ sectionId: days[1].sections[0].id, cardId: "card-1" });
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
});
