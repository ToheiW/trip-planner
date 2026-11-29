import type {
  Card,
  CreateCardInput,
  CreateTripInput,
  ScheduleDay,
  Trip,
  UpdateCardInput,
  UpdateCardPositionInput,
  UpdateTripCameraInput,
  UpdateTripInput,
} from "../domain/types";

export interface PlatformAdapter {
  getVaultPath(): Promise<string>;
  listTrips(): Promise<Trip[]>;
  createTrip(input: CreateTripInput): Promise<Trip>;
  updateTrip(input: UpdateTripInput): Promise<Trip>;
  deleteTrip(tripId: string): Promise<void>;
  getTripScheduleDays(tripId: string): Promise<ScheduleDay[]>;
  updateTripCamera(input: UpdateTripCameraInput): Promise<Trip>;
  listCards(tripId: string): Promise<Card[]>;
  createCard(input: CreateCardInput): Promise<Card>;
  updateCard(input: UpdateCardInput): Promise<Card>;
  updateCardPosition(input: UpdateCardPositionInput): Promise<Card>;
  deleteCard(cardId: string): Promise<void>;
  openExternalUrl(url: string): Promise<void>;
  readClipboardText(): Promise<string | null>;
}
