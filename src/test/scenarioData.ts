import type { Card, Group, ScheduleDay, ScheduleEntry, Section, Trip } from "../lib/domain/types";

export interface ScenarioSeed {
  vaultPath?: string;
  initialTrips?: Trip[];
  initialCards?: Card[];
  initialGroups?: Group[];
  clipboardText?: string | null;
  clipboardImage?: { bytes: number[]; extension: string } | null;
  pickedImageFiles?: string[];
}

export interface ScenarioData {
  vaultPath: string;
  trips: Trip[];
  daysByTrip: Map<string, ScheduleDay[]>;
  cards: Card[];
  groups: Group[];
  clipboardText: string | null;
  clipboardImage: { bytes: number[]; extension: string } | null;
  pickedImageFiles: string[];
  storedAssets: Map<string, number[]>;
  nextId: number;
}

export function nextId(data: ScenarioData, prefix: string): string {
  return `${prefix}-${data.nextId++}`;
}

export function makeDay(data: ScenarioData, tripId: string, sortOrder: number): ScheduleDay {
  const id = nextId(data, "day");
  return {
    id, tripId, sortOrder,
    sections: [{
      id: nextId(data, "sec"), dayId: id, name: "All-Day", isDefaultAllDay: true,
      sortOrder: 0, entries: [],
    }],
  };
}

export function createScenarioData(seed: ScenarioSeed = {}): ScenarioData {
  const data: ScenarioData = {
    vaultPath: seed.vaultPath ?? "/Users/traveler/TripVault",
    trips: structuredClone(seed.initialTrips ?? []),
    daysByTrip: new Map(),
    cards: structuredClone(seed.initialCards ?? []),
    groups: structuredClone(seed.initialGroups ?? []),
    clipboardText: seed.clipboardText ?? null,
    clipboardImage: seed.clipboardImage ?? null,
    pickedImageFiles: [...(seed.pickedImageFiles ?? [])],
    storedAssets: new Map(),
    nextId: 1,
  };
  for (const trip of data.trips) {
    data.daysByTrip.set(trip.id, Array.from({ length: trip.dayCount }, (_, index) => makeDay(data, trip.id, index)));
  }
  for (const card of data.cards) if (card.imagePath) data.storedAssets.set(card.imagePath, [1, 2, 3]);
  return data;
}

export function findDay(data: ScenarioData, dayId: string): ScheduleDay | undefined {
  for (const days of data.daysByTrip.values()) {
    const day = days.find((candidate) => candidate.id === dayId);
    if (day) return day;
  }
}

export function findSection(data: ScenarioData, sectionId: string): { day: ScheduleDay; section: Section } | undefined {
  for (const days of data.daysByTrip.values()) for (const day of days) {
    const section = day.sections.find((candidate) => candidate.id === sectionId);
    if (section) return { day, section };
  }
}

export function findEntry(data: ScenarioData, entryId: string): { section: Section; entryIndex: number; entry: ScheduleEntry } | undefined {
  for (const days of data.daysByTrip.values()) for (const day of days) for (const section of day.sections) {
    const entryIndex = section.entries.findIndex((candidate) => candidate.id === entryId);
    if (entryIndex !== -1) return { section, entryIndex, entry: section.entries[entryIndex] };
  }
}

export function scenarioMissing(kind: string, id: string): never {
  throw new Error(`Scenario is missing ${kind} ${id}`);
}
