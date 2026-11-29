import { invoke } from "@tauri-apps/api/core";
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

export function createTauriAdapter(): PlatformAdapter {
  return {
    getVaultPath: () => invoke<string>("get_vault_path"),
    listTrips: () => invoke<Trip[]>("list_trips"),
    createTrip: (input: CreateTripInput) => invoke<Trip>("create_trip", { input }),
    updateTrip: (input: UpdateTripInput) => invoke<Trip>("update_trip", { input }),
    deleteTrip: (tripId: string) => invoke<void>("delete_trip", { tripId }),
    getTripScheduleDays: (tripId: string) =>
      invoke<ScheduleDay[]>("get_trip_schedule_days", { tripId }),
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
    deleteScheduleEntry: (entryId: string) =>
      invoke<void>("delete_schedule_entry", { entryId }),
    moveScheduleEntry: (input: MoveScheduleEntryInput) =>
      invoke<void>("move_schedule_entry", { input }),
    updateTripCamera: (input: UpdateTripCameraInput) =>
      invoke<Trip>("update_trip_camera", { input }),
    listCards: (tripId: string) => invoke<Card[]>("list_cards", { tripId }),
    createCard: (input: CreateCardInput) => invoke<Card>("create_card", { input }),
    updateCard: (input: UpdateCardInput) => invoke<Card>("update_card", { input }),
    updateCardPosition: (input: UpdateCardPositionInput) =>
      invoke<Card>("update_card_position", { input }),
    deleteCard: (cardId: string, mode?: DeleteCardMode) =>
      invoke<void>("delete_card", { cardId, mode: mode ?? null }),
    openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),
    readClipboardText: () => invoke<string | null>("read_clipboard_text"),
  };
}
