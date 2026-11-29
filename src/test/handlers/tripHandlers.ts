import type { Trip } from "../../lib/domain/types";
import type { VaultHandlers } from "../stubServices";
import { makeDay, nextId, scenarioMissing, type ScenarioData } from "../scenarioData";

export function tripHandlers(data: ScenarioData): VaultHandlers {
  return {
    getVaultPath: async () => data.vaultPath,
    listTrips: async () => structuredClone(data.trips),
    createTrip: async (input) => {
      const dayCount = input.dayCount ?? 3;
      const now = new Date().toISOString();
      const trip: Trip = {
        id: nextId(data, "trip"), title: input.title.trim(), startDate: input.startDate?.trim() || null,
        cameraX: 0, cameraY: 0, cameraZoom: 1, cameraInitialized: false,
        dayCount, createdAt: now, updatedAt: now,
      };
      data.trips.unshift(trip);
      data.daysByTrip.set(trip.id, Array.from({ length: dayCount }, (_, index) => makeDay(data, trip.id, index)));
      return { ...trip };
    },
    updateTrip: async (input) => {
      const index = data.trips.findIndex((trip) => trip.id === input.id);
      if (index === -1) scenarioMissing("Trip", input.id);
      const existing = data.trips[index];
      const targetDays = input.dayCount ?? existing.dayCount;
      const days = data.daysByTrip.get(existing.id) ?? [];
      if (targetDays > days.length) {
        for (let dayIndex = days.length; dayIndex < targetDays; dayIndex += 1) days.push(makeDay(data, existing.id, dayIndex));
      } else if (targetDays < days.length) {
        const removedEntries = days.slice(targetDays).flatMap((day) =>
          [...day.sections].sort((a, b) => a.sortOrder - b.sortOrder).flatMap((section) =>
            [...section.entries].sort((a, b) => a.sortOrder - b.sortOrder)));
        if (input.trimMode === "move_to_last_day_all_day" && removedEntries.length) {
          const lastDay = days[targetDays - 1];
          const target = lastDay.sections.find((section) => section.isDefaultAllDay) ?? lastDay.sections[0];
          target.entries.push(...removedEntries.map((entry, offset) => ({
            ...entry, sectionId: target.id, sortOrder: target.entries.length + offset,
          })));
        }
        days.splice(targetDays);
      }
      const updated: Trip = {
        ...existing, title: input.title.trim(), startDate: input.startDate?.trim() || null,
        dayCount: targetDays, updatedAt: new Date().toISOString(),
      };
      data.trips[index] = updated;
      return { ...updated };
    },
    deleteTrip: async (tripId) => {
      data.trips = data.trips.filter((trip) => trip.id !== tripId);
      data.daysByTrip.delete(tripId);
      data.cards = data.cards.filter((card) => card.tripId !== tripId);
      data.groups = data.groups.filter((group) => group.tripId !== tripId);
    },
    updateTripCamera: async (input) => {
      const index = data.trips.findIndex((trip) => trip.id === input.tripId);
      if (index === -1) scenarioMissing("Trip", input.tripId);
      const updated = {
        ...data.trips[index], cameraX: input.cameraX, cameraY: input.cameraY,
        cameraZoom: input.cameraZoom, cameraInitialized: true, updatedAt: new Date().toISOString(),
      };
      data.trips[index] = updated;
      return { ...updated };
    },
  };
}
