import { untrack } from "svelte";
import type {
  AttachImageBytesInput,
  AttachImageFileInput,
  CanvasCategoryFilter,
  Card,
  Category,
  CreateCardFromImageBytesInput,
  CreateCardFromImageFileInput,
  CreateCardInput,
  CreateCategoryInput,
  CreateGroupInput,
  CreateLinkedEntryInput,
  CreateStandaloneEntryInput,
  CreateTripInput,
  DeleteCardMode,
  DistanceUnit,
  Group,
  Location,
  LocationSearchRegion,
  LocationSearchResult,
  MapCategoryFilter,
  MapScopeFilter,
  MapStyle,
  MoveCardInput,
  MoveGroupInput,
  MoveScheduleEntryInput,
  RouteEstimate,
  RoutePairQuery,
  ScheduleDay,
  TravelLeg,
  TravelMode,
  Trip,
  TripSnapshot,
  UpdateCardImageFitInput,
  UpdateCardInput,
  UpdateCardPriceInput,
  UpdateCategoryInput,
  UpdateGroupInput,
  UpdateScheduleEntryInput,
  UpdateTripCameraInput,
  UpdateTripInput,
  WorkspaceTab,
} from "../domain/types";
import {
  computeScheduleBudget,
  DEFAULT_TRIP_CURRENCY,
  type DayBudgetSummary,
  type SectionBudgetSummary,
  type TripBudgetSummary,
} from "../domain/budget";
import {
  computeTripLocationRegion,
  computeTripTravelSummaries,
  DEFAULT_DISTANCE_UNIT,
  DEFAULT_TRAVEL_MODE,
  haversineMeters,
  resolveEffectiveEntryLocation,
  routeCacheKeyString,
  routeEstimateKey,
  SAME_SPOT_THRESHOLD_METERS,
} from "../domain/location";
import type { DayTravelSummary } from "../domain/types";
import { formatCardDayBadge } from "../domain/scheduleFormat";
import {
  clampCardImageHeight,
  clampCardWidth,
  clampGroupWrapWidth,
} from "../canvas/bounds";
import { parseClipboardContent } from "../canvas/clipboard";
import type { FrontendServices } from "../platform/adapter";

export interface MapSessionState {
  scopeFilter: MapScopeFilter;
  categoryFilter: MapCategoryFilter;
  mapStyle: MapStyle;
  panelCollapsed: boolean;
  selectedMarkerId: string | null;
  fittedKey: string | null;
  routesEnabledInAll: boolean;
  routesEnabledInDay: boolean;
  focusedLegId: string | null;
}

export interface PendingMapFocus {
  markerId: string;
  scopeFilter?: MapScopeFilter;
}

export interface CardScheduleSummary {
  badge: string | null;
  dayIndices: number[];
  entryCount: number;
  firstDayId: string | null;
  firstEntryId: string | null;
}

export type GroupChild =
  | { kind: "card"; card: Card }
  | { kind: "group"; group: Group };

export type UpdateTripResult =
  | { status: "updated"; trip: Trip }
  | {
      status: "needs_trim_confirmation";
      trimmedDayCount: number;
      affectedEntryCount: number;
    };

export type DeleteCardResult =
  | { status: "deleted" }
  | { status: "needs_delete_mode"; linkedEntryCount: number };

type PreviewTarget = {
  kind?: "position" | "resize" | "wrapWidth" | "move" | "reparent";
  targetGroupId?: string | null;
  targetParentGroupId?: string | null;
  targetIndex?: number | null;
  posX?: number | null;
  posY?: number | null;
};

export interface PreviewSession<T extends Card | Group> {
  readonly active: boolean;
  preview(patch: Partial<T>): void;
  cancel(): void;
  commit(target?: PreviewTarget): Promise<void>;
}

const IMAGE_EXTENSIONS = new Set([
  "png", "jpg", "jpeg", "webp", "gif", "heic", "heif", "bmp", "tiff",
  "tif", "avif", "svg",
]);

function getFileExtension(nameOrPath: string): string {
  const base = nameOrPath.split(/[\\/]/).pop() ?? nameOrPath;
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(dot + 1).toLowerCase() : "";
}

function replaceById<T extends { id: string }>(items: T[], replacement: T): T[] {
  return items.map((item) => (item.id === replacement.id ? replacement : item));
}

function round2(value: number): number {
  return Math.round(value * 100) / 100;
}

export class VaultState {
  vaultPath = $state("");
  trips = $state<Trip[]>([]);
  activeTripId = $state<string | null>(null);
  loading = $state(true);
  loadedTripId = $state<string | null>(null);
  errorMessage = $state<string | null>(null);

  cards = $state<Card[]>([]);
  groups = $state<Group[]>([]);
  categories = $state<Category[]>([]);
  scheduleDays = $state<ScheduleDay[]>([]);
  activeTab = $state<WorkspaceTab>("canvas");
  activeCanvasCategoryFilter = $state<CanvasCategoryFilter>(null);
  pendingCanvasFocusCardId = $state<string | null>(null);
  pendingMapFocus = $state<PendingMapFocus | null>(null);
  highlightedEntryId = $state<string | null>(null);
  routeCache = $state<Map<string, RouteEstimate>>(new Map());
  inFlightRouteKeys = $state<Set<string>>(new Set());

  private canvasCameraByTrip = new Map<string, { panX: number; panY: number; zoom: number }>();
  private mapSessionByTrip = new Map<string, MapSessionState>();

  private requestSequence = 0;
  private highlightTimer: ReturnType<typeof setTimeout> | null = null;
  private routeQueue: Array<{
    key: string;
    query: RoutePairQuery;
    scope: "schedule" | "canvas" | "map";
  }> = [];
  private queuedRouteKeys = new Set<string>();
  private failedRouteKeys = new Set<string>();
  private failedPolylineRouteKeys = new Set<string>();
  private pendingPolylineUpgrades = new Map<string, RoutePairQuery>();
  private activeRouteFetches = 0;
  private routeQueueTimer: ReturnType<typeof setTimeout> | null = null;
  private routeGeneration = 0;
  private static readonly MAX_CONCURRENT_ROUTES = 2;
  private previews = new Set<{ cancel(): void }>();
  private activeInlineEdits = new Set<string>();
  private unsubscribeVaultChanged: (() => void) | null = null;
  private externalReloadInFlight = false;
  private pendingExternalReload = false;
  private suppressingExternalFlush = false;
  private localMutationCount = 0;
  private mutationEpoch = 0;
  private disposed = false;

  constructor(readonly services: FrontendServices) {}

  get activeTrip(): Trip | null {
    return this.trips.find((trip) => trip.id === this.activeTripId) ?? null;
  }

  get defaultTravelMode(): TravelMode {
    return this.activeTrip?.defaultTravelMode ?? DEFAULT_TRAVEL_MODE;
  }

  get distanceUnit(): DistanceUnit {
    return this.activeTrip?.distanceUnit ?? DEFAULT_DISTANCE_UNIT;
  }

  get rootCards(): Card[] {
    return this.cards.filter((card) => card.groupId === null);
  }

  get rootGroups(): Group[] {
    return this.groups.filter((group) => group.parentGroupId === null);
  }

  get hasActiveInteraction(): boolean {
    return (
      this.previews.size > 0 ||
      this.activeInlineEdits.size > 0
    );
  }

  setInlineEditing(scope: string, active: boolean): void {
    const wasActive = this.activeInlineEdits.has(scope);
    if (active) {
      this.activeInlineEdits.add(scope);
      return;
    }
    if (!wasActive) return;
    this.activeInlineEdits.delete(scope);
    this.flushPendingExternalReload();
  }

  categoryMap = $derived.by((): Map<string, Category> => {
    return new Map(this.categories.map((category) => [category.id, category]));
  });

  budgetSummary = $derived.by((): TripBudgetSummary => {
    return computeScheduleBudget(
      this.scheduleDays,
      this.categories,
      this.activeTrip?.currency ?? DEFAULT_TRIP_CURRENCY,
      this.activeTrip?.budgetMinor ?? null,
    );
  });

  dayBudgetMap = $derived.by((): Map<string, DayBudgetSummary> => {
    return new Map(this.budgetSummary.days.map((day) => [day.dayId, day]));
  });

  sectionBudgetMap = $derived.by((): Map<string, SectionBudgetSummary> => {
    const map = new Map<string, SectionBudgetSummary>();
    for (const day of this.budgetSummary.days) {
      for (const section of day.sections) {
        map.set(section.sectionId, section);
      }
    }
    return map;
  });

  hasLocatedCards = $derived.by((): boolean => {
    return this.cards.some((card) => Boolean(card.location));
  });

  tripLocationRegion = $derived.by((): LocationSearchRegion | null => {
    const locations: Location[] = [];
    for (const card of this.cards) {
      if (card.location) locations.push(card.location);
    }
    for (const day of this.scheduleDays) {
      for (const section of day.sections) {
        for (const entry of section.entries) {
          if (entry.cardId === null && entry.location) {
            locations.push(entry.location);
          }
        }
      }
    }
    return computeTripLocationRegion(locations);
  });

  dayTravelSummaryMap = $derived.by((): Map<string, DayTravelSummary> => {
    const summaries = computeTripTravelSummaries(
      this.scheduleDays,
      this.defaultTravelMode,
      this.routeCache,
    );
    return new Map(summaries.map((summary) => [summary.dayId, summary]));
  });

  scheduleTravelLegsMap = $derived.by((): Map<string, TravelLeg> => {
    const map = new Map<string, TravelLeg>();
    for (const summary of this.dayTravelSummaryMap.values()) {
      for (const leg of summary.legs) {
        map.set(leg.toEntryId, leg);
      }
    }
    return map;
  });

  getRouteEstimate(
    origin: Location,
    destination: Location,
    mode: TravelMode = this.defaultTravelMode,
  ): RouteEstimate | null {
    const key = routeCacheKeyString(
      origin.latitude,
      origin.longitude,
      destination.latitude,
      destination.longitude,
      mode,
    );
    return this.routeCache.get(key) ?? null;
  }

  isRouteResolving(
    origin: Location,
    destination: Location,
    mode: TravelMode = this.defaultTravelMode,
  ): boolean {
    const key = routeCacheKeyString(
      origin.latitude,
      origin.longitude,
      destination.latitude,
      destination.longitude,
      mode,
    );
    return this.inFlightRouteKeys.has(key);
  }

  searchLocations(
    query: string,
    region: LocationSearchRegion | null = this.tripLocationRegion,
  ): Promise<LocationSearchResult[]> {
    if (!this.services.maps) return Promise.resolve([]);
    return this.services.maps.searchLocations(query, region);
  }

  private static wantsPolylineForQuery(query: RoutePairQuery): boolean {
    return Boolean(query.includePolyline) && query.travelMode !== "transit";
  }

  private static hasPolyline(estimate: RouteEstimate | undefined): boolean {
    return Boolean(estimate && Array.isArray(estimate.polyline) && estimate.polyline.length >= 2);
  }

  private static isCacheSatisfied(
    cached: RouteEstimate | undefined,
    wantsPolyline: boolean,
  ): boolean {
    if (!cached || cached.source === "straight_line_fallback") return false;
    if (wantsPolyline) return VaultState.hasPolyline(cached);
    return true;
  }

  private static mergeRouteEstimate(
    existing: RouteEstimate | undefined,
    incoming: RouteEstimate,
  ): RouteEstimate {
    if (VaultState.hasPolyline(existing) && !VaultState.hasPolyline(incoming)) {
      return { ...incoming, polyline: existing!.polyline };
    }
    return incoming;
  }

  async hydrateCachedRoutes(queries: readonly RoutePairQuery[]): Promise<void> {
    if (!this.services.maps || this.disposed || queries.length === 0) return;

    const toFetch: RoutePairQuery[] = [];
    const seen = new Set<string>();
    for (const query of queries) {
      const dist = haversineMeters(
        query.originLat,
        query.originLng,
        query.destLat,
        query.destLng,
      );
      if (dist < SAME_SPOT_THRESHOLD_METERS) continue;
      const key = routeCacheKeyString(
        query.originLat,
        query.originLng,
        query.destLat,
        query.destLng,
        query.travelMode,
      );
      if (seen.has(key)) continue;
      seen.add(key);
      const cached = this.routeCache.get(key);
      if (cached && cached.source !== "straight_line_fallback") continue;
      if (VaultState.wantsPolylineForQuery(query) && this.failedPolylineRouteKeys.has(key)) continue;
      toFetch.push(query);
    }

    if (toFetch.length === 0) return;

    const generation = this.routeGeneration;
    try {
      const hits = await this.services.maps.getCachedRoutes(toFetch);
      if (this.disposed || generation !== this.routeGeneration) return;
      if (hits.length > 0) {
        let changed = false;
        const nextCache = new Map(this.routeCache);
        for (const est of hits) {
          const estKey = routeEstimateKey(est);
          const prev = nextCache.get(estKey);
          const merged = VaultState.mergeRouteEstimate(prev, est);
          if (
            !prev ||
            prev.source !== merged.source ||
            prev.distanceMeters !== merged.distanceMeters ||
            prev.durationSeconds !== merged.durationSeconds ||
            VaultState.hasPolyline(prev) !== VaultState.hasPolyline(merged)
          ) {
            nextCache.set(estKey, merged);
            changed = true;
          }
        }
        if (changed) {
          this.routeCache = nextCache;
        }
      }
    } catch {
      // Fall back quietly to straight-line estimates if cache hydration fails.
    }
  }

  clearCanvasRouteQueue(): void {
    if (this.routeQueue.length > 0) {
      const remaining: typeof this.routeQueue = [];
      for (const item of this.routeQueue) {
        if (item.scope === "canvas") {
          this.queuedRouteKeys.delete(item.key);
        } else {
          remaining.push(item);
        }
      }
      this.routeQueue = remaining;
    }
    if (this.routeQueue.length === 0 && this.routeQueueTimer) {
      clearTimeout(this.routeQueueTimer);
      this.routeQueueTimer = null;
    }
  }

  replaceCanvasRouteQueue(
    queries: readonly RoutePairQuery[],
    options: { debounceMs?: number } = {},
  ): void {
    this.clearCanvasRouteQueue();
    if (!this.services.maps || this.disposed || queries.length === 0) return;
    this.enqueueRoutes(queries, "canvas", {
      priority: "high",
      debounceMs: options.debounceMs ?? 0,
    });
  }

  queueRouteResolutions(
    queries: readonly RoutePairQuery[],
    options: { priority?: "high" | "normal"; debounceMs?: number } = {},
  ): void {
    this.enqueueRoutes(queries, "schedule", options);
  }

  private enqueueRoutes(
    queries: readonly RoutePairQuery[],
    scope: "schedule" | "canvas" | "map",
    options: { priority?: "high" | "normal"; debounceMs?: number } = {},
  ): void {
    if (!this.services.maps || this.disposed || queries.length === 0) return;

    const priority = options.priority ?? "normal";
    const toAdd: Array<{
      key: string;
      query: RoutePairQuery;
      scope: "schedule" | "canvas" | "map";
    }> = [];
    let promoted = false;

    for (const query of queries) {
      const dist = haversineMeters(
        query.originLat,
        query.originLng,
        query.destLat,
        query.destLng,
      );
      if (dist < SAME_SPOT_THRESHOLD_METERS) continue;

      const key = routeCacheKeyString(
        query.originLat,
        query.originLng,
        query.destLat,
        query.destLng,
        query.travelMode,
      );
      const wantsPolyline = VaultState.wantsPolylineForQuery(query);
      const cached = this.routeCache.get(key);
      if (VaultState.isCacheSatisfied(cached, wantsPolyline)) continue;
      if (wantsPolyline) {
        if (this.failedPolylineRouteKeys.has(key)) continue;
        if (!cached && this.failedRouteKeys.has(key)) continue;
      } else if (this.failedRouteKeys.has(key)) {
        continue;
      }
      if (this.inFlightRouteKeys.has(key)) {
        if (wantsPolyline) {
          this.pendingPolylineUpgrades.set(key, { ...query, includePolyline: true });
        }
        continue;
      }
      if (this.queuedRouteKeys.has(key)) {
        const idx = this.routeQueue.findIndex((item) => item.key === key);
        if (idx >= 0) {
          if (wantsPolyline && !this.routeQueue[idx].query.includePolyline) {
            this.routeQueue[idx] = {
              ...this.routeQueue[idx],
              query: { ...this.routeQueue[idx].query, includePolyline: true },
            };
          }
          if (priority === "high" && idx > 0) {
            const [item] = this.routeQueue.splice(idx, 1);
            this.routeQueue.unshift(item);
            promoted = true;
          }
        }
        continue;
      }

      this.queuedRouteKeys.add(key);
      toAdd.push({ key, query, scope });
    }

    if (toAdd.length > 0) {
      if (priority === "high") {
        this.routeQueue.unshift(...toAdd);
      } else {
        this.routeQueue.push(...toAdd);
      }
    }

    if (this.routeQueue.length === 0) return;

    const debounceMs = options.debounceMs ?? 0;
    if (debounceMs > 0) {
      if (toAdd.length > 0 || promoted || this.routeQueueTimer === null) {
        if (this.routeQueueTimer) clearTimeout(this.routeQueueTimer);
        this.routeQueueTimer = setTimeout(() => {
          this.routeQueueTimer = null;
          this.pumpRouteQueue();
        }, debounceMs);
      }
    } else {
      this.pumpRouteQueue();
    }
  }

  private pumpRouteQueue(): void {
    if (this.disposed || !this.services.maps) return;
    if (this.previews.size > 0) return;

    const maps = this.services.maps;
    const generation = this.routeGeneration;

    while (
      this.activeRouteFetches < VaultState.MAX_CONCURRENT_ROUTES &&
      this.routeQueue.length > 0
    ) {
      const next = this.routeQueue.shift();
      if (!next) break;
      this.queuedRouteKeys.delete(next.key);

      const wantsPolyline = VaultState.wantsPolylineForQuery(next.query);
      const cached = this.routeCache.get(next.key);
      const failedAlready = wantsPolyline
        ? this.failedPolylineRouteKeys.has(next.key) ||
          (!cached && this.failedRouteKeys.has(next.key))
        : this.failedRouteKeys.has(next.key);
      if (
        VaultState.isCacheSatisfied(cached, wantsPolyline) ||
        failedAlready ||
        this.inFlightRouteKeys.has(next.key)
      ) {
        continue;
      }

      this.activeRouteFetches += 1;
      if (wantsPolyline) {
        this.pendingPolylineUpgrades.delete(next.key);
      }
      const nextInFlight = new Set(this.inFlightRouteKeys);
      nextInFlight.add(next.key);
      this.inFlightRouteKeys = nextInFlight;

      void maps
        .resolveRoute(next.query)
        .then((estimate) => {
          if (this.disposed || generation !== this.routeGeneration) return;
          if (estimate.source === "straight_line_fallback") {
            this.failedRouteKeys.add(next.key);
            if (wantsPolyline) {
              this.failedPolylineRouteKeys.add(next.key);
            }
          } else {
            if (wantsPolyline && !VaultState.hasPolyline(estimate)) {
              this.failedPolylineRouteKeys.add(next.key);
            }
            const nextCache = new Map(this.routeCache);
            const estKey = routeEstimateKey(estimate);
            nextCache.set(estKey, VaultState.mergeRouteEstimate(nextCache.get(estKey), estimate));
            this.routeCache = nextCache;
          }
        })
        .catch(() => {
          if (this.disposed || generation !== this.routeGeneration) return;
          if (wantsPolyline) {
            this.failedPolylineRouteKeys.add(next.key);
            if (!this.routeCache.get(next.key)) {
              this.failedRouteKeys.add(next.key);
            }
          } else {
            this.failedRouteKeys.add(next.key);
          }
        })
        .finally(() => {
          if (generation === this.routeGeneration) {
            this.activeRouteFetches = Math.max(0, this.activeRouteFetches - 1);
            const cleaned = new Set(this.inFlightRouteKeys);
            cleaned.delete(next.key);
            this.inFlightRouteKeys = cleaned;
            const pendingUpgrade = this.pendingPolylineUpgrades.get(next.key);
            if (pendingUpgrade) {
              this.pendingPolylineUpgrades.delete(next.key);
              if (
                !this.disposed &&
                !VaultState.hasPolyline(this.routeCache.get(next.key)) &&
                !this.failedPolylineRouteKeys.has(next.key) &&
                !this.failedRouteKeys.has(next.key)
              ) {
                this.enqueueRoutes([pendingUpgrade], "map", { priority: "high" });
                return;
              }
            }
            if (!this.disposed) {
              this.pumpRouteQueue();
            }
          }
        });
    }
  }

  private collectDayRouteQueries(
    day: ScheduleDay,
    includePolyline = false,
  ): RoutePairQuery[] {
    const queries: RoutePairQuery[] = [];
    const defaultMode = this.defaultTravelMode;
    let prev: Location | null = null;
    for (const section of day.sections) {
      for (const entry of section.entries) {
        const loc = resolveEffectiveEntryLocation(entry);
        if (!loc) continue;
        if (prev) {
          const dist = haversineMeters(
            prev.latitude,
            prev.longitude,
            loc.latitude,
            loc.longitude,
          );
          if (dist >= SAME_SPOT_THRESHOLD_METERS) {
            const travelMode = entry.travelModeOverride ?? defaultMode;
            const query: RoutePairQuery = {
              originLat: prev.latitude,
              originLng: prev.longitude,
              destLat: loc.latitude,
              destLng: loc.longitude,
              travelMode,
            };
            if (includePolyline && travelMode !== "transit") {
              query.includePolyline = true;
            }
            queries.push(query);
          }
        }
        prev = loc;
      }
    }
    return queries;
  }

  private collectScheduleRouteQueries(): RoutePairQuery[] {
    const queries: RoutePairQuery[] = [];
    for (const day of this.scheduleDays) {
      queries.push(...this.collectDayRouteQueries(day, false));
    }
    return queries;
  }

  async hydrateDayRoutePolylines(
    dayId: string,
    options: { resolveMissing?: boolean } = {},
  ): Promise<void> {
    if (!this.services.maps || this.disposed) return;
    const day = this.scheduleDays.find((d) => d.id === dayId);
    if (!day) return;
    const queries = this.collectDayRouteQueries(day, true);
    if (queries.length === 0) return;

    const generation = this.routeGeneration;
    await this.hydrateCachedRoutes(queries);

    if (
      options.resolveMissing !== false &&
      !this.disposed &&
      generation === this.routeGeneration
    ) {
      this.enqueueRoutes(queries, "map", { priority: "high" });
    }
  }

  async hydrateAllDayRoutePolylines(
    options: { resolveMissing?: boolean } = {},
  ): Promise<void> {
    if (!this.services.maps || this.disposed) return;
    const queries: RoutePairQuery[] = [];
    for (const day of this.scheduleDays) {
      queries.push(...this.collectDayRouteQueries(day, true));
    }
    if (queries.length === 0) return;

    const generation = this.routeGeneration;
    await this.hydrateCachedRoutes(queries);

    if (
      options.resolveMissing !== false &&
      !this.disposed &&
      generation === this.routeGeneration
    ) {
      this.enqueueRoutes(queries, "map", { priority: "normal" });
    }
  }

  async hydrateTripRoutes(options: { resolveMissing?: boolean } = {}): Promise<void> {
    if (!this.services.maps || this.disposed) return;
    const queries = this.collectScheduleRouteQueries();
    if (queries.length === 0) return;

    const generation = this.routeGeneration;
    await this.hydrateCachedRoutes(queries);

    if (options.resolveMissing !== false && !this.disposed && generation === this.routeGeneration) {
      this.queueRouteResolutions(queries, { priority: "normal" });
    }
  }

  private resetRouteState(): void {
    this.routeGeneration += 1;
    if (this.routeQueueTimer) {
      clearTimeout(this.routeQueueTimer);
      this.routeQueueTimer = null;
    }
    this.routeQueue = [];
    this.queuedRouteKeys.clear();
    this.failedRouteKeys.clear();
    this.failedPolylineRouteKeys.clear();
    this.pendingPolylineUpgrades.clear();
    this.activeRouteFetches = 0;
    this.routeCache = new Map();
    this.inFlightRouteKeys = new Set();
  }

  cardScheduleMap = $derived.by((): Map<string, CardScheduleSummary> => {
    const entries = new Map<string, { days: number[]; count: number; dayId: string; entryId: string }>();
    this.scheduleDays.forEach((day, dayIndex) => {
      for (const section of day.sections) {
        for (const entry of section.entries) {
          if (!entry.cardId) continue;
          const current = entries.get(entry.cardId);
          if (current) {
            current.days.push(dayIndex);
            current.count += 1;
          } else {
            entries.set(entry.cardId, {
              days: [dayIndex], count: 1, dayId: day.id, entryId: entry.id,
            });
          }
        }
      }
    });
    return new Map(Array.from(entries, ([cardId, value]) => [cardId, {
      badge: formatCardDayBadge(value.days),
      dayIndices: Array.from(new Set(value.days)).sort((a, b) => a - b),
      entryCount: value.count,
      firstDayId: value.dayId,
      firstEntryId: value.entryId,
    }]));
  });

  childrenByGroup = $derived.by((): Map<string, GroupChild[]> => {
    const indexed = new Map<string, Array<{ child: GroupChild; order: number }>>();
    const add = (id: string, child: GroupChild, order: number) => {
      const list = indexed.get(id) ?? [];
      list.push({ child, order });
      indexed.set(id, list);
    };
    for (const card of this.cards) if (card.groupId) add(card.groupId, { kind: "card", card }, card.sortOrder);
    for (const group of this.groups) if (group.parentGroupId) add(group.parentGroupId, { kind: "group", group }, group.sortOrder);
    return new Map(Array.from(indexed, ([groupId, list]) => [
      groupId,
      list.sort((a, b) => a.order - b.order).map(({ child }) => child),
    ]));
  });

  childrenOfGroup(groupId: string): GroupChild[] {
    return this.childrenByGroup.get(groupId) ?? [];
  }

  async load(): Promise<void> {
    const sequence = ++this.requestSequence;
    this.disposed = false;
    this.ensureVaultChangeSubscription();
    this.loading = true;
    try {
      const [path, trips] = await Promise.all([
        this.services.vault.getVaultPath(),
        this.services.vault.listTrips(),
      ]);
      if (sequence !== this.requestSequence || this.disposed) return;
      const firstTripId = trips[0]?.id ?? null;
      this.activeTripId = firstTripId;
      if (firstTripId) await this.loadActiveTrip(firstTripId, sequence);
      else this.clearActiveTripState();
      if (sequence !== this.requestSequence || this.disposed) return;
      this.vaultPath = path;
      this.trips = trips;
    } finally {
      if (sequence === this.requestSequence && !this.disposed) {
        this.loading = false;
        this.flushPendingExternalReload();
      }
    }
  }

  private ensureVaultChangeSubscription(): void {
    if (this.unsubscribeVaultChanged !== null) return;
    this.unsubscribeVaultChanged =
      this.services.desktop.onVaultChanged?.(() => {
        this.handleExternalVaultChange();
      }) ?? null;
  }

  private beginLocalMutation(): () => void {
    this.localMutationCount += 1;
    this.mutationEpoch += 1;
    let ended = false;
    return () => {
      if (ended) return;
      ended = true;
      this.localMutationCount -= 1;
      this.mutationEpoch += 1;
      this.flushPendingExternalReload();
    };
  }

  private handleExternalVaultChange(): void {
    if (this.disposed) return;
    if (
      this.loading ||
      this.externalReloadInFlight ||
      this.hasActiveInteraction ||
      this.localMutationCount > 0
    ) {
      this.pendingExternalReload = true;
      return;
    }
    void this.reloadFromExternalChange();
  }

  private flushPendingExternalReload(): void {
    untrack(() => {
      if (
        !this.pendingExternalReload ||
        this.disposed ||
        this.loading ||
        this.externalReloadInFlight ||
        this.suppressingExternalFlush ||
        this.hasActiveInteraction ||
        this.localMutationCount > 0
      ) {
        return;
      }
      this.pendingExternalReload = false;
      void this.reloadFromExternalChange();
    });
  }

  private async reloadFromExternalChange(): Promise<void> {
    if (this.disposed || this.externalReloadInFlight) return;
    const sequence = this.requestSequence;
    const startEpoch = this.mutationEpoch;
    this.externalReloadInFlight = true;
    try {
      const trips = await this.services.vault.listTrips();
      if (sequence !== this.requestSequence || this.disposed) return;
      if (
        this.hasActiveInteraction ||
        this.localMutationCount > 0 ||
        this.mutationEpoch !== startEpoch
      ) {
        this.pendingExternalReload = true;
        return;
      }

      const currentActiveTripId = this.activeTripId;
      if (currentActiveTripId && trips.some((trip) => trip.id === currentActiveTripId)) {
        let snapshot: TripSnapshot;
        try {
          snapshot = await this.services.vault.getTripSnapshot(currentActiveTripId);
        } catch (snapshotError) {
          if (sequence !== this.requestSequence || this.disposed || this.activeTripId !== currentActiveTripId) {
            return;
          }
          if (
            this.hasActiveInteraction ||
            this.localMutationCount > 0 ||
            this.mutationEpoch !== startEpoch
          ) {
            this.pendingExternalReload = true;
            return;
          }
          const latestTrips = await this.services.vault.listTrips();
          if (sequence !== this.requestSequence || this.disposed) return;
          if (
            this.hasActiveInteraction ||
            this.localMutationCount > 0 ||
            this.mutationEpoch !== startEpoch
          ) {
            this.pendingExternalReload = true;
            return;
          }
          if (!latestTrips.some((trip) => trip.id === currentActiveTripId)) {
            this.trips = latestTrips;
            await this.selectTrip(latestTrips[0]?.id ?? null);
            return;
          }
          throw snapshotError;
        }
        if (sequence !== this.requestSequence || this.disposed || this.activeTripId !== currentActiveTripId) {
          return;
        }
        if (
          this.hasActiveInteraction ||
          this.localMutationCount > 0 ||
          this.mutationEpoch !== startEpoch
        ) {
          this.pendingExternalReload = true;
          return;
        }
        this.trips = trips;
        this.cards = snapshot.cards;
        this.groups = snapshot.groups;
        this.categories = snapshot.categories ?? [];
        this.scheduleDays = snapshot.scheduleDays;
        this.loadedTripId = currentActiveTripId;
        void this.hydrateTripRoutes();
        if (
          this.activeCanvasCategoryFilter === "uncategorized" &&
          !this.cards.some((card) => card.categoryId === null)
        ) {
          this.activeCanvasCategoryFilter = null;
        } else if (
          this.activeCanvasCategoryFilter !== null &&
          this.activeCanvasCategoryFilter !== "uncategorized" &&
          !this.categories.some((category) => category.id === this.activeCanvasCategoryFilter)
        ) {
          this.activeCanvasCategoryFilter = null;
        }
      } else {
        this.trips = trips;
        const fallbackTripId = trips[0]?.id ?? null;
        if (fallbackTripId !== this.activeTripId) {
          await this.selectTrip(fallbackTripId);
        } else if (fallbackTripId === null) {
          this.clearActiveTripState();
        }
      }
    } catch (error) {
      if (!this.disposed) this.reportError(error);
    } finally {
      this.externalReloadInFlight = false;
      this.flushPendingExternalReload();
    }
  }

  async selectTrip(tripId: string | null): Promise<void> {
    if (tripId === this.activeTripId && tripId === this.loadedTripId) return;
    const sequence = ++this.requestSequence;
    this.cancelPreviews();
    this.clearHighlight();
    this.activeTripId = tripId;
    this.clearActiveTripState();
    if (tripId) await this.loadActiveTrip(tripId, sequence);
    if (sequence === this.requestSequence && !this.disposed) {
      this.flushPendingExternalReload();
    }
  }

  private async loadActiveTrip(tripId: string, sequence = ++this.requestSequence): Promise<void> {
    let snapshot: TripSnapshot;
    try {
      snapshot = await this.services.vault.getTripSnapshot(tripId);
    } catch (error) {
      if (sequence !== this.requestSequence || this.disposed || this.activeTripId !== tripId) return;
      throw error;
    }
    if (sequence !== this.requestSequence || this.disposed || this.activeTripId !== tripId) return;
    this.cards = snapshot.cards;
    this.groups = snapshot.groups;
    this.categories = snapshot.categories ?? [];
    this.scheduleDays = snapshot.scheduleDays;
    this.loadedTripId = tripId;
    void this.hydrateTripRoutes();
  }

  private clearActiveTripState(): void {
    this.resetRouteState();
    this.cards = [];
    this.groups = [];
    this.categories = [];
    this.scheduleDays = [];
    this.loadedTripId = null;
    this.activeCanvasCategoryFilter = null;
    this.pendingCanvasFocusCardId = null;
    this.pendingMapFocus = null;
  }

  async reloadSchedule(tripId = this.activeTripId): Promise<void> {
    if (!tripId) { this.scheduleDays = []; return; }
    const sequence = this.requestSequence;
    const days = await this.services.vault.getTripScheduleDays(tripId);
    if (sequence !== this.requestSequence || tripId !== this.activeTripId) return;
    this.scheduleDays = days;
    void this.hydrateTripRoutes();
  }

  async reloadCanvas(tripId = this.activeTripId): Promise<void> {
    if (!tripId) { this.cards = []; this.groups = []; return; }
    const sequence = this.requestSequence;
    const [cards, groups] = await Promise.all([
      this.services.vault.listCards(tripId), this.services.vault.listGroups(tripId),
    ]);
    if (sequence !== this.requestSequence || tripId !== this.activeTripId) return;
    this.cards = cards;
    this.groups = groups;
  }

  async createTrip(input: CreateTripInput): Promise<Trip> {
    const endMutation = this.beginLocalMutation();
    try {
      const trip = await this.services.vault.createTrip(input);
      this.trips = [trip, ...this.trips];
      await this.selectTrip(trip.id);
      return trip;
    } finally {
      endMutation();
    }
  }

  async updateTrip(input: UpdateTripInput): Promise<UpdateTripResult> {
    const title = input.title.trim();
    if (!title) throw new Error("Trip title cannot be empty");
    const dayCount = input.dayCount ?? this.trips.find((trip) => trip.id === input.id)?.dayCount ?? 1;
    if (dayCount < 1) throw new Error("Trip must have at least 1 day");
    const existing = this.trips.find((trip) => trip.id === input.id);
    if (existing && dayCount < existing.dayCount && !input.trimMode) {
      const affected = this.scheduleDays.slice(dayCount).reduce(
        (sum, day) => sum + day.sections.reduce((sectionSum, section) => sectionSum + section.entries.length, 0), 0,
      );
      if (affected > 0) return {
        status: "needs_trim_confirmation",
        trimmedDayCount: existing.dayCount - dayCount,
        affectedEntryCount: affected,
      };
    }
    const endMutation = this.beginLocalMutation();
    try {
      const trip = await this.services.vault.updateTrip({ ...input, title, dayCount });
      this.trips = replaceById(this.trips, trip);
      if (trip.id === this.activeTripId) await this.reloadSchedule(trip.id);
      return { status: "updated", trip };
    } finally {
      endMutation();
    }
  }

  async deleteTrip(tripId: string): Promise<void> {
    const endMutation = this.beginLocalMutation();
    try {
      await this.services.vault.deleteTrip(tripId);
      this.canvasCameraByTrip.delete(tripId);
      this.mapSessionByTrip.delete(tripId);
      this.trips = this.trips.filter((trip) => trip.id !== tripId);
      if (this.activeTripId === tripId) await this.selectTrip(this.trips[0]?.id ?? null);
    } finally {
      endMutation();
    }
  }

  async updateTripCamera(input: UpdateTripCameraInput): Promise<Trip> {
    this.canvasCameraByTrip.set(input.tripId, {
      panX: input.cameraX,
      panY: input.cameraY,
      zoom: input.cameraZoom,
    });
    const endMutation = this.beginLocalMutation();
    try {
      const trip = await this.services.vault.updateTripCamera(input);
      this.trips = replaceById(this.trips, trip);
      return trip;
    } finally {
      endMutation();
    }
  }

  getCachedCanvasCamera(tripId: string): { panX: number; panY: number; zoom: number } | null {
    return this.canvasCameraByTrip.get(tripId) ?? null;
  }

  setCachedCanvasCamera(
    tripId: string,
    camera: { panX: number; panY: number; zoom: number },
  ): void {
    this.canvasCameraByTrip.set(tripId, { ...camera });
  }

  getMapSession(tripId: string): MapSessionState {
    const existing = this.mapSessionByTrip.get(tripId);
    if (existing) return existing;
    return {
      scopeFilter: "all",
      categoryFilter: null,
      mapStyle: "standard",
      panelCollapsed: false,
      selectedMarkerId: null,
      fittedKey: null,
      routesEnabledInAll: false,
      routesEnabledInDay: true,
      focusedLegId: null,
    };
  }

  setMapSession(tripId: string, patch: Partial<MapSessionState>): MapSessionState {
    const next: MapSessionState = {
      ...this.getMapSession(tripId),
      ...patch,
    };
    this.mapSessionByTrip.set(tripId, next);
    return next;
  }

  setActiveTab(tab: WorkspaceTab): void {
    this.activeTab = tab;
  }

  toggleActiveTab(): void {
    if (this.activeTab === "canvas") this.activeTab = "schedule";
    else if (this.activeTab === "schedule") this.activeTab = "map";
    else this.activeTab = "canvas";
  }

  setCanvasCategoryFilter(filter: CanvasCategoryFilter): void {
    this.activeCanvasCategoryFilter = filter;
  }

  async createCategory(input: CreateCategoryInput): Promise<Category> {
    const endMutation = this.beginLocalMutation();
    try {
      const category = await this.services.vault.createCategory(input);
      if (category.tripId === this.activeTripId) {
        this.categories = [...this.categories, category];
      }
      return category;
    } finally {
      endMutation();
    }
  }

  async updateCategory(input: UpdateCategoryInput): Promise<Category> {
    const endMutation = this.beginLocalMutation();
    try {
      const category = await this.services.vault.updateCategory(input);
      this.categories = replaceById(this.categories, category);
      return category;
    } finally {
      endMutation();
    }
  }

  async deleteCategory(categoryId: string): Promise<void> {
    const endMutation = this.beginLocalMutation();
    try {
      const affectedLinked = this.cards.some(
        (card) => card.categoryId === categoryId && this.cardScheduleMap.has(card.id),
      );
      const affectedStandalone = this.scheduleDays.some((day) =>
        day.sections.some((section) =>
          section.entries.some((entry) => entry.cardId === null && entry.categoryId === categoryId),
        ),
      );
      await this.services.vault.deleteCategory(categoryId);
      this.categories = this.categories.filter((category) => category.id !== categoryId);
      this.cards = this.cards.map((card) =>
        card.categoryId === categoryId ? { ...card, categoryId: null } : card,
      );
      if (this.activeCanvasCategoryFilter === categoryId) {
        this.activeCanvasCategoryFilter = null;
      }
      if (affectedLinked || affectedStandalone) await this.reloadSchedule();
    } finally {
      endMutation();
    }
  }

  setCardCategory(cardId: string, categoryId: string | null): Promise<Card> {
    return this.replaceCardAndSync(
      () => this.services.vault.updateCardCategory({ cardId, categoryId }),
      cardId,
    );
  }

  updateCardPrice(input: UpdateCardPriceInput): Promise<Card> {
    return this.replaceCardAndSync(
      () => this.services.vault.updateCardPrice(input),
      input.cardId,
    );
  }

  async updateCardLocation(
    cardId: string,
    location: Location | null,
    options: { autoFillTitle?: boolean } = {},
  ): Promise<Card> {
    const existing = this.cards.find((candidate) => candidate.id === cardId);
    const shouldAutoFill =
      Boolean(options.autoFillTitle) &&
      location !== null &&
      existing !== undefined &&
      (!existing.title || !existing.title.trim());

    if (shouldAutoFill && existing) {
      return this.updateCard({
        id: cardId,
        title: location.name,
        notes: existing.notes,
        sourceUrl: existing.sourceUrl,
        location,
      });
    }

    return this.replaceCardAndSync(
      () => this.services.vault.updateCardLocation({ cardId, location }),
      cardId,
    );
  }

  async updateScheduleEntryTravelMode(
    entryId: string,
    travelModeOverride: TravelMode | null,
  ): Promise<void> {
    const end = this.beginLocalMutation();
    try {
      await this.services.vault.updateScheduleEntryTravelMode({
        entryId,
        travelModeOverride,
      });
      await this.reloadSchedule();
    } finally {
      end();
    }
  }

  async setTripDefaultTravelMode(mode: TravelMode): Promise<Trip | null> {
    const trip = this.activeTrip;
    if (!trip) return null;
    if (this.defaultTravelMode === mode) return trip;
    const result = await this.updateTrip({
      id: trip.id,
      title: trip.title,
      startDate: trip.startDate,
      dayCount: trip.dayCount,
      currency: trip.currency,
      budgetMinor: trip.budgetMinor,
      defaultTravelMode: mode,
      distanceUnit: trip.distanceUnit,
    });
    return result.status === "updated" ? result.trip : null;
  }

  async addDay(tripId = this.requireTripId()): Promise<ScheduleDay> {
    const endMutation = this.beginLocalMutation();
    try {
      const day = await this.services.vault.addDay(tripId);
      if (tripId === this.activeTripId) {
        this.scheduleDays = [...this.scheduleDays, day];
        const nextCount = this.scheduleDays.length;
        this.trips = this.trips.map((trip) =>
          trip.id === tripId ? { ...trip, dayCount: nextCount } : trip,
        );
      } else {
        this.trips = this.trips.map((trip) =>
          trip.id === tripId ? { ...trip, dayCount: trip.dayCount + 1 } : trip,
        );
      }
      return day;
    } finally {
      endMutation();
    }
  }

  async createCard(input: CreateCardInput): Promise<Card> {
    const endMutation = this.beginLocalMutation();
    try {
      const card = await this.services.vault.createCard(input);
      if (input.tripId === this.activeTripId) this.cards = [...this.cards, card];
      return card;
    } finally {
      endMutation();
    }
  }

  async updateCard(input: UpdateCardInput): Promise<Card> {
    const endMutation = this.beginLocalMutation();
    try {
      const linked = this.cardScheduleMap.has(input.id);
      const card = await this.services.vault.updateCard(input);
      this.cards = replaceById(this.cards, card);
      if (linked) await this.reloadSchedule();
      return card;
    } finally {
      endMutation();
    }
  }

  private async replaceCardAndSync(fn: () => Promise<Card>, cardId: string): Promise<Card> {
    const endMutation = this.beginLocalMutation();
    try {
      const linked = this.cardScheduleMap.has(cardId);
      const card = await fn();
      this.cards = replaceById(this.cards, card);
      if (linked) await this.reloadSchedule();
      return card;
    } finally {
      endMutation();
    }
  }

  attachImageBytes(input: AttachImageBytesInput): Promise<Card> {
    return this.replaceCardAndSync(() => this.services.vault.attachImageBytesToCard(input), input.cardId);
  }

  attachImageFile(input: AttachImageFileInput): Promise<Card> {
    return this.replaceCardAndSync(() => this.services.vault.attachImageFileToCard(input), input.cardId);
  }

  updateCardImageFit(input: UpdateCardImageFitInput): Promise<Card> {
    return this.replaceCardAndSync(() => this.services.vault.updateCardImageFit(input), input.id);
  }

  async createCardFromImageBytes(input: CreateCardFromImageBytesInput): Promise<Card> {
    const endMutation = this.beginLocalMutation();
    try {
      const card = await this.services.vault.createCardFromImageBytes(input);
      this.cards = [...this.cards, card];
      return card;
    } finally {
      endMutation();
    }
  }

  async createCardFromImageFile(input: CreateCardFromImageFileInput): Promise<Card> {
    const endMutation = this.beginLocalMutation();
    try {
      const card = await this.services.vault.createCardFromImageFile(input);
      this.cards = [...this.cards, card];
      return card;
    } finally {
      endMutation();
    }
  }

  async pasteFromClipboard(selectedCardId: string | null, position: { x: number; y: number }): Promise<Card | null> {
    const image = await this.services.desktop.readClipboardImage();
    if (image) {
      return selectedCardId
        ? this.attachImageBytes({ cardId: selectedCardId, bytes: image.bytes, extension: image.extension })
        : this.createCardFromImageBytes({ tripId: this.requireTripId(), bytes: image.bytes, extension: image.extension, posX: position.x, posY: position.y });
    }
    const parsed = parseClipboardContent(await this.services.desktop.readClipboardText());
    if (!parsed) return null;
    if (parsed.kind === "url" && selectedCardId) {
      const card = this.cards.find((candidate) => candidate.id === selectedCardId);
      if (card) return this.updateCard({ id: card.id, title: card.title ?? parsed.defaultTitle, notes: card.notes, sourceUrl: parsed.url });
    }
    return this.createCard(parsed.kind === "url"
      ? { tripId: this.requireTripId(), title: parsed.defaultTitle, sourceUrl: parsed.url, notes: null, posX: position.x, posY: position.y }
      : { tripId: this.requireTripId(), title: null, sourceUrl: null, notes: parsed.text, posX: position.x, posY: position.y });
  }

  async importImageFiles(paths: string[], position: { x: number; y: number }): Promise<Card[]> {
    const supported = paths.filter((path) => IMAGE_EXTENSIONS.has(getFileExtension(path)));
    const cards: Card[] = [];
    for (let index = 0; index < supported.length; index += 1) {
      cards.push(await this.createCardFromImageFile({
        tripId: this.requireTripId(), filePath: supported[index],
        posX: position.x + index * 24, posY: position.y + index * 24,
      }));
    }
    return cards;
  }

  async importDroppedImages(files: File[], position: { x: number; y: number }): Promise<Card[]> {
    const supported = files.filter((file) => {
      const ext = getFileExtension(file.name);
      return IMAGE_EXTENSIONS.has(ext) || file.type.startsWith("image/");
    });
    const cards: Card[] = [];
    for (let index = 0; index < supported.length; index += 1) {
      const file = supported[index];
      const ext = getFileExtension(file.name);
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
      cards.push(await this.createCardFromImageBytes({
        tripId: this.requireTripId(),
        bytes,
        extension: ext || "png",
        posX: position.x + index * 24,
        posY: position.y + index * 24,
      }));
    }
    return cards;
  }

  async pickAndImportImages(position: { x: number; y: number }): Promise<Card[]> {
    const paths = await this.services.desktop.pickImageFiles({ multiple: true });
    return this.importImageFiles(paths, position);
  }

  async pickAndAttachImage(cardId: string): Promise<Card | null> {
    const paths = await this.services.desktop.pickImageFiles({ multiple: false });
    if (!paths[0]) return null;
    return this.attachImageFile({ cardId, filePath: paths[0] });
  }

  async deleteCard(cardId: string, mode?: DeleteCardMode): Promise<DeleteCardResult> {
    const summary = this.cardScheduleMap.get(cardId);
    if (summary && !mode) return { status: "needs_delete_mode", linkedEntryCount: summary.entryCount };
    const endMutation = this.beginLocalMutation();
    try {
      await this.services.vault.deleteCard(cardId, mode);
      this.cards = this.cards.filter((card) => card.id !== cardId);
      if (summary) await this.reloadSchedule();
      return { status: "deleted" };
    } finally {
      endMutation();
    }
  }

  async createGroup(input: CreateGroupInput): Promise<Group> {
    const endMutation = this.beginLocalMutation();
    try {
      const group = await this.services.vault.createGroup(input);
      this.groups = [...this.groups, group];
      return group;
    } finally {
      endMutation();
    }
  }

  async updateGroup(input: UpdateGroupInput): Promise<Group> {
    const endMutation = this.beginLocalMutation();
    try {
      const group = await this.services.vault.updateGroup(input);
      this.groups = replaceById(this.groups, group);
      return group;
    } finally {
      endMutation();
    }
  }

  async moveCard(input: MoveCardInput): Promise<void> {
    const endMutation = this.beginLocalMutation();
    try {
      await this.services.vault.moveCard(input);
      await this.reloadCanvas();
    } finally {
      endMutation();
    }
  }

  async moveGroup(input: MoveGroupInput): Promise<void> {
    const endMutation = this.beginLocalMutation();
    try {
      await this.services.vault.moveGroup(input);
      await this.reloadCanvas();
    } finally {
      endMutation();
    }
  }

  async deleteGroup(groupId: string): Promise<void> {
    const endMutation = this.beginLocalMutation();
    try {
      await this.services.vault.deleteGroup(groupId);
      await this.reloadCanvas();
    } finally {
      endMutation();
    }
  }

  beginCardPreview(cardId: string): PreviewSession<Card> {
    return this.beginPreview("card", cardId) as PreviewSession<Card>;
  }

  beginGroupPreview(groupId: string): PreviewSession<Group> {
    return this.beginPreview("group", groupId) as PreviewSession<Group>;
  }

  private beginPreview(kind: "card" | "group", id: string): PreviewSession<Card | Group> {
    const collection = kind === "card" ? this.cards : this.groups;
    const found = collection.find((item) => item.id === id);
    if (!found) throw new Error(`${kind === "card" ? "Card" : "Group"} ${id} not found`);
    const baseline = { ...found } as Card | Group;
    let active = true;
    const session = {
      get active() { return active; },
      preview: (patch: Partial<Card | Group>) => {
        if (!active) return;
        if (kind === "card") {
          const cardPatch = patch as Partial<Card>;
          const current = this.cards.find((card) => card.id === id);
          if (!current) return;
          const next = { ...current, ...cardPatch } as Card;
          if (cardPatch.posX !== undefined) next.posX = round2(cardPatch.posX);
          if (cardPatch.posY !== undefined) next.posY = round2(cardPatch.posY);
          if (cardPatch.width !== undefined) next.width = clampCardWidth(cardPatch.width);
          if (cardPatch.imageHeight !== undefined) next.imageHeight = clampCardImageHeight(cardPatch.imageHeight);
          this.cards = replaceById(this.cards, next);
        } else {
          const groupPatch = patch as Partial<Group>;
          const current = this.groups.find((group) => group.id === id);
          if (!current) return;
          const next = { ...current, ...groupPatch } as Group;
          if (groupPatch.posX !== undefined) next.posX = round2(groupPatch.posX);
          if (groupPatch.posY !== undefined) next.posY = round2(groupPatch.posY);
          if (groupPatch.wrapWidth !== undefined && groupPatch.wrapWidth !== null) next.wrapWidth = clampGroupWrapWidth(groupPatch.wrapWidth);
          this.groups = replaceById(this.groups, next);
        }
      },
      cancel: () => settle(true),
      commit: async (target: PreviewTarget = {}) => {
        if (!active) return;
        const current = (kind === "card" ? this.cards : this.groups).find((item) => item.id === id);
        if (!current) { settle(true); return; }
        const endMutation = this.beginLocalMutation();
        try {
          if (kind === "card") {
            const card = current as Card;
            const original = baseline as Card;
            if (target.kind === "move" || target.kind === "reparent" || target.targetGroupId !== undefined) {
              await this.services.vault.moveCard({ cardId: id, targetGroupId: target.targetGroupId !== undefined ? target.targetGroupId : card.groupId, targetIndex: target.targetIndex, posX: target.posX ?? card.posX, posY: target.posY ?? card.posY });
              settle(false, false);
              try {
                await this.reloadCanvas();
              } finally {
                endMutation();
              }
              return;
            }
            if (target.kind === "resize" || card.width !== original.width || card.imageHeight !== original.imageHeight) {
              const saved = await this.services.vault.updateCardSize({ id, width: card.width, imageHeight: card.imageHeight });
              this.cards = replaceById(this.cards, saved);
            } else {
              const saved = await this.services.vault.updateCardPosition({ id, posX: card.posX, posY: card.posY });
              this.cards = replaceById(this.cards, saved);
            }
          } else {
            const group = current as Group;
            const original = baseline as Group;
            if (target.kind === "move" || target.kind === "reparent" || target.targetParentGroupId !== undefined) {
              await this.services.vault.moveGroup({ groupId: id, targetParentGroupId: target.targetParentGroupId !== undefined ? target.targetParentGroupId : group.parentGroupId, targetIndex: target.targetIndex, posX: target.posX ?? group.posX, posY: target.posY ?? group.posY });
              settle(false, false);
              try {
                await this.reloadCanvas();
              } finally {
                endMutation();
              }
              return;
            }
            if (target.kind === "wrapWidth" || group.wrapWidth !== original.wrapWidth) {
              const saved = await this.services.vault.updateGroupWrapWidth({ id, wrapWidth: group.wrapWidth });
              this.groups = replaceById(this.groups, saved);
            } else {
              const saved = await this.services.vault.updateGroupPosition({ id, posX: group.posX, posY: group.posY });
              this.groups = replaceById(this.groups, saved);
            }
          }
          settle(false, false);
        } catch (error) {
          settle(true, false);
          throw error;
        } finally {
          endMutation();
        }
      },
    } satisfies PreviewSession<Card | Group>;
    const settle = (restore: boolean, shouldFlush = true) => {
      if (!active) return;
      if (restore) {
        if (kind === "card") this.cards = replaceById(this.cards, baseline as Card);
        else this.groups = replaceById(this.groups, baseline as Group);
      }
      active = false;
      this.previews.delete(session);
      if (this.previews.size === 0 && this.routeQueue.length > 0) {
        this.pumpRouteQueue();
      }
      if (shouldFlush) this.flushPendingExternalReload();
    };
    this.previews.add(session);
    return session;
  }

  private cancelPreviews(): void {
    this.suppressingExternalFlush = true;
    try {
      for (const preview of [...this.previews]) preview.cancel();
    } finally {
      this.suppressingExternalFlush = false;
    }
  }

  async createSection(dayId: string, name: string): Promise<void> { const end = this.beginLocalMutation(); try { await this.services.vault.createSection(dayId, name); await this.reloadSchedule(); } finally { end(); } }
  async renameSection(sectionId: string, name: string): Promise<void> { const end = this.beginLocalMutation(); try { await this.services.vault.renameSection(sectionId, name); await this.reloadSchedule(); } finally { end(); } }
  async reorderSections(dayId: string, sectionIds: string[]): Promise<void> { const end = this.beginLocalMutation(); try { await this.services.vault.reorderSections(dayId, sectionIds); await this.reloadSchedule(); } finally { end(); } }
  async deleteSection(sectionId: string): Promise<void> { const end = this.beginLocalMutation(); try { await this.services.vault.deleteSection(sectionId); await this.reloadSchedule(); } finally { end(); } }
  async createStandaloneEntry(input: CreateStandaloneEntryInput): Promise<void> { const end = this.beginLocalMutation(); try { await this.services.vault.createStandaloneEntry(input); await this.reloadSchedule(); } finally { end(); } }
  async createLinkedEntry(input: CreateLinkedEntryInput, targetIndex?: number): Promise<void> {
    const end = this.beginLocalMutation();
    try {
      const created = await this.services.vault.createLinkedEntry(input);
      if (targetIndex !== undefined && created?.id && created.sortOrder !== targetIndex) {
        await this.services.vault.moveScheduleEntry({
          entryId: created.id,
          targetSectionId: input.sectionId,
          targetIndex,
        });
      }
      await this.reloadSchedule();
    } finally {
      end();
    }
  }
  async updateScheduleEntry(input: UpdateScheduleEntryInput): Promise<void> { const end = this.beginLocalMutation(); try { await this.services.vault.updateScheduleEntry(input); await this.reloadSchedule(); } finally { end(); } }
  async deleteScheduleEntry(entryId: string): Promise<void> { const end = this.beginLocalMutation(); try { await this.services.vault.deleteScheduleEntry(entryId); await this.reloadSchedule(); } finally { end(); } }
  async moveScheduleEntry(input: MoveScheduleEntryInput): Promise<void> { const end = this.beginLocalMutation(); try { await this.services.vault.moveScheduleEntry(input); await this.reloadSchedule(); } finally { end(); } }
  async reorderDays(tripId: string, dayIds: string[]): Promise<void> { const end = this.beginLocalMutation(); try { await this.services.vault.reorderDays(tripId, dayIds); await this.reloadSchedule(tripId); } finally { end(); } }

  jumpToScheduleEntry(_dayId: string, entryId: string | null): void {
    this.activeTab = "schedule";
    this.clearHighlight();
    this.highlightedEntryId = entryId;
    if (entryId) {
      this.highlightTimer = setTimeout(() => {
        this.highlightedEntryId = null;
        this.highlightTimer = null;
      }, 2000);
    }
  }

  jumpToCanvasCard(cardId: string): void {
    this.activeTab = "canvas";
    this.pendingCanvasFocusCardId = cardId;
  }

  clearPendingCanvasFocusCard(): void {
    this.pendingCanvasFocusCardId = null;
  }

  jumpToMapMarker(
    markerId: string,
    options?: { scopeFilter?: MapScopeFilter },
  ): void {
    this.activeTab = "map";
    this.pendingMapFocus = {
      markerId,
      scopeFilter: options?.scopeFilter,
    };
  }

  clearPendingMapFocus(): void {
    this.pendingMapFocus = null;
  }

  private clearHighlight(): void {
    if (this.highlightTimer) clearTimeout(this.highlightTimer);
    this.highlightTimer = null;
    this.highlightedEntryId = null;
  }

  reportError(error: unknown): void { this.errorMessage = error instanceof Error ? error.message : String(error); }
  clearError(): void { this.errorMessage = null; }
  resolveImageSrc(path: string): string { return this.services.desktop.resolveImageSrc(path); }
  openExternalUrl(url: string): Promise<void> { return this.services.desktop.openExternalUrl(url); }
  onNativeFileDrop(handler: (paths: string[], position: { x: number; y: number }) => void): () => void { return this.services.desktop.onNativeFileDrop?.(handler) ?? (() => {}); }
  async saveItineraryHtml(includeBackupIdeas: boolean, includeBudget = false): Promise<string | null> {
    const trip = this.activeTrip;
    if (!trip) throw new Error("No active Trip");
    const slug = trip.title.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
    return this.services.itinerary.saveItineraryHtml({
      tripId: trip.id,
      includeBackupIdeas,
      includeBudget,
      defaultFilename: `${slug || "itinerary"}.html`,
    });
  }
  async printItineraryPdf(includeBackupIdeas: boolean, includeBudget = false): Promise<void> {
    await this.services.itinerary.printItineraryPdf({
      tripId: this.requireTripId(),
      includeBackupIdeas,
      includeBudget,
    });
  }

  private requireTripId(): string {
    if (!this.activeTripId) throw new Error("No active Trip");
    return this.activeTripId;
  }

  dispose(): void {
    this.disposed = true;
    this.requestSequence += 1;
    this.pendingExternalReload = false;
    this.activeInlineEdits.clear();
    this.unsubscribeVaultChanged?.();
    this.unsubscribeVaultChanged = null;
    this.clearHighlight();
    this.cancelPreviews();
    this.resetRouteState();
  }
}
