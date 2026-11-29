import type { PlatformAdapter } from "./adapter";
import type {
  Card,
  CreateCardInput,
  CreateTripInput,
  ScheduleDay,
  Trip,
  UpdateCardInput,
  UpdateCardPositionInput,
  UpdateTripCameraInput,
  UpdateTripInput,
} from "../domain/types";

export class InMemoryPlatformAdapter implements PlatformAdapter {
  private vaultPath: string;
  private trips: Trip[] = [];
  private daysByTrip = new Map<string, ScheduleDay[]>();
  private cards: Card[] = [];
  private clipboardText: string | null = null;
  public openedUrls: string[] = [];
  private nextId = 1;

  constructor(options?: {
    vaultPath?: string;
    initialTrips?: Trip[];
    initialCards?: Card[];
    clipboardText?: string | null;
  }) {
    this.vaultPath = options?.vaultPath ?? "/Users/traveler/TripVault";
    this.clipboardText = options?.clipboardText ?? null;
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
    if (options?.initialCards) {
      for (const card of options.initialCards) {
        this.cards.push({ ...card });
      }
    }
  }

  setClipboardText(text: string | null): void {
    this.clipboardText = text;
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
      cameraInitialized: false,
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
    this.cards = this.cards.filter((c) => c.tripId !== tripId);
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

  async updateTripCamera(input: UpdateTripCameraInput): Promise<Trip> {
    const idx = this.trips.findIndex((t) => t.id === input.tripId);
    if (idx === -1) {
      throw new Error(`Trip ${input.tripId} not found`);
    }
    const updated: Trip = {
      ...this.trips[idx],
      cameraX: input.cameraX,
      cameraY: input.cameraY,
      cameraZoom: input.cameraZoom,
      cameraInitialized: true,
      updatedAt: new Date().toISOString(),
    };
    this.trips[idx] = updated;
    return { ...updated };
  }

  async listCards(tripId: string): Promise<Card[]> {
    if (!this.trips.some((t) => t.id === tripId)) {
      throw new Error(`Trip ${tripId} not found`);
    }
    return this.cards.filter((c) => c.tripId === tripId).map((c) => ({ ...c }));
  }

  async createCard(input: CreateCardInput): Promise<Card> {
    if (!this.trips.some((t) => t.id === input.tripId)) {
      throw new Error(`Trip ${input.tripId} not found`);
    }
    const now = new Date().toISOString();
    const normalize = (v?: string | null) => {
      const trimmed = v?.trim();
      return trimmed ? trimmed : null;
    };
    const card: Card = {
      id: this.genId("card"),
      tripId: input.tripId,
      groupId: null,
      sortOrder: 0,
      title: normalize(input.title),
      notes: normalize(input.notes),
      sourceUrl: normalize(input.sourceUrl),
      imagePath: null,
      imageFit: "fill",
      posX: input.posX,
      posY: input.posY,
      width: 240,
      imageHeight: 160,
      createdAt: now,
      updatedAt: now,
    };
    this.cards.push(card);
    return { ...card };
  }

  async updateCard(input: UpdateCardInput): Promise<Card> {
    const idx = this.cards.findIndex((c) => c.id === input.id);
    if (idx === -1) {
      throw new Error(`Card ${input.id} not found`);
    }
    const normalize = (v: string | null) => {
      const trimmed = v?.trim();
      return trimmed ? trimmed : null;
    };
    const updated: Card = {
      ...this.cards[idx],
      title: normalize(input.title),
      notes: normalize(input.notes),
      sourceUrl: normalize(input.sourceUrl),
      updatedAt: new Date().toISOString(),
    };
    this.cards[idx] = updated;
    return { ...updated };
  }

  async updateCardPosition(input: UpdateCardPositionInput): Promise<Card> {
    const idx = this.cards.findIndex((c) => c.id === input.id);
    if (idx === -1) {
      throw new Error(`Card ${input.id} not found`);
    }
    const updated: Card = {
      ...this.cards[idx],
      posX: input.posX,
      posY: input.posY,
      updatedAt: new Date().toISOString(),
    };
    this.cards[idx] = updated;
    return { ...updated };
  }

  async deleteCard(cardId: string): Promise<void> {
    const idx = this.cards.findIndex((c) => c.id === cardId);
    if (idx === -1) {
      throw new Error(`Card ${cardId} not found`);
    }
    this.cards.splice(idx, 1);
  }

  async openExternalUrl(url: string): Promise<void> {
    this.openedUrls.push(url);
  }

  async readClipboardText(): Promise<string | null> {
    return this.clipboardText;
  }
}
