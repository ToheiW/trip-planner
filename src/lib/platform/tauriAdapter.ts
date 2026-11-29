import { invoke } from "@tauri-apps/api/core";
import type { PlatformAdapter } from "./adapter";
import type {
  CreateTripInput,
  ScheduleDay,
  Trip,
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
  };
}
