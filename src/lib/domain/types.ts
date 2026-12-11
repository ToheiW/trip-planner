export type TravelMode = "driving" | "transit" | "walking";
export type DistanceUnit = "km" | "mi";

export interface Location {
  name: string;
  address: string | null;
  latitude: number;
  longitude: number;
}

export interface LocationSearchRegion {
  centerLat: number;
  centerLng: number;
  spanLatDelta: number;
  spanLngDelta: number;
}

export interface LocationSearchResult {
  name: string;
  address: string | null;
  latitude: number;
  longitude: number;
}

export type RouteSource =
  | "same_spot"
  | "cache"
  | "mapkit"
  | "straight_line_fallback";

export interface RoutePairQuery {
  originLat: number;
  originLng: number;
  destLat: number;
  destLng: number;
  travelMode: TravelMode;
  includePolyline?: boolean;
}

export interface RouteEstimate {
  originLatE5: number;
  originLngE5: number;
  destLatE5: number;
  destLngE5: number;
  travelMode: TravelMode;
  distanceMeters: number;
  durationSeconds: number | null;
  source: RouteSource;
  fetchedAt: string | null;
  polyline?: Array<[number, number]> | null;
}

export interface TravelLeg {
  dayId: string;
  fromEntryId: string;
  fromTitle: string;
  fromSectionId: string;
  toEntryId: string;
  toTitle: string;
  toSectionId: string;
  crossesSection: boolean;
  origin: Location;
  destination: Location;
  travelMode: TravelMode;
  isModeOverride: boolean;
  distanceMeters: number;
  durationSeconds: number | null;
  isEstimate: boolean;
  isSameSpot: boolean;
}

export interface DayTravelSummary {
  dayId: string;
  legCount: number;
  totalDistanceMeters: number;
  totalDurationSeconds: number;
  routedLegCount: number;
  estimatedLegCount: number;
  hasEstimates: boolean;
  legs: TravelLeg[];
}

export interface Trip {
  id: string;
  title: string;
  startDate: string | null;
  currency: string;
  budgetMinor: number | null;
  defaultTravelMode?: TravelMode;
  distanceUnit?: DistanceUnit;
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
  priceMinMinor?: number | null;
  priceMaxMinor?: number | null;
  categoryId?: string | null;
  location?: Location | null;
  travelModeOverride?: TravelMode | null;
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
  categories: Category[];
  scheduleDays: ScheduleDay[];
}

export type WorkspaceTab = "canvas" | "schedule" | "map";
export type CanvasCategoryFilter = string | "uncategorized" | null;
export type MapScopeFilter = "all" | "unscheduled" | string;
export type MapCategoryFilter = CanvasCategoryFilter;
export type MapStyle = "standard" | "satellite" | "hybrid";

export interface MapRegion {
  centerLat: number;
  centerLng: number;
  spanLatDelta: number;
  spanLngDelta: number;
}

export interface NativeMapRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type NativeMapDisplayPriority = "low" | "high" | "required";

export interface NativeMapMarker {
  id: string;
  title: string;
  subtitle: string | null;
  latitude: number;
  longitude: number;
  categoryColor: string | null;
  scheduled: boolean;
  glyphText: string | null;
  displayPriority: NativeMapDisplayPriority;
  clusteringIdentifier: string | null;
}

export interface NativeMapPolyline {
  id: string;
  coordinates: Array<[number, number]>;
  dashed: boolean;
  highlighted: boolean;
  dimmed: boolean;
}

export interface NativeMapSyncInput {
  visible: boolean;
  rect: NativeMapRect;
  style: MapStyle;
  markers: NativeMapMarker[];
  polylines: NativeMapPolyline[];
  selectedMarkerId: string | null;
}

export type NativeMapEvent =
  | { kind: "marker_selected"; markerId: string }
  | { kind: "background_clicked" };

export interface CreateTripInput {
  title: string;
  startDate: string | null;
  dayCount?: number;
  currency?: string;
  budgetMinor?: number | null;
  defaultTravelMode?: TravelMode;
  distanceUnit?: DistanceUnit;
}

export type TrimDaysMode = "move_to_last_day_all_day" | "delete_entries";

export interface UpdateTripInput {
  id: string;
  title: string;
  startDate: string | null;
  dayCount?: number;
  trimMode?: TrimDaysMode;
  currency?: string;
  budgetMinor?: number | null;
  defaultTravelMode?: TravelMode;
  distanceUnit?: DistanceUnit;
}

export interface CreateStandaloneEntryInput {
  sectionId: string;
  title: string;
  notes: string | null;
  priceMinMinor?: number | null;
  priceMaxMinor?: number | null;
  categoryId?: string | null;
  location?: Location | null;
  travelModeOverride?: TravelMode | null;
}

export interface CreateLinkedEntryInput {
  sectionId: string;
  cardId: string;
  notes?: string | null;
  priceMinMinor?: number | null;
  priceMaxMinor?: number | null;
  travelModeOverride?: TravelMode | null;
}

export interface UpdateScheduleEntryInput {
  id: string;
  title?: string | null;
  notes: string | null;
  priceMinMinor?: number | null;
  priceMaxMinor?: number | null;
  categoryId?: string | null;
  location?: Location | null;
  travelModeOverride?: TravelMode | null;
}

export interface UpdateScheduleEntryTravelModeInput {
  entryId: string;
  travelModeOverride: TravelMode | null;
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
  categoryId: string | null;
  sortOrder: number;
  title: string | null;
  notes: string | null;
  sourceUrl: string | null;
  priceMinMinor?: number | null;
  priceMaxMinor?: number | null;
  location?: Location | null;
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
  categoryId?: string | null;
  priceMinMinor?: number | null;
  priceMaxMinor?: number | null;
  location?: Location | null;
  posX: number;
  posY: number;
}

export interface UpdateCardInput {
  id: string;
  title: string | null;
  notes: string | null;
  sourceUrl: string | null;
  categoryId?: string | null;
  priceMinMinor?: number | null;
  priceMaxMinor?: number | null;
  location?: Location | null;
}

export interface UpdateCardLocationInput {
  cardId: string;
  location: Location | null;
}

export interface UpdateCardCategoryInput {
  cardId: string;
  categoryId: string | null;
}

export interface UpdateCardPriceInput {
  cardId: string;
  priceMinMinor: number | null;
  priceMaxMinor: number | null;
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

export type CategoryColor = GroupColor;

export interface Category {
  id: string;
  tripId: string;
  name: string;
  color: string;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
}

export interface CreateCategoryInput {
  tripId: string;
  name: string;
  color?: string | null;
}

export interface UpdateCategoryInput {
  id: string;
  name: string;
  color: string;
}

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
  includeBudget?: boolean;
  defaultFilename?: string;
}
