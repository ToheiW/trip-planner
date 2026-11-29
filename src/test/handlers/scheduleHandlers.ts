import type { ScheduleEntry, Section } from "../../lib/domain/types";
import type { VaultHandlers } from "../stubServices";
import { findDay, findEntry, findSection, nextId, scenarioMissing, type ScenarioData } from "../scenarioData";

function scheduleDays(data: ScenarioData, tripId: string) {
  const cards = new Map(data.cards.map((card) => [card.id, card]));
  return structuredClone((data.daysByTrip.get(tripId) ?? scenarioMissing("Trip", tripId)).map((day) => ({
    ...day,
    sections: day.sections.map((section) => ({
      ...section,
      entries: section.entries.map((entry) => ({
        ...entry, linkedCard: entry.cardId ? cards.get(entry.cardId) ?? null : null,
      })),
    })),
  })));
}

export function scheduleHandlers(data: ScenarioData): VaultHandlers {
  return {
    getTripScheduleDays: async (tripId) => scheduleDays(data, tripId),
    reorderDays: async (tripId, dayIds) => {
      const days = data.daysByTrip.get(tripId) ?? scenarioMissing("Trip", tripId);
      data.daysByTrip.set(tripId, dayIds.map((id, sortOrder) => {
        const day = days.find((candidate) => candidate.id === id) ?? scenarioMissing("Day", id);
        day.sortOrder = sortOrder;
        return day;
      }));
    },
    createSection: async (dayId, name) => {
      const day = findDay(data, dayId) ?? scenarioMissing("Day", dayId);
      const section: Section = {
        id: nextId(data, "sec"), dayId, name: name.trim(), isDefaultAllDay: false,
        sortOrder: day.sections.length, entries: [],
      };
      day.sections.push(section);
      return structuredClone(section);
    },
    renameSection: async (sectionId, name) => {
      const { section } = findSection(data, sectionId) ?? scenarioMissing("Section", sectionId);
      section.name = name.trim();
      return structuredClone(section);
    },
    reorderSections: async (dayId, sectionIds) => {
      const day = findDay(data, dayId) ?? scenarioMissing("Day", dayId);
      day.sections = sectionIds.map((id, sortOrder) => {
        const section = day.sections.find((candidate) => candidate.id === id) ?? scenarioMissing("Section", id);
        section.sortOrder = sortOrder;
        return section;
      });
    },
    deleteSection: async (sectionId) => {
      const { day, section } = findSection(data, sectionId) ?? scenarioMissing("Section", sectionId);
      const target = day.sections.find((candidate) => candidate.isDefaultAllDay) ?? day.sections[0];
      target.entries.push(...section.entries.map((entry, offset) => ({
        ...entry, sectionId: target.id, sortOrder: target.entries.length + offset,
      })));
      day.sections = day.sections.filter((candidate) => candidate.id !== sectionId);
      day.sections.forEach((candidate, index) => { candidate.sortOrder = index; });
    },
    createStandaloneEntry: async (input) => {
      const { section } = findSection(data, input.sectionId) ?? scenarioMissing("Section", input.sectionId);
      const entry: ScheduleEntry = {
        id: nextId(data, "entry"), sectionId: input.sectionId, cardId: null,
        title: input.title.trim(), notes: input.notes?.trim() || null,
        sortOrder: section.entries.length, linkedCard: null,
      };
      section.entries.push(entry);
      return structuredClone(entry);
    },
    createLinkedEntry: async (input) => {
      const { section } = findSection(data, input.sectionId) ?? scenarioMissing("Section", input.sectionId);
      const card = data.cards.find((candidate) => candidate.id === input.cardId) ?? scenarioMissing("Card", input.cardId);
      const entry: ScheduleEntry = {
        id: nextId(data, "entry"), sectionId: input.sectionId, cardId: input.cardId,
        title: null, notes: input.notes?.trim() || null,
        sortOrder: section.entries.length, linkedCard: { ...card },
      };
      section.entries.push(entry);
      return structuredClone(entry);
    },
    updateScheduleEntry: async (input) => {
      const { entry } = findEntry(data, input.id) ?? scenarioMissing("Entry", input.id);
      entry.notes = input.notes?.trim() || null;
      if (!entry.cardId) entry.title = input.title?.trim() || null;
      return structuredClone(entry);
    },
    deleteScheduleEntry: async (entryId) => {
      const found = findEntry(data, entryId) ?? scenarioMissing("Entry", entryId);
      found.section.entries.splice(found.entryIndex, 1);
      found.section.entries.forEach((entry, index) => { entry.sortOrder = index; });
    },
    moveScheduleEntry: async (input) => {
      const found = findEntry(data, input.entryId) ?? scenarioMissing("Entry", input.entryId);
      const target = findSection(data, input.targetSectionId)?.section ?? scenarioMissing("Section", input.targetSectionId);
      found.section.entries.splice(found.entryIndex, 1);
      found.section.entries.forEach((entry, index) => { entry.sortOrder = index; });
      const targetIndex = Math.min(input.targetIndex ?? target.entries.length, target.entries.length);
      found.entry.sectionId = target.id;
      target.entries.splice(targetIndex, 0, found.entry);
      target.entries.forEach((entry, index) => { entry.sortOrder = index; });
    },
  };
}

export { scheduleDays as readScheduleDays };
