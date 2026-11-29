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

export interface ScheduleEntry {
  id: string;
  sectionId: string;
  cardId: string | null;
  title: string | null;
  notes: string | null;
  sortOrder: number;
  linkedCard?: Card | null;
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

export interface TripSnapshot {
  cards: Card[];
  groups: Group[];
  scheduleDays: ScheduleDay[];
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

export interface CreateLinkedEntryInput {
  sectionId: string;
  cardId: string;
  notes?: string | null;
}

export interface UpdateScheduleEntryInput {
  id: string;
  title?: string | null;
  notes: string | null;
}

export type DeleteCardMode = "delete_entries" | "detach_entries";

export interface MoveScheduleEntryInput {
  entryId: string;
  targetSectionId: string;
  targetIndex: number;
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

export interface CreateCardFromImageBytesInput {
  tripId: string;
  bytes: number[];
  extension: string;
  posX: number;
  posY: number;
  title?: string | null;
}

export interface CreateCardFromImageFileInput {
  tripId: string;
  filePath: string;
  posX: number;
  posY: number;
}

export interface AttachImageBytesInput {
  cardId: string;
  bytes: number[];
  extension: string;
}

export interface AttachImageFileInput {
  cardId: string;
  filePath: string;
}

export interface UpdateCardImageFitInput {
  id: string;
  imageFit: "fill" | "fit";
}

export interface UpdateCardSizeInput {
  id: string;
  width: number;
  imageHeight: number;
}

export interface ClipboardImage {
  bytes: number[];
  extension: string;
}

export type GroupColor =
  | "sky"
  | "mint"
  | "lavender"
  | "peach"
  | "rose"
  | "lemon"
  | "sand";

export interface Group {
  id: string;
  tripId: string;
  parentGroupId: string | null;
  title: string;
  color: string;
  sortOrder: number;
  posX: number;
  posY: number;
  wrapWidth: number | null;
  createdAt: string;
  updatedAt: string;
}

export interface CreateGroupInput {
  tripId: string;
  parentGroupId?: string | null;
  title: string;
  color?: string | null;
  posX: number;
  posY: number;
  wrapWidth?: number | null;
}

export interface UpdateGroupInput {
  id: string;
  title: string;
  color: string;
}

export interface UpdateGroupPositionInput {
  id: string;
  posX: number;
  posY: number;
}

export interface UpdateGroupWrapWidthInput {
  id: string;
  wrapWidth: number | null;
}

export interface MoveGroupInput {
  groupId: string;
  targetParentGroupId: string | null;
  targetIndex?: number | null;
  posX?: number | null;
  posY?: number | null;
}

export interface MoveCardInput {
  cardId: string;
  targetGroupId: string | null;
  targetIndex?: number | null;
  posX?: number | null;
  posY?: number | null;
}

export interface ExportItineraryInput {
  tripId: string;
  includeBackupIdeas: boolean;
  defaultFilename?: string;
}
