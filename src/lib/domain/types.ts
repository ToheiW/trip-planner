export interface Trip {
  id: string;
  title: string;
  startDate: string | null;
  cameraX: number;
  cameraY: number;
  cameraZoom: number;
  dayCount: number;
  createdAt: string;
  updatedAt: string;
}

export interface ScheduleEntry {
  id: string;
  sectionId: string;
  cardId: string | null;
  title: string | null;
  notes: string | null;
  sortOrder: number;
}

export interface Section {
  id: string;
  dayId: string;
  name: string;
  isDefaultAllDay: boolean;
  sortOrder: number;
  entries: ScheduleEntry[];
}

export interface ScheduleDay {
  id: string;
  tripId: string;
  sortOrder: number;
  sections: Section[];
}

export interface CreateTripInput {
  title: string;
  startDate: string | null;
  dayCount?: number;
}

export type TrimDaysMode = "move_to_last_day_all_day" | "delete_entries";

export interface UpdateTripInput {
  id: string;
  title: string;
  startDate: string | null;
  dayCount?: number;
  trimMode?: TrimDaysMode;
}

export interface CreateStandaloneEntryInput {
  sectionId: string;
  title: string;
  notes: string | null;
}

export interface UpdateScheduleEntryInput {
  id: string;
  title: string;
  notes: string | null;
}

export interface MoveScheduleEntryInput {
  entryId: string;
  targetSectionId: string;
  targetIndex: number;
}
