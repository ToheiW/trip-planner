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

export interface Section {
  id: string;
  dayId: string;
  name: string;
  isDefaultAllDay: boolean;
  sortOrder: number;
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

export interface UpdateTripInput {
  id: string;
  title: string;
  startDate: string | null;
  dayCount?: number;
}
