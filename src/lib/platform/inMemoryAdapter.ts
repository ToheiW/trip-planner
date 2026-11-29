import type {
  DesktopOperations,
  FrontendServices,
  ItineraryOperations,
  VaultPersistence,
} from "./adapter";
import type {
  AttachImageBytesInput,
  AttachImageFileInput,
  Card,
  ClipboardImage,
  CreateCardFromImageBytesInput,
  CreateCardFromImageFileInput,
  CreateCardInput,
  CreateGroupInput,
  CreateLinkedEntryInput,
  CreateStandaloneEntryInput,
  CreateTripInput,
  DeleteCardMode,
  ExportItineraryInput,
  Group,
  MoveCardInput,
  MoveGroupInput,
  MoveScheduleEntryInput,
  ScheduleDay,
  ScheduleEntry,
  Section,
  Trip,
  TripSnapshot,
  UpdateCardImageFitInput,
  UpdateCardInput,
  UpdateCardPositionInput,
  UpdateCardSizeInput,
  UpdateGroupInput,
  UpdateGroupPositionInput,
  UpdateGroupWrapWidthInput,
  UpdateScheduleEntryInput,
  UpdateTripCameraInput,
  UpdateTripInput,
} from "../domain/types";

export class InMemoryPlatformAdapter
  implements VaultPersistence, DesktopOperations, ItineraryOperations, FrontendServices
{
  readonly vault: VaultPersistence = this;
  readonly desktop: DesktopOperations = this;
  readonly itinerary: ItineraryOperations = this;
  private vaultPath: string;
  private trips: Trip[] = [];
  private daysByTrip = new Map<string, ScheduleDay[]>();
  private cards: Card[] = [];
  private groups: Group[] = [];
  private clipboardText: string | null = null;
  private clipboardImage: ClipboardImage | null = null;
  private pickedImageFiles: string[] = [];
  public storedAssets = new Map<string, number[]>();
  public openedUrls: string[] = [];
  public exportedHtmlCalls: ExportItineraryInput[] = [];
  public printedPdfCalls: ExportItineraryInput[] = [];
  public nextSavedItineraryPath: string | null = "/tmp/itinerary.html";
  private nextId = 1;

  constructor(options?: {
    vaultPath?: string;
    initialTrips?: Trip[];
    initialCards?: Card[];
    initialGroups?: Group[];
    clipboardText?: string | null;
    clipboardImage?: ClipboardImage | null;
    pickedImageFiles?: string[];
  }) {
    this.vaultPath = options?.vaultPath ?? "/Users/traveler/TripVault";
    this.clipboardText = options?.clipboardText ?? null;
    this.clipboardImage = options?.clipboardImage ?? null;
    this.pickedImageFiles = options?.pickedImageFiles ?? [];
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
        if (card.imagePath) {
          this.storedAssets.set(card.imagePath, [1, 2, 3]);
        }
      }
    }
    if (options?.initialGroups) {
      for (const group of options.initialGroups) {
        this.groups.push({ ...group });
      }
    }
  }

  setClipboardText(text: string | null): void {
    this.clipboardText = text;
  }

  setClipboardImage(image: ClipboardImage | null): void {
    this.clipboardImage = image;
  }

  setPickedImageFiles(paths: string[]): void {
    this.pickedImageFiles = [...paths];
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
      const trimmedDays = days.slice(targetDays);
      const rescuedEntries: ScheduleEntry[] = [];
      for (const day of trimmedDays) {
        const sortedSections = [...day.sections].sort((a, b) => a.sortOrder - b.sortOrder);
        for (const section of sortedSections) {
          const sortedEntries = [...section.entries].sort((a, b) => a.sortOrder - b.sortOrder);
          rescuedEntries.push(...sortedEntries);
        }
      }

      if (rescuedEntries.length > 0) {
        if (!input.trimMode) {
          throw new Error(
            "Trimmed days contain Schedule Entries; choose move_to_last_day_all_day or delete_entries"
          );
        }
        if (input.trimMode === "move_to_last_day_all_day") {
          const lastRemainingDay = days[targetDays - 1];
          const allDay =
            lastRemainingDay.sections.find((s) => s.isDefaultAllDay) ??
            lastRemainingDay.sections[0];
          const baseSort = allDay.entries.length;
          rescuedEntries.forEach((entry, idx) => {
            allDay.entries.push({
              ...entry,
              sectionId: allDay.id,
              sortOrder: baseSort + idx,
            });
          });
        }
      }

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
    this.groups = this.groups.filter((g) => g.tripId !== tripId);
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

  async getTripSnapshot(tripId: string): Promise<TripSnapshot> {
    return {
      cards: await this.listCards(tripId),
      groups: await this.listGroups(tripId),
      scheduleDays: await this.getTripScheduleDays(tripId),
    };
  }

  async reorderDays(tripId: string, dayIds: string[]): Promise<void> {
    const days = this.daysByTrip.get(tripId);
    if (!days) {
      throw new Error(`Trip ${tripId} not found`);
    }
    if (days.length !== dayIds.length) {
      throw new Error("Reorder list must include every Day of the Trip");
    }
    const byId = new Map(days.map((d) => [d.id, d]));
    const seen = new Set<string>();
    const reordered: ScheduleDay[] = [];
    for (let i = 0; i < dayIds.length; i++) {
      const id = dayIds[i];
      const day = byId.get(id);
      if (!day || seen.has(id)) {
        throw new Error("Invalid Day ID in reorder list");
      }
      seen.add(id);
      day.sortOrder = i;
      reordered.push(day);
    }
    this.daysByTrip.set(tripId, reordered);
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

  private cleanupOrphanAsset(imagePath: string | null): void {
    if (!imagePath) return;
    const stillReferenced = this.cards.some((c) => c.imagePath === imagePath);
    if (!stillReferenced) {
      this.storedAssets.delete(imagePath);
    }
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

    const [removed] = this.cards.splice(idx, 1);
    this.cleanupOrphanAsset(removed.imagePath);
  }

  async createCardFromImageBytes(
    input: CreateCardFromImageBytesInput
  ): Promise<Card> {
    const ext = input.extension.replace(/^\./, "").toLowerCase() || "png";
    const relPath = `assets/${input.tripId}/${this.genId("img")}.${ext}`;
    this.storedAssets.set(relPath, [...input.bytes]);
    const now = new Date().toISOString();
    const card: Card = {
      id: this.genId("card"),
      tripId: input.tripId,
      groupId: null,
      sortOrder: 0,
      title: input.title?.trim() || null,
      notes: null,
      sourceUrl: null,
      imagePath: relPath,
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

  async createCardFromImageFile(
    input: CreateCardFromImageFileInput
  ): Promise<Card> {
    const ext = input.filePath.split(".").pop()?.toLowerCase() || "png";
    return this.createCardFromImageBytes({
      tripId: input.tripId,
      bytes: [1, 2, 3, 4],
      extension: ext,
      posX: input.posX,
      posY: input.posY,
    });
  }

  async attachImageBytesToCard(input: AttachImageBytesInput): Promise<Card> {
    const idx = this.cards.findIndex((c) => c.id === input.cardId);
    if (idx === -1) {
      throw new Error(`Card ${input.cardId} not found`);
    }
    const current = this.cards[idx];
    const oldPath = current.imagePath;
    const ext = input.extension.replace(/^\./, "").toLowerCase() || "png";
    const relPath = `assets/${current.tripId}/${this.genId("img")}.${ext}`;
    this.storedAssets.set(relPath, [...input.bytes]);
    const updated: Card = {
      ...current,
      imagePath: relPath,
      updatedAt: new Date().toISOString(),
    };
    this.cards[idx] = updated;
    this.cleanupOrphanAsset(oldPath);
    return { ...updated };
  }

  async attachImageFileToCard(input: AttachImageFileInput): Promise<Card> {
    const ext = input.filePath.split(".").pop()?.toLowerCase() || "png";
    return this.attachImageBytesToCard({
      cardId: input.cardId,
      bytes: [5, 6, 7, 8],
      extension: ext,
    });
  }

  async updateCardImageFit(input: UpdateCardImageFitInput): Promise<Card> {
    const idx = this.cards.findIndex((c) => c.id === input.id);
    if (idx === -1) {
      throw new Error(`Card ${input.id} not found`);
    }
    const updated: Card = {
      ...this.cards[idx],
      imageFit: input.imageFit,
      updatedAt: new Date().toISOString(),
    };
    this.cards[idx] = updated;
    return { ...updated };
  }

  async updateCardSize(input: UpdateCardSizeInput): Promise<Card> {
    const idx = this.cards.findIndex((c) => c.id === input.id);
    if (idx === -1) {
      throw new Error(`Card ${input.id} not found`);
    }
    const width = Math.min(640, Math.max(180, input.width));
    const imageHeight = Math.min(600, Math.max(100, input.imageHeight));
    const updated: Card = {
      ...this.cards[idx],
      width,
      imageHeight,
      updatedAt: new Date().toISOString(),
    };
    this.cards[idx] = updated;
    return { ...updated };
  }

  private getGroupChildrenOrdered(
    groupId: string
  ): Array<{ kind: "group"; item: Group } | { kind: "card"; item: Card }> {
    const childGroups = this.groups
      .filter((g) => g.parentGroupId === groupId)
      .map((item) => ({ kind: "group" as const, item }));
    const childCards = this.cards
      .filter((c) => c.groupId === groupId)
      .map((item) => ({ kind: "card" as const, item }));
    return [...childGroups, ...childCards].sort((a, b) => {
      if (a.item.sortOrder !== b.item.sortOrder) {
        return a.item.sortOrder - b.item.sortOrder;
      }
      if (a.item.createdAt !== b.item.createdAt) {
        return a.item.createdAt.localeCompare(b.item.createdAt);
      }
      return a.item.id.localeCompare(b.item.id);
    });
  }

  private writeGroupChildrenOrder(
    children: Array<{ kind: "group"; item: Group } | { kind: "card"; item: Card }>
  ): void {
    children.forEach((child, idx) => {
      child.item.sortOrder = idx;
    });
  }

  private reindexGroupChildren(groupId: string): void {
    this.writeGroupChildrenOrder(this.getGroupChildrenOrdered(groupId));
  }

  async listGroups(tripId: string): Promise<Group[]> {
    if (!this.trips.some((t) => t.id === tripId)) {
      throw new Error(`Trip ${tripId} not found`);
    }
    return this.groups
      .filter((g) => g.tripId === tripId)
      .sort((a, b) => {
        if (a.sortOrder !== b.sortOrder) return a.sortOrder - b.sortOrder;
        if (a.createdAt !== b.createdAt) return a.createdAt.localeCompare(b.createdAt);
        return a.id.localeCompare(b.id);
      })
      .map((g) => ({ ...g }));
  }

  async createGroup(input: CreateGroupInput): Promise<Group> {
    if (!this.trips.some((t) => t.id === input.tripId)) {
      throw new Error(`Trip ${input.tripId} not found`);
    }
    const title = input.title.trim();
    if (!title) {
      throw new Error("Group title cannot be empty");
    }
    let sortOrder = 0;
    if (input.parentGroupId) {
      const parent = this.groups.find((g) => g.id === input.parentGroupId);
      if (!parent) {
        throw new Error(`Parent group ${input.parentGroupId} not found`);
      }
      if (parent.tripId !== input.tripId) {
        throw new Error("Parent group belongs to a different trip");
      }
      sortOrder = this.getGroupChildrenOrdered(input.parentGroupId).length;
    }
    const now = new Date().toISOString();
    const color = input.color?.trim().toLowerCase() || "sky";
    const group: Group = {
      id: this.genId("group"),
      tripId: input.tripId,
      parentGroupId: input.parentGroupId ?? null,
      title,
      color,
      sortOrder,
      posX: input.posX,
      posY: input.posY,
      wrapWidth: input.wrapWidth ?? null,
      createdAt: now,
      updatedAt: now,
    };
    this.groups.push(group);
    return { ...group };
  }

  async updateGroup(input: UpdateGroupInput): Promise<Group> {
    const idx = this.groups.findIndex((g) => g.id === input.id);
    if (idx === -1) {
      throw new Error(`Group ${input.id} not found`);
    }
    const title = input.title.trim();
    if (!title) {
      throw new Error("Group title cannot be empty");
    }
    const updated: Group = {
      ...this.groups[idx],
      title,
      color: input.color.trim().toLowerCase() || "sky",
      updatedAt: new Date().toISOString(),
    };
    this.groups[idx] = updated;
    return { ...updated };
  }

  async updateGroupPosition(input: UpdateGroupPositionInput): Promise<Group> {
    const idx = this.groups.findIndex((g) => g.id === input.id);
    if (idx === -1) {
      throw new Error(`Group ${input.id} not found`);
    }
    const updated: Group = {
      ...this.groups[idx],
      posX: input.posX,
      posY: input.posY,
      updatedAt: new Date().toISOString(),
    };
    this.groups[idx] = updated;
    return { ...updated };
  }

  async updateGroupWrapWidth(input: UpdateGroupWrapWidthInput): Promise<Group> {
    const idx = this.groups.findIndex((g) => g.id === input.id);
    if (idx === -1) {
      throw new Error(`Group ${input.id} not found`);
    }
    if (input.wrapWidth !== null && input.wrapWidth < 120) {
      throw new Error("Group wrap width must be at least 120px");
    }
    const updated: Group = {
      ...this.groups[idx],
      wrapWidth: input.wrapWidth,
      updatedAt: new Date().toISOString(),
    };
    this.groups[idx] = updated;
    return { ...updated };
  }

  async moveGroup(input: MoveGroupInput): Promise<Group> {
    const group = this.groups.find((g) => g.id === input.groupId);
    if (!group) {
      throw new Error(`Group ${input.groupId} not found`);
    }
    const now = new Date().toISOString();
    if (input.targetParentGroupId) {
      const targetParent = this.groups.find((g) => g.id === input.targetParentGroupId);
      if (!targetParent) {
        throw new Error(`Target parent group ${input.targetParentGroupId} not found`);
      }
      if (targetParent.tripId !== group.tripId) {
        throw new Error("Cannot move group to a different trip");
      }
      let cursor: string | null = input.targetParentGroupId;
      while (cursor) {
        if (cursor === group.id) {
          throw new Error("Cannot move a group into itself or its descendants");
        }
        const curr = this.groups.find((g) => g.id === cursor);
        cursor = curr?.parentGroupId ?? null;
      }
      const oldParentId = group.parentGroupId;
      group.parentGroupId = input.targetParentGroupId;
      group.updatedAt = now;
      if (oldParentId && oldParentId !== input.targetParentGroupId) {
        this.reindexGroupChildren(oldParentId);
      }
      const targetChildren = this.getGroupChildrenOrdered(input.targetParentGroupId).filter(
        (c) => !(c.kind === "group" && c.item.id === group.id)
      );
      const insertIdx = Math.min(
        input.targetIndex ?? targetChildren.length,
        targetChildren.length
      );
      targetChildren.splice(insertIdx, 0, { kind: "group", item: group });
      this.writeGroupChildrenOrder(targetChildren);
    } else {
      const oldParentId = group.parentGroupId;
      group.parentGroupId = null;
      group.sortOrder = 0;
      if (input.posX !== undefined && input.posX !== null) group.posX = input.posX;
      if (input.posY !== undefined && input.posY !== null) group.posY = input.posY;
      group.updatedAt = now;
      if (oldParentId) {
        this.reindexGroupChildren(oldParentId);
      }
    }
    return { ...group };
  }

  async moveCard(input: MoveCardInput): Promise<Card> {
    const card = this.cards.find((c) => c.id === input.cardId);
    if (!card) {
      throw new Error(`Card ${input.cardId} not found`);
    }
    const now = new Date().toISOString();
    if (input.targetGroupId) {
      const targetGroup = this.groups.find((g) => g.id === input.targetGroupId);
      if (!targetGroup) {
        throw new Error(`Target group ${input.targetGroupId} not found`);
      }
      if (targetGroup.tripId !== card.tripId) {
        throw new Error("Cannot move card to a different trip");
      }
      const oldGroupId = card.groupId;
      card.groupId = input.targetGroupId;
      card.updatedAt = now;
      if (oldGroupId && oldGroupId !== input.targetGroupId) {
        this.reindexGroupChildren(oldGroupId);
      }
      const targetChildren = this.getGroupChildrenOrdered(input.targetGroupId).filter(
        (c) => !(c.kind === "card" && c.item.id === card.id)
      );
      const insertIdx = Math.min(
        input.targetIndex ?? targetChildren.length,
        targetChildren.length
      );
      targetChildren.splice(insertIdx, 0, { kind: "card", item: card });
      this.writeGroupChildrenOrder(targetChildren);
    } else {
      const oldGroupId = card.groupId;
      card.groupId = null;
      card.sortOrder = 0;
      if (input.posX !== undefined && input.posX !== null) card.posX = input.posX;
      if (input.posY !== undefined && input.posY !== null) card.posY = input.posY;
      card.updatedAt = now;
      if (oldGroupId) {
        this.reindexGroupChildren(oldGroupId);
      }
    }
    return { ...card };
  }

  async deleteGroup(groupId: string): Promise<void> {
    const idx = this.groups.findIndex((g) => g.id === groupId);
    if (idx === -1) {
      throw new Error(`Group ${groupId} not found`);
    }
    const existing = this.groups[idx];
    const directChildren = this.getGroupChildrenOrdered(existing.id);
    const now = new Date().toISOString();

    if (existing.parentGroupId) {
      const parentChildren = this.getGroupChildrenOrdered(existing.parentGroupId);
      const insertPos = parentChildren.findIndex(
        (c) => c.kind === "group" && c.item.id === existing.id
      );
      const filteredParentChildren = parentChildren.filter(
        (c) => !(c.kind === "group" && c.item.id === existing.id)
      );
      for (const child of directChildren) {
        if (child.kind === "group") {
          child.item.parentGroupId = existing.parentGroupId;
        } else {
          child.item.groupId = existing.parentGroupId;
        }
        child.item.updatedAt = now;
      }
      this.groups.splice(idx, 1);
      const pos = insertPos === -1 ? filteredParentChildren.length : insertPos;
      filteredParentChildren.splice(pos, 0, ...directChildren);
      this.writeGroupChildrenOrder(filteredParentChildren);
    } else {
      directChildren.forEach((child, i) => {
        const col = i % 3;
        const row = Math.floor(i / 3);
        const nextX = existing.posX + col * 280;
        const nextY = existing.posY + row * 240;
        if (child.kind === "group") {
          child.item.parentGroupId = null;
          child.item.sortOrder = 0;
          child.item.posX = nextX;
          child.item.posY = nextY;
        } else {
          child.item.groupId = null;
          child.item.sortOrder = 0;
          child.item.posX = nextX;
          child.item.posY = nextY;
        }
        child.item.updatedAt = now;
      });
      this.groups.splice(idx, 1);
    }
  }

  async openExternalUrl(url: string): Promise<void> {
    this.openedUrls.push(url);
  }

  async readClipboardText(): Promise<string | null> {
    return this.clipboardText;
  }

  async readClipboardImage(): Promise<ClipboardImage | null> {
    return this.clipboardImage;
  }

  async pickImageFiles(options?: { multiple?: boolean }): Promise<string[]> {
    if (options?.multiple === false) {
      return this.pickedImageFiles.slice(0, 1);
    }
    return [...this.pickedImageFiles];
  }

  async saveItineraryHtml(input: ExportItineraryInput): Promise<string | null> {
    this.exportedHtmlCalls.push({ ...input });
    return this.nextSavedItineraryPath;
  }

  async printItineraryPdf(input: ExportItineraryInput): Promise<void> {
    this.printedPdfCalls.push({ ...input });
  }

  resolveImageSrc(imagePath: string): string {
    return `mock-asset://${imagePath}`;
  }
}
