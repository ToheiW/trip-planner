import type { PlatformAdapter } from "./adapter";
import type {
  CreateTripInput,
  ScheduleDay,
  Trip,
  UpdateTripInput,
} from "../domain/types";

export class InMemoryPlatformAdapter implements PlatformAdapter {
  private vaultPath: string;
  private trips: Trip[] = [];
  private daysByTrip = new Map<string, ScheduleDay[]>();
  private nextId = 1;

  constructor(options?: { vaultPath?: string; initialTrips?: Trip[] }) {
    this.vaultPath = options?.vaultPath ?? "/Users/traveler/TripVault";
    if (options?.initialTrips) {
      for (const trip of options.initialTrips) {
        this.trips.push({ ...trip });
        this.daysByTrip.set(
          trip.id,
          Array.from({ length: trip.dayCount }, (_, idx) =>
            this.makeDay(trip.id, idx)
          )
        );
      }
    }
  }

  private genId(prefix: string): string {
    return `${prefix}-${this.nextId++}`;
  }

  private makeDay(tripId: string, sortOrder: number): ScheduleDay {
    const dayId = this.genId("day");
    return {
      id: dayId,
      tripId,
      sortOrder,
      sections: [
        {
          id: this.genId("sec"),
          dayId,
          name: "All-Day",
          isDefaultAllDay: true,
          sortOrder: 0,
        },
      ],
    };
  }

  async getVaultPath(): Promise<string> {
    return this.vaultPath;
  }

  async listTrips(): Promise<Trip[]> {
    return this.trips.map((t) => ({ ...t }));
  }

  async createTrip(input: CreateTripInput): Promise<Trip> {
    const title = input.title.trim();
    if (!title) {
      throw new Error("Trip title cannot be empty");
    }
    const dayCount = input.dayCount ?? 3;
    if (dayCount < 1) {
      throw new Error("Trip must have at least 1 day");
    }
    const now = new Date().toISOString();
    const id = this.genId("trip");
    const trip: Trip = {
      id,
      title,
      startDate: input.startDate?.trim() || null,
      cameraX: 0,
      cameraY: 0,
      cameraZoom: 1,
      dayCount,
      createdAt: now,
      updatedAt: now,
    };
    this.trips.unshift(trip);
    this.daysByTrip.set(
      id,
      Array.from({ length: dayCount }, (_, idx) => this.makeDay(id, idx))
    );
    return { ...trip };
  }

  async updateTrip(input: UpdateTripInput): Promise<Trip> {
    const idx = this.trips.findIndex((t) => t.id === input.id);
    if (idx === -1) {
      throw new Error(`Trip ${input.id} not found`);
    }
    const title = input.title.trim();
    if (!title) {
      throw new Error("Trip title cannot be empty");
    }
    const existing = this.trips[idx];
    const targetDays = input.dayCount ?? existing.dayCount;
    if (targetDays < 1) {
      throw new Error("Trip must have at least 1 day");
    }

    const days = this.daysByTrip.get(existing.id) ?? [];
    if (targetDays > days.length) {
      for (let i = days.length; i < targetDays; i++) {
        days.push(this.makeDay(existing.id, i));
      }
    } else if (targetDays < days.length) {
      days.splice(targetDays);
    }
    this.daysByTrip.set(existing.id, days);

    const updated: Trip = {
      ...existing,
      title,
      startDate: input.startDate?.trim() || null,
      dayCount: targetDays,
      updatedAt: new Date().toISOString(),
    };
    this.trips[idx] = updated;
    return { ...updated };
  }

  async deleteTrip(tripId: string): Promise<void> {
    const idx = this.trips.findIndex((t) => t.id === tripId);
    if (idx === -1) {
      throw new Error(`Trip ${tripId} not found`);
    }
    this.trips.splice(idx, 1);
    this.daysByTrip.delete(tripId);
  }

  async getTripScheduleDays(tripId: string): Promise<ScheduleDay[]> {
    const days = this.daysByTrip.get(tripId);
    if (!days) {
      throw new Error(`Trip ${tripId} not found`);
    }
    return days.map((d) => ({
      ...d,
      sections: d.sections.map((s) => ({ ...s })),
    }));
  }
}
