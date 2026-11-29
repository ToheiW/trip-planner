import type {
  CreateStandaloneEntryInput,
  CreateTripInput,
  MoveScheduleEntryInput,
  ScheduleDay,
  ScheduleEntry,
  Section,
  Trip,
  UpdateScheduleEntryInput,
  UpdateTripInput,
} from "../domain/types";

export interface PlatformAdapter {
  getVaultPath(): Promise<string>;
  listTrips(): Promise<Trip[]>;
  createTrip(input: CreateTripInput): Promise<Trip>;
  updateTrip(input: UpdateTripInput): Promise<Trip>;
  deleteTrip(tripId: string): Promise<void>;
  getTripScheduleDays(tripId: string): Promise<ScheduleDay[]>;
  reorderDays(tripId: string, dayIds: string[]): Promise<void>;
  createSection(dayId: string, name: string): Promise<Section>;
  renameSection(sectionId: string, name: string): Promise<Section>;
  reorderSections(dayId: string, sectionIds: string[]): Promise<void>;
  deleteSection(sectionId: string): Promise<void>;
  createStandaloneEntry(input: CreateStandaloneEntryInput): Promise<ScheduleEntry>;
  updateScheduleEntry(input: UpdateScheduleEntryInput): Promise<ScheduleEntry>;
  deleteScheduleEntry(entryId: string): Promise<void>;
  moveScheduleEntry(input: MoveScheduleEntryInput): Promise<void>;
}
