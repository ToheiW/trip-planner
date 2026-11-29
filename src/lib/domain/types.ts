export interface Trip {
  id: string;
  title: string;
  startDate: string | null;
  cameraX: number;
  cameraY: number;
  cameraZoom: number;
  cameraInitialized: boolean;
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

export interface UpdateTripCameraInput {
  tripId: string;
  cameraX: number;
  cameraY: number;
  cameraZoom: number;
}

export interface Card {
  id: string;
  tripId: string;
  groupId: string | null;
  sortOrder: number;
  title: string | null;
  notes: string | null;
  sourceUrl: string | null;
  imagePath: string | null;
  imageFit: "fill" | "fit";
  posX: number;
  posY: number;
  width: number;
  imageHeight: number;
  createdAt: string;
  updatedAt: string;
}

export interface CreateCardInput {
  tripId: string;
  title?: string | null;
  notes?: string | null;
  sourceUrl?: string | null;
  posX: number;
  posY: number;
}

export interface UpdateCardInput {
  id: string;
  title: string | null;
  notes: string | null;
  sourceUrl: string | null;
}

export interface UpdateCardPositionInput {
  id: string;
  posX: number;
  posY: number;
}
