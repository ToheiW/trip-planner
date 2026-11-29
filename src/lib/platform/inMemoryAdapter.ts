import type { PlatformAdapter } from "./adapter";
import type {
  Card,
  CreateCardInput,
  CreateLinkedEntryInput,
  CreateStandaloneEntryInput,
  CreateTripInput,
  DeleteCardMode,
  MoveScheduleEntryInput,
  ScheduleDay,
  ScheduleEntry,
  Section,
  Trip,
  UpdateCardInput,
  UpdateCardPositionInput,
  UpdateScheduleEntryInput,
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
          entries: [],
        },
      ],
    };
  }

  private findDay(dayId: string): ScheduleDay | undefined {
    for (const days of this.daysByTrip.values()) {
      const found = days.find((d) => d.id === dayId);
      if (found) return found;
    }
    return undefined;
  }

  private findSectionWithDay(
    sectionId: string
  ): { day: ScheduleDay; section: Section } | undefined {
    for (const days of this.daysByTrip.values()) {
      for (const day of days) {
        const section = day.sections.find((s) => s.id === sectionId);
        if (section) return { day, section };
      }
    }
    return undefined;
  }

  private findEntryWithSection(
    entryId: string
  ): { section: Section; entryIndex: number; entry: ScheduleEntry } | undefined {
    for (const days of this.daysByTrip.values()) {
      for (const day of days) {
        for (const section of day.sections) {
          const entryIndex = section.entries.findIndex((e) => e.id === entryId);
          if (entryIndex !== -1) {
            return { section, entryIndex, entry: section.entries[entryIndex] };
          }
        }
      }
    }
    return undefined;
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
    const cardsById = new Map(this.cards.map((c) => [c.id, { ...c }]));
    return days.map((d) => ({
      ...d,
      sections: d.sections.map((s) => ({
        ...s,
        entries: s.entries.map((e) => ({
          ...e,
          linkedCard: e.cardId ? (cardsById.get(e.cardId) ?? null) : null,
        })),
      })),
    }));
  }

  async createSection(dayId: string, name: string): Promise<Section> {
    const trimmed = name.trim();
    if (!trimmed) {
      throw new Error("Section name cannot be empty");
    }
    const day = this.findDay(dayId);
    if (!day) {
      throw new Error(`Schedule day ${dayId} not found`);
    }
    if (day.sections.some((s) => s.name.toLowerCase() === trimmed.toLowerCase())) {
      throw new Error(`Section "${trimmed}" already exists on this day`);
    }
    const section: Section = {
      id: this.genId("sec"),
      dayId,
      name: trimmed,
      isDefaultAllDay: false,
      sortOrder: day.sections.length,
      entries: [],
    };
    day.sections.push(section);
    return { ...section, entries: [] };
  }

  async renameSection(sectionId: string, name: string): Promise<Section> {
    const trimmed = name.trim();
    if (!trimmed) {
      throw new Error("Section name cannot be empty");
    }
    const found = this.findSectionWithDay(sectionId);
    if (!found) {
      throw new Error(`Section ${sectionId} not found`);
    }
    if (found.section.isDefaultAllDay) {
      throw new Error("The default All-Day Section cannot be renamed");
    }
    if (
      found.day.sections.some(
        (s) => s.id !== sectionId && s.name.toLowerCase() === trimmed.toLowerCase()
      )
    ) {
      throw new Error(`Section "${trimmed}" already exists on this day`);
    }
    found.section.name = trimmed;
    return {
      ...found.section,
      entries: found.section.entries.map((e) => ({ ...e })),
    };
  }

  async reorderSections(dayId: string, sectionIds: string[]): Promise<void> {
    const day = this.findDay(dayId);
    if (!day) {
      throw new Error(`Schedule day ${dayId} not found`);
    }
    if (sectionIds.length !== day.sections.length) {
      throw new Error("Reorder list must include every Section on the day");
    }
    const allDay = day.sections.find((s) => s.isDefaultAllDay);
    if (!allDay || sectionIds[0] !== allDay.id) {
      throw new Error("All-Day Section must remain first");
    }
    const byId = new Map(day.sections.map((s) => [s.id, s]));
    const reordered: Section[] = [];
    for (let i = 0; i < sectionIds.length; i++) {
      const sec = byId.get(sectionIds[i]);
      if (!sec) {
        throw new Error("Invalid Section ID in reorder list");
      }
      sec.sortOrder = i;
      reordered.push(sec);
    }
    day.sections = reordered;
  }

  async deleteSection(sectionId: string): Promise<void> {
    const found = this.findSectionWithDay(sectionId);
    if (!found) {
      throw new Error(`Section ${sectionId} not found`);
    }
    if (found.section.isDefaultAllDay) {
      throw new Error("The default All-Day Section cannot be deleted");
    }
    const allDay = found.day.sections.find((s) => s.isDefaultAllDay)!;
    for (const entry of found.section.entries) {
      entry.sectionId = allDay.id;
      entry.sortOrder = allDay.entries.length;
      allDay.entries.push(entry);
    }
    found.day.sections = found.day.sections.filter((s) => s.id !== sectionId);
    found.day.sections.forEach((s, idx) => {
      s.sortOrder = idx;
    });
  }

  async createStandaloneEntry(
    input: CreateStandaloneEntryInput
  ): Promise<ScheduleEntry> {
    const title = input.title.trim();
    if (!title) {
      throw new Error("Schedule Entry title cannot be empty");
    }
    const found = this.findSectionWithDay(input.sectionId);
    if (!found) {
      throw new Error(`Section ${input.sectionId} not found`);
    }
    const notes = input.notes?.trim() || null;
    const entry: ScheduleEntry = {
      id: this.genId("entry"),
      sectionId: input.sectionId,
      cardId: null,
      title,
      notes,
      sortOrder: found.section.entries.length,
    };
    found.section.entries.push(entry);
    return { ...entry, linkedCard: null };
  }

  async createLinkedEntry(input: CreateLinkedEntryInput): Promise<ScheduleEntry> {
    const found = this.findSectionWithDay(input.sectionId);
    if (!found) {
      throw new Error(`Section ${input.sectionId} not found`);
    }
    const card = this.cards.find((c) => c.id === input.cardId);
    if (!card) {
      throw new Error(`Card ${input.cardId} not found`);
    }
    if (card.tripId !== found.day.tripId) {
      throw new Error("Cannot link a Card to a Section in a different Trip");
    }
    const notes = input.notes?.trim() || null;
    const entry: ScheduleEntry = {
      id: this.genId("entry"),
      sectionId: input.sectionId,
      cardId: input.cardId,
      title: null,
      notes,
      sortOrder: found.section.entries.length,
    };
    found.section.entries.push(entry);
    return { ...entry, linkedCard: { ...card } };
  }

  async updateScheduleEntry(
    input: UpdateScheduleEntryInput
  ): Promise<ScheduleEntry> {
    const found = this.findEntryWithSection(input.id);
    if (!found) {
      throw new Error(`Schedule Entry ${input.id} not found`);
    }
    const notes = input.notes?.trim() || null;
    if (found.entry.cardId) {
      found.entry.notes = notes;
      const card = this.cards.find((c) => c.id === found.entry.cardId) ?? null;
      return { ...found.entry, linkedCard: card ? { ...card } : null };
    }
    const title = (input.title ?? "").trim();
    if (!title) {
      throw new Error("Schedule Entry title cannot be empty");
    }
    found.entry.title = title;
    found.entry.notes = notes;
    return { ...found.entry, linkedCard: null };
  }

  async deleteScheduleEntry(entryId: string): Promise<void> {
    const found = this.findEntryWithSection(entryId);
    if (!found) {
      throw new Error(`Schedule Entry ${entryId} not found`);
    }
    found.section.entries.splice(found.entryIndex, 1);
    found.section.entries.forEach((e, idx) => {
      e.sortOrder = idx;
    });
  }

  async moveScheduleEntry(input: MoveScheduleEntryInput): Promise<void> {
    const found = this.findEntryWithSection(input.entryId);
    if (!found) {
      throw new Error(`Schedule Entry ${input.entryId} not found`);
    }
    const target = this.findSectionWithDay(input.targetSectionId);
    if (!target) {
      throw new Error(`Section ${input.targetSectionId} not found`);
    }
    const [entry] = found.section.entries.splice(found.entryIndex, 1);
    found.section.entries.forEach((e, idx) => {
      e.sortOrder = idx;
    });
    entry.sectionId = target.section.id;
    const insertAt = Math.max(
      0,
      Math.min(input.targetIndex, target.section.entries.length)
    );
    target.section.entries.splice(insertAt, 0, entry);
    target.section.entries.forEach((e, idx) => {
      e.sortOrder = idx;
    });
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

  async deleteCard(cardId: string, mode?: DeleteCardMode): Promise<void> {
    const idx = this.cards.findIndex((c) => c.id === cardId);
    if (idx === -1) {
      throw new Error(`Card ${cardId} not found`);
    }
    const card = this.cards[idx];
    const linkedEntries: { section: Section; entry: ScheduleEntry }[] = [];
    for (const days of this.daysByTrip.values()) {
      for (const day of days) {
        for (const section of day.sections) {
          for (const entry of section.entries) {
            if (entry.cardId === cardId) {
              linkedEntries.push({ section, entry });
            }
          }
        }
      }
    }

    if (linkedEntries.length > 0) {
      if (!mode) {
        throw new Error(
          "Card has linked Schedule Entries; specify delete_entries or detach_entries"
        );
      }
      if (mode === "delete_entries") {
        const affectedSections = new Set<Section>();
        for (const { section, entry } of linkedEntries) {
          section.entries = section.entries.filter((e) => e.id !== entry.id);
          affectedSections.add(section);
        }
        for (const section of affectedSections) {
          section.entries.forEach((e, i) => {
            e.sortOrder = i;
          });
        }
      } else {
        const resolvedTitle =
          card.title ?? card.sourceUrl ?? "Untitled Card";
        for (const { entry } of linkedEntries) {
          entry.cardId = null;
          entry.title = resolvedTitle;
          if (card.notes && entry.notes) {
            entry.notes = `${card.notes}\n\n${entry.notes}`;
          } else {
            entry.notes = card.notes ?? entry.notes ?? null;
          }
          entry.linkedCard = null;
        }
      }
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
