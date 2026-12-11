import type {
  AttachImageBytesInput,
  AttachImageFileInput,
  Card,
  Category,
  ClipboardImage,
  CreateCardFromImageBytesInput,
  CreateCardFromImageFileInput,
  CreateCardInput,
  CreateCategoryInput,
  CreateGroupInput,
  CreateLinkedEntryInput,
  CreateStandaloneEntryInput,
  CreateTripInput,
  DeleteCardMode,
  ExportItineraryInput,
  Group,
  LocationSearchRegion,
  LocationSearchResult,
  MapRegion,
  MoveCardInput,
  MoveGroupInput,
  MoveScheduleEntryInput,
  NativeMapEvent,
  NativeMapSyncInput,
  RouteEstimate,
  RoutePairQuery,
  ScheduleDay,
  ScheduleEntry,
  Section,
  Trip,
  TripSnapshot,
  UpdateCardCategoryInput,
  UpdateCardImageFitInput,
  UpdateCardInput,
  UpdateCardLocationInput,
  UpdateCardPositionInput,
  UpdateCardPriceInput,
  UpdateCardSizeInput,
  UpdateCategoryInput,
  UpdateGroupInput,
  UpdateGroupPositionInput,
  UpdateGroupWrapWidthInput,
  UpdateScheduleEntryInput,
  UpdateScheduleEntryTravelModeInput,
  UpdateTripCameraInput,
  UpdateTripInput,
} from "../domain/types";

export interface VaultPersistence {
  getVaultPath(): Promise<string>;
  listTrips(): Promise<Trip[]>;
  createTrip(input: CreateTripInput): Promise<Trip>;
  updateTrip(input: UpdateTripInput): Promise<Trip>;
  deleteTrip(tripId: string): Promise<void>;
  getTripSnapshot(tripId: string): Promise<TripSnapshot>;
  getTripScheduleDays(tripId: string): Promise<ScheduleDay[]>;
  addDay(tripId: string): Promise<ScheduleDay>;
  listCategories(tripId: string): Promise<Category[]>;
  createCategory(input: CreateCategoryInput): Promise<Category>;
  updateCategory(input: UpdateCategoryInput): Promise<Category>;
  deleteCategory(categoryId: string): Promise<void>;
  reorderDays(tripId: string, dayIds: string[]): Promise<void>;
  createSection(dayId: string, name: string): Promise<Section>;
  renameSection(sectionId: string, name: string): Promise<Section>;
  reorderSections(dayId: string, sectionIds: string[]): Promise<void>;
  deleteSection(sectionId: string): Promise<void>;
  createStandaloneEntry(input: CreateStandaloneEntryInput): Promise<ScheduleEntry>;
  createLinkedEntry(input: CreateLinkedEntryInput): Promise<ScheduleEntry>;
  updateScheduleEntry(input: UpdateScheduleEntryInput): Promise<ScheduleEntry>;
  updateScheduleEntryTravelMode(input: UpdateScheduleEntryTravelModeInput): Promise<ScheduleEntry>;
  deleteScheduleEntry(entryId: string): Promise<void>;
  moveScheduleEntry(input: MoveScheduleEntryInput): Promise<void>;
  updateTripCamera(input: UpdateTripCameraInput): Promise<Trip>;
  listCards(tripId: string): Promise<Card[]>;
  createCard(input: CreateCardInput): Promise<Card>;
  updateCard(input: UpdateCardInput): Promise<Card>;
  updateCardCategory(input: UpdateCardCategoryInput): Promise<Card>;
  updateCardPrice(input: UpdateCardPriceInput): Promise<Card>;
  updateCardLocation(input: UpdateCardLocationInput): Promise<Card>;
  updateCardPosition(input: UpdateCardPositionInput): Promise<Card>;
  deleteCard(cardId: string, mode?: DeleteCardMode): Promise<void>;
  createCardFromImageBytes(input: CreateCardFromImageBytesInput): Promise<Card>;
  createCardFromImageFile(input: CreateCardFromImageFileInput): Promise<Card>;
  attachImageBytesToCard(input: AttachImageBytesInput): Promise<Card>;
  attachImageFileToCard(input: AttachImageFileInput): Promise<Card>;
  updateCardImageFit(input: UpdateCardImageFitInput): Promise<Card>;
  updateCardSize(input: UpdateCardSizeInput): Promise<Card>;
  listGroups(tripId: string): Promise<Group[]>;
  createGroup(input: CreateGroupInput): Promise<Group>;
  updateGroup(input: UpdateGroupInput): Promise<Group>;
  updateGroupPosition(input: UpdateGroupPositionInput): Promise<Group>;
  updateGroupWrapWidth(input: UpdateGroupWrapWidthInput): Promise<Group>;
  moveGroup(input: MoveGroupInput): Promise<Group>;
  moveCard(input: MoveCardInput): Promise<Card>;
  deleteGroup(groupId: string): Promise<void>;
}

export interface DesktopOperations {
  openExternalUrl(url: string): Promise<void>;
  readClipboardText(): Promise<string | null>;
  readClipboardImage(): Promise<ClipboardImage | null>;
  pickImageFiles(options?: { multiple?: boolean }): Promise<string[]>;
  resolveImageSrc(imagePath: string): string;
  onNativeFileDrop?(
    handler: (paths: string[], position: { x: number; y: number }) => void
  ): () => void;
  onVaultChanged?(handler: () => void): () => void;
}

export interface ItineraryOperations {
  saveItineraryHtml(input: ExportItineraryInput): Promise<string | null>;
  printItineraryPdf(input: ExportItineraryInput): Promise<void>;
}

export interface MapOperations {
  searchLocations(
    query: string,
    region?: LocationSearchRegion | null,
  ): Promise<LocationSearchResult[]>;
  resolveRoute(query: RoutePairQuery): Promise<RouteEstimate>;
  getCachedRoutes(queries: RoutePairQuery[]): Promise<RouteEstimate[]>;
  readonly nativeMapSupported?: boolean;
  syncNativeMap?(input: NativeMapSyncInput): Promise<void>;
  hideNativeMap?(): Promise<void>;
  fitNativeMap?(region: MapRegion, animated?: boolean): Promise<void>;
  focusNativeMapMarker?(
    markerId: string,
    latitude: number,
    longitude: number,
    animated?: boolean,
  ): Promise<void>;
  onNativeMapEvent?(handler: (event: NativeMapEvent) => void): () => void;
}

export interface FrontendServices {
  vault: VaultPersistence;
  desktop: DesktopOperations;
  itinerary: ItineraryOperations;
  maps?: MapOperations;
}
