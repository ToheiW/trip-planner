import type {
  CreateTripInput,
  ScheduleDay,
  Trip,
  UpdateTripInput,
} from "../domain/types";

export interface PlatformAdapter {
  getVaultPath(): Promise<string>;
  listTrips(): Promise<Trip[]>;
  createTrip(input: CreateTripInput): Promise<Trip>;
  updateTrip(input: UpdateTripInput): Promise<Trip>;
  deleteTrip(tripId: string): Promise<void>;
  getTripScheduleDays(tripId: string): Promise<ScheduleDay[]>;
}
