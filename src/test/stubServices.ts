import { vi } from "vitest";
import type {
  Card,
  Category,
  Group,
  RouteEstimate,
  RoutePairQuery,
  ScheduleDay,
  Trip,
  TripSnapshot,
} from "../lib/domain/types";
import {
  haversineMeters,
  quantizeCoordE5,
  SAME_SPOT_THRESHOLD_METERS,
} from "../lib/domain/location";
import type {
  DesktopOperations,
  FrontendServices,
  ItineraryOperations,
  MapOperations,
  VaultPersistence,
} from "../lib/platform/adapter";

export type VaultHandlers = Partial<VaultPersistence>;
export type DesktopHandlers = Partial<DesktopOperations>;
export type ItineraryHandlers = Partial<ItineraryOperations>;
export type MapHandlers = Partial<MapOperations>;

export interface StubSnapshotInput {
  cards: Card[];
  groups: Group[];
  categories?: Category[];
  scheduleDays: ScheduleDay[];
}

export interface StubScenario {
  vaultPath?: string;
  trips?: Trip[];
  snapshots?: Record<string, StubSnapshotInput>;
  vault?: VaultHandlers;
  desktop?: DesktopHandlers;
  itinerary?: ItineraryHandlers;
  maps?: MapHandlers;
}

function clone<T>(value: T): T { return structuredClone(value); }
function missing(scope: string, method: string): never {
  throw new Error(`No ${scope} response configured for ${method}`);
}

function methodProxy<T extends object>(scope: string, handlers: Partial<T>): T {
  const target = { ...handlers } as Record<string, unknown>;
  return new Proxy(target, {
    get(record, property: string) {
      if (!(property in record)) record[property] = vi.fn(async () => missing(scope, property));
      const value = record[property];
      if (typeof value === "function" && !vi.isMockFunction(value)) record[property] = vi.fn(value as never);
      return record[property];
    },
  }) as T;
}

export function makeScheduleDays(trip: Trip): ScheduleDay[] {
  return Array.from({ length: trip.dayCount }, (_, sortOrder) => {
    const dayId = `${trip.id}-day-${sortOrder + 1}`;
    return {
      id: dayId, tripId: trip.id, sortOrder,
      sections: [{
        id: `${dayId}-all-day`, dayId, name: "All-Day", isDefaultAllDay: true,
        sortOrder: 0, entries: [],
      }],
    };
  });
}

export function makeDefaultCategories(tripId: string): Category[] {
  const now = "2026-01-01T00:00:00Z";
  return [
    { id: `${tripId}-cat-go`, tripId, name: "Places to Go", color: "sky", sortOrder: 0, createdAt: now, updatedAt: now },
    { id: `${tripId}-cat-eat`, tripId, name: "Places to Eat", color: "peach", sortOrder: 1, createdAt: now, updatedAt: now },
    { id: `${tripId}-cat-stay`, tripId, name: "Places to Stay", color: "lavender", sortOrder: 2, createdAt: now, updatedAt: now },
  ];
}

export function createStubServices(scenario: StubScenario = {}): FrontendServices {
  const trips = clone(scenario.trips ?? []);
  const snapshots = clone(scenario.snapshots ?? Object.fromEntries(trips.map((trip) => [
    trip.id, { cards: [], groups: [], categories: makeDefaultCategories(trip.id), scheduleDays: makeScheduleDays(trip) },
  ])));
  const snapshot = (tripId: string): TripSnapshot => {
    const found = snapshots[tripId];
    return clone({
      cards: found?.cards ?? [],
      groups: found?.groups ?? [],
      categories: found?.categories ?? [],
      scheduleDays: found?.scheduleDays ?? [],
    });
  };
  const reads: VaultHandlers = {
    getVaultPath: async () => scenario.vaultPath ?? "/Users/traveler/TripVault",
    listTrips: async () => clone(trips),
    getTripSnapshot: async (tripId) => snapshot(tripId),
    getTripScheduleDays: async (tripId) => snapshot(tripId).scheduleDays,
    listCategories: async (tripId) => snapshot(tripId).categories,
    listCards: async (tripId) => snapshot(tripId).cards,
    listGroups: async (tripId) => snapshot(tripId).groups,
  };
  return {
    vault: methodProxy("Vault", { ...reads, ...scenario.vault }),
    desktop: methodProxy("desktop", {
      openExternalUrl: async () => undefined,
      readClipboardText: async () => null,
      readClipboardImage: async () => null,
      pickImageFiles: async () => [],
      resolveImageSrc: (path: string) => path,
      onNativeFileDrop: () => () => {},
      onVaultChanged: () => () => {},
      ...scenario.desktop,
    }),
    itinerary: methodProxy("Itinerary", {
      saveItineraryHtml: async () => "/tmp/itinerary.html",
      printItineraryPdf: async () => undefined,
      ...scenario.itinerary,
    }),
    maps: methodProxy("Maps", {
      nativeMapSupported: false,
      searchLocations: async () => [],
      getCachedRoutes: async () => [],
      syncNativeMap: async () => undefined,
      hideNativeMap: async () => undefined,
      fitNativeMap: async () => undefined,
      focusNativeMapMarker: async () => undefined,
      onNativeMapEvent: () => () => {},
      resolveRoute: async (query: RoutePairQuery): Promise<RouteEstimate> => {
        const dist = haversineMeters(
          query.originLat,
          query.originLng,
          query.destLat,
          query.destLng,
        );
        const sameSpot = dist < SAME_SPOT_THRESHOLD_METERS;
        return {
          originLatE5: quantizeCoordE5(query.originLat),
          originLngE5: quantizeCoordE5(query.originLng),
          destLatE5: quantizeCoordE5(query.destLat),
          destLngE5: quantizeCoordE5(query.destLng),
          travelMode: query.travelMode,
          distanceMeters: sameSpot ? 0 : Math.round(dist),
          durationSeconds: sameSpot ? 0 : null,
          source: sameSpot ? "same_spot" : "straight_line_fallback",
          fetchedAt: null,
          polyline: null,
        };
      },
      ...scenario.maps,
    }),
  };
}
