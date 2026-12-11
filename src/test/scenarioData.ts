import type { Card, Category, Group, ScheduleDay, Trip, TripSnapshot } from "../lib/domain/types";

export interface ScenarioSeed {
  vaultPath?: string;
  initialTrips?: Trip[];
  initialCards?: Card[];
  initialGroups?: Group[];
  initialCategories?: Category[];
  scheduleDays?: Record<string, ScheduleDay[]>;
  clipboardText?: string | null;
  clipboardImage?: { bytes: number[]; extension: string } | null;
  pickedImageFiles?: string[];
}

export function scheduleFixture(trip: Trip): ScheduleDay[] {
  return Array.from({ length: trip.dayCount }, (_, sortOrder) => {
    const dayId = `${trip.id}-day-${sortOrder + 1}`;
    return {
      id: dayId,
      tripId: trip.id,
      sortOrder,
      sections: [{
        id: `${dayId}-all-day`, dayId, name: "All-Day", isDefaultAllDay: true,
        sortOrder: 0, entries: [],
      }],
    };
  });
}

export function snapshotFixtures(seed: ScenarioSeed) {
  const trips = structuredClone(seed.initialTrips ?? []);
  return {
    trips,
    snapshots: Object.fromEntries(trips.map((trip) => [trip.id, {
      cards: structuredClone((seed.initialCards ?? []).filter((card) => card.tripId === trip.id)),
      groups: structuredClone((seed.initialGroups ?? []).filter((group) => group.tripId === trip.id)),
      categories: structuredClone((seed.initialCategories ?? []).filter((category) => category.tripId === trip.id)),
      scheduleDays: structuredClone(seed.scheduleDays?.[trip.id] ?? scheduleFixture(trip)),
    }])) as Record<string, TripSnapshot>,
  };
}
