import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type {
  DesktopOperations,
  FrontendServices,
  ItineraryOperations,
  MapOperations,
  VaultPersistence,
} from "./adapter";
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

export function createTauriServices(): FrontendServices {
  let cachedVaultPath = "";

  const vault: VaultPersistence = {
    getVaultPath: async () => {
      const path = await invoke<string>("get_vault_path");
      cachedVaultPath = path;
      return path;
    },
    listTrips: () => invoke<Trip[]>("list_trips"),
    createTrip: (input: CreateTripInput) => invoke<Trip>("create_trip", { input }),
    updateTrip: (input: UpdateTripInput) => invoke<Trip>("update_trip", { input }),
    deleteTrip: (tripId: string) => invoke<void>("delete_trip", { tripId }),
    getTripSnapshot: (tripId: string) =>
      invoke<TripSnapshot>("get_trip_snapshot", { tripId }),
    getTripScheduleDays: (tripId: string) =>
      invoke<ScheduleDay[]>("get_trip_schedule_days", { tripId }),
    addDay: (tripId: string) => invoke<ScheduleDay>("add_day", { tripId }),
    listCategories: (tripId: string) =>
      invoke<Category[]>("list_categories", { tripId }),
    createCategory: (input: CreateCategoryInput) =>
      invoke<Category>("create_category", { input }),
    updateCategory: (input: UpdateCategoryInput) =>
      invoke<Category>("update_category", { input }),
    deleteCategory: (categoryId: string) =>
      invoke<void>("delete_category", { categoryId }),
    reorderDays: (tripId: string, dayIds: string[]) =>
      invoke<void>("reorder_days", { tripId, dayIds }),
    createSection: (dayId: string, name: string) =>
      invoke<Section>("create_section", { dayId, name }),
    renameSection: (sectionId: string, name: string) =>
      invoke<Section>("rename_section", { sectionId, name }),
    reorderSections: (dayId: string, sectionIds: string[]) =>
      invoke<void>("reorder_sections", { dayId, sectionIds }),
    deleteSection: (sectionId: string) =>
      invoke<void>("delete_section", { sectionId }),
    createStandaloneEntry: (input: CreateStandaloneEntryInput) =>
      invoke<ScheduleEntry>("create_standalone_entry", { input }),
    createLinkedEntry: (input: CreateLinkedEntryInput) =>
      invoke<ScheduleEntry>("create_linked_entry", { input }),
    updateScheduleEntry: (input: UpdateScheduleEntryInput) =>
      invoke<ScheduleEntry>("update_schedule_entry", { input }),
    updateScheduleEntryTravelMode: (input: UpdateScheduleEntryTravelModeInput) =>
      invoke<ScheduleEntry>("update_schedule_entry_travel_mode", { input }),
    deleteScheduleEntry: (entryId: string) =>
      invoke<void>("delete_schedule_entry", { entryId }),
    moveScheduleEntry: (input: MoveScheduleEntryInput) =>
      invoke<void>("move_schedule_entry", { input }),
    updateTripCamera: (input: UpdateTripCameraInput) =>
      invoke<Trip>("update_trip_camera", { input }),
    listCards: (tripId: string) => invoke<Card[]>("list_cards", { tripId }),
    createCard: (input: CreateCardInput) => invoke<Card>("create_card", { input }),
    updateCard: (input: UpdateCardInput) => invoke<Card>("update_card", { input }),
    updateCardCategory: (input: UpdateCardCategoryInput) =>
      invoke<Card>("update_card_category", { input }),
    updateCardPrice: (input: UpdateCardPriceInput) =>
      invoke<Card>("update_card_price", { input }),
    updateCardLocation: (input: UpdateCardLocationInput) =>
      invoke<Card>("update_card_location", { input }),
    updateCardPosition: (input: UpdateCardPositionInput) =>
      invoke<Card>("update_card_position", { input }),
    deleteCard: (cardId: string, mode?: DeleteCardMode) =>
      invoke<void>("delete_card", { cardId, mode: mode ?? null }),
    createCardFromImageBytes: (input: CreateCardFromImageBytesInput) =>
      invoke<Card>("create_card_from_image_bytes", { input }),
    createCardFromImageFile: (input: CreateCardFromImageFileInput) =>
      invoke<Card>("create_card_from_image_file", { input }),
    attachImageBytesToCard: (input: AttachImageBytesInput) =>
      invoke<Card>("attach_image_bytes_to_card", { input }),
    attachImageFileToCard: (input: AttachImageFileInput) =>
      invoke<Card>("attach_image_file_to_card", { input }),
    updateCardImageFit: (input: UpdateCardImageFitInput) =>
      invoke<Card>("update_card_image_fit", { input }),
    updateCardSize: (input: UpdateCardSizeInput) =>
      invoke<Card>("update_card_size", { input }),
    listGroups: (tripId: string) => invoke<Group[]>("list_groups", { tripId }),
    createGroup: (input: CreateGroupInput) => invoke<Group>("create_group", { input }),
    updateGroup: (input: UpdateGroupInput) => invoke<Group>("update_group", { input }),
    updateGroupPosition: (input: UpdateGroupPositionInput) =>
      invoke<Group>("update_group_position", { input }),
    updateGroupWrapWidth: (input: UpdateGroupWrapWidthInput) =>
      invoke<Group>("update_group_wrap_width", { input }),
    moveGroup: (input: MoveGroupInput) => invoke<Group>("move_group", { input }),
    moveCard: (input: MoveCardInput) => invoke<Card>("move_card", { input }),
    deleteGroup: (groupId: string) => invoke<void>("delete_group", { groupId }),
  };

  const desktop: DesktopOperations = {
    openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),
    readClipboardText: () => invoke<string | null>("read_clipboard_text"),
    readClipboardImage: () => invoke<ClipboardImage | null>("read_clipboard_image"),
    pickImageFiles: (options?: { multiple?: boolean }) =>
      invoke<string[]>("pick_image_files", { multiple: options?.multiple ?? true }),
    resolveImageSrc: (imagePath: string) => {
      if (!cachedVaultPath) return imagePath;
      const sep = cachedVaultPath.endsWith("/") ? "" : "/";
      return convertFileSrc(`${cachedVaultPath}${sep}${imagePath}`);
    },
    onNativeFileDrop: (handler) => {
      let unlisten: (() => void) | null = null;
      let disposed = false;
      void getCurrentWebviewWindow()
        .onDragDropEvent((event) => {
          if (event.payload.type === "drop") {
            handler(event.payload.paths, event.payload.position);
          }
        })
        .then((fn) => {
          if (disposed) {
            fn();
          } else {
            unlisten = fn;
          }
        });
      return () => {
        disposed = true;
        if (unlisten) unlisten();
      };
    },
    onVaultChanged: (handler) => {
      let unlisten: (() => void) | null = null;
      let disposed = false;
      void listen("vault-changed", () => {
        if (!disposed) handler();
      })
        .then((fn) => {
          if (disposed) {
            fn();
          } else {
            unlisten = fn;
          }
        })
        .catch(() => {
          // Ignore listener cleanup races during webview teardown.
        });
      return () => {
        disposed = true;
        if (unlisten) {
          unlisten();
          unlisten = null;
        }
      };
    },
  };

  const itinerary: ItineraryOperations = {
    saveItineraryHtml: (input: ExportItineraryInput) =>
      invoke<string | null>("save_itinerary_html", {
        tripId: input.tripId,
        includeBackupIdeas: input.includeBackupIdeas,
        includeBudget: input.includeBudget ?? false,
        defaultFilename: input.defaultFilename ?? "itinerary.html",
      }),
    printItineraryPdf: (input: ExportItineraryInput) =>
      invoke<void>("print_itinerary_pdf", {
        tripId: input.tripId,
        includeBackupIdeas: input.includeBackupIdeas,
        includeBudget: input.includeBudget ?? false,
      }),
  };

  const isMacPlatform =
    typeof navigator !== "undefined" &&
    /Mac/i.test(navigator.platform || navigator.userAgent);

  const maps: MapOperations = {
    nativeMapSupported: isMacPlatform,
    searchLocations: (query: string, region?: LocationSearchRegion | null) =>
      invoke<LocationSearchResult[]>("search_locations", {
        query,
        region: region ?? null,
      }),
    resolveRoute: (query: RoutePairQuery) =>
      invoke<RouteEstimate>("resolve_route", { query }),
    getCachedRoutes: (queries: RoutePairQuery[]) =>
      invoke<RouteEstimate[]>("get_cached_routes", { queries }),
    syncNativeMap: (input: NativeMapSyncInput) =>
      invoke<void>("sync_native_map", { input }),
    hideNativeMap: () => invoke<void>("hide_native_map"),
    fitNativeMap: (region: MapRegion, animated = true) =>
      invoke<void>("fit_native_map", { region, animated }),
    focusNativeMapMarker: (
      markerId: string,
      latitude: number,
      longitude: number,
      animated = true,
    ) =>
      invoke<void>("focus_native_map_marker", {
        markerId,
        latitude,
        longitude,
        animated,
      }),
    onNativeMapEvent: (handler: (event: NativeMapEvent) => void) => {
      let unlisten: (() => void) | null = null;
      let disposed = false;
      void listen<NativeMapEvent>("native-map-event", (event) => {
        if (!disposed) handler(event.payload);
      })
        .then((fn) => {
          if (disposed) {
            fn();
          } else {
            unlisten = fn;
          }
        })
        .catch(() => {
          // Ignore listener cleanup races during webview teardown.
        });
      return () => {
        disposed = true;
        if (unlisten) {
          unlisten();
          unlisten = null;
        }
      };
    },
  };

  return { vault, desktop, itinerary, maps };
}
