import {
  computeDayTravelSummary,
  DEFAULT_TRAVEL_MODE,
  isValidCoordinates,
  routeCacheKeyString,
} from "./location";
import type {
  Card,
  Category,
  CategoryColor,
  DayTravelSummary,
  Location,
  MapCategoryFilter,
  MapRegion,
  MapScopeFilter,
  NativeMapDisplayPriority,
  NativeMapMarker,
  NativeMapPolyline,
  RouteEstimate,
  ScheduleDay,
  ScheduleEntry,
  TravelLeg,
  TravelMode,
} from "./types";

/** ~1.5 km neighborhood span in latitude degrees (1 deg lat ≈ 111.32 km). */
export const SINGLE_MARKER_SPAN_LAT_DELTA = 0.0135;
const BOUNDING_REGION_PADDING_FACTOR = 1.35;
const DEFAULT_CLUSTER_ID = "trip-locations";

export interface MapScheduledOccurrence {
  dayId: string;
  dayIndex: number;
  sectionId: string;
  sectionName: string;
  entryId: string;
  stopNumber?: number;
}

export interface MapMarkerItem {
  id: string;
  kind: "card" | "standalone_entry";
  cardId: string | null;
  entryId: string | null;
  title: string;
  location: Location;
  categoryId: string | null;
  categoryName: string | null;
  categoryColor: CategoryColor | null;
  scheduled: boolean;
  occurrences: MapScheduledOccurrence[];
  dayIndices: number[];
  dayBadge: string | null;
  stopNumbers: number[];
  glyphText: string | null;
  displayPriority: NativeMapDisplayPriority;
  clusteringIdentifier: string | null;
  card: Card | null;
  entry: ScheduleEntry | null;
}

export interface MapDayStopItem {
  stopNumber: number;
  markerId: string;
  entryId: string;
  sectionId: string;
  sectionName: string;
  isDefaultAllDay: boolean;
  title: string;
  location: Location;
  categoryId: string | null;
  categoryName: string | null;
  categoryColor: CategoryColor | null;
  marker: MapMarkerItem;
}

export interface MapRouteLegItem {
  id: string;
  dayId: string;
  fromEntryId: string;
  toEntryId: string;
  fromStopNumber: number | null;
  toStopNumber: number | null;
  leg: TravelLeg;
  coordinates: Array<[number, number]>;
  dashed: boolean;
  highlighted: boolean;
  dimmed: boolean;
}

export interface MapProjectionResult {
  allLocatedCount: number;
  unlocatedCount: number;
  scopeItems: MapMarkerItem[];
  categoryCounts: Map<string, number>;
  uncategorizedCount: number;
  markers: MapMarkerItem[];
  dayStops: MapDayStopItem[];
  dayTravelSummary: DayTravelSummary | null;
  routesAvailable: boolean;
  routesPausedByCategoryFilter: boolean;
  routeLegs: MapRouteLegItem[];
  polylines: NativeMapPolyline[];
  region: MapRegion | null;
  tripRegion: MapRegion | null;
}

export function isDayMapScope(scope: MapScopeFilter): boolean {
  return scope !== "all" && scope !== "unscheduled";
}

export function makeMapRouteLegId(
  dayId: string,
  fromEntryId: string,
  toEntryId: string,
): string {
  return `leg:${dayId}:${fromEntryId}->${toEntryId}`;
}

export function formatCompactDayPill(dayIndices: readonly number[]): string | null {
  const uniqueSorted = Array.from(new Set(dayIndices)).sort((a, b) => a - b);
  if (uniqueSorted.length === 0) return null;
  return uniqueSorted.map((idx) => `D${idx + 1}`).join(" · ");
}

function cardDisplayTitle(card: Card): string {
  return (
    card.title?.trim() ||
    card.location?.name?.trim() ||
    card.sourceUrl?.trim() ||
    "Untitled Card"
  );
}

function standaloneEntryDisplayTitle(entry: ScheduleEntry): string {
  return (
    entry.title?.trim() ||
    entry.location?.name?.trim() ||
    "Untitled Entry"
  );
}

function normalizeCategoryColor(
  color: string | null | undefined,
): CategoryColor | null {
  switch (color) {
    case "sky":
    case "mint":
    case "lavender":
    case "peach":
    case "rose":
    case "lemon":
    case "sand":
      return color;
    default:
      return null;
  }
}

/**
 * Computes a padded bounding region for a set of locations.
 * - 0 valid locations -> null
 * - 1 location (or all coincident) -> ~1.5 km neighborhood span centered on the point
 * - 2+ distinct locations -> padded bounding box (~1.35x) with at least ~1.5 km span
 */
export function computeMapBoundingRegion(
  locations: readonly Location[],
): MapRegion | null {
  let minLat = Infinity;
  let maxLat = -Infinity;
  let minLng = Infinity;
  let maxLng = -Infinity;
  let validCount = 0;

  for (const loc of locations) {
    if (!isValidCoordinates(loc.latitude, loc.longitude)) continue;
    validCount += 1;
    if (loc.latitude < minLat) minLat = loc.latitude;
    if (loc.latitude > maxLat) maxLat = loc.latitude;
    if (loc.longitude < minLng) minLng = loc.longitude;
    if (loc.longitude > maxLng) maxLng = loc.longitude;
  }

  if (validCount === 0 || !Number.isFinite(minLat) || !Number.isFinite(minLng)) {
    return null;
  }

  const centerLat = (minLat + maxLat) / 2;
  const centerLng = (minLng + maxLng) / 2;
  const cosLat = Math.max(0.15, Math.cos((centerLat * Math.PI) / 180));
  const minLngSpan = SINGLE_MARKER_SPAN_LAT_DELTA / cosLat;

  const rawLatDelta = maxLat - minLat;
  const rawLngDelta = maxLng - minLng;

  if (rawLatDelta < 1e-6 && rawLngDelta < 1e-6) {
    return {
      centerLat,
      centerLng,
      spanLatDelta: SINGLE_MARKER_SPAN_LAT_DELTA,
      spanLngDelta: Math.min(360, minLngSpan),
    };
  }

  const spanLatDelta = Math.min(
    180,
    Math.max(SINGLE_MARKER_SPAN_LAT_DELTA, rawLatDelta * BOUNDING_REGION_PADDING_FACTOR),
  );
  const spanLngDelta = Math.min(
    360,
    Math.max(minLngSpan, rawLngDelta * BOUNDING_REGION_PADDING_FACTOR),
  );

  return {
    centerLat,
    centerLng,
    spanLatDelta,
    spanLngDelta,
  };
}

function matchesCategoryFilter(
  item: Pick<MapMarkerItem, "categoryId">,
  filter: MapCategoryFilter,
): boolean {
  if (filter === null) return true;
  if (filter === "uncategorized") return item.categoryId === null;
  return item.categoryId === filter;
}

function hydrateDayLinkedCards(
  day: ScheduleDay,
  cardById: ReadonlyMap<string, Card>,
): ScheduleDay {
  let changed = false;
  const sections = day.sections.map((section) => {
    let sectionChanged = false;
    const entries = section.entries.map((entry) => {
      if (entry.cardId === null) return entry;
      const latestCard = cardById.get(entry.cardId);
      if (latestCard && latestCard !== entry.linkedCard) {
        sectionChanged = true;
        return { ...entry, linkedCard: latestCard };
      }
      return entry;
    });
    if (!sectionChanged) return section;
    changed = true;
    return { ...section, entries };
  });
  return changed ? { ...day, sections } : day;
}

function doesDayHideStopsUnderCategoryFilter(
  day: ScheduleDay,
  cardById: ReadonlyMap<string, Card>,
  categoryById: ReadonlyMap<string, Category>,
  categoryFilter: MapCategoryFilter,
): boolean {
  if (categoryFilter === null) return false;
  let locatedCount = 0;
  let hiddenCount = 0;

  for (const section of day.sections) {
    for (const entry of section.entries) {
      const linkedCard =
        entry.cardId !== null
          ? (cardById.get(entry.cardId) ?? entry.linkedCard ?? null)
          : null;
      const loc =
        entry.cardId !== null
          ? (linkedCard?.location ?? null)
          : (entry.location ?? null);
      if (!loc || !isValidCoordinates(loc.latitude, loc.longitude)) continue;

      locatedCount += 1;
      const rawCategoryId =
        entry.cardId !== null
          ? (linkedCard?.categoryId ?? null)
          : (entry.categoryId ?? null);
      const resolvedCategoryId = rawCategoryId
        ? (categoryById.get(rawCategoryId)?.id ?? null)
        : null;
      if (!matchesCategoryFilter({ categoryId: resolvedCategoryId }, categoryFilter)) {
        hiddenCount += 1;
      }
    }
  }

  return locatedCount >= 2 && hiddenCount > 0;
}

function buildRouteLegsForSummary(params: {
  summary: DayTravelSummary;
  stopNumberByEntryId: ReadonlyMap<string, number> | null;
  routeMap: ReadonlyMap<string, RouteEstimate>;
  focusedLegId: string | null;
}): MapRouteLegItem[] {
  const { summary, stopNumberByEntryId, routeMap, focusedLegId } = params;
  const items: MapRouteLegItem[] = [];

  for (const leg of summary.legs) {
    if (leg.isSameSpot) continue;

    const id = makeMapRouteLegId(leg.dayId, leg.fromEntryId, leg.toEntryId);
    const cacheKey = routeCacheKeyString(
      leg.origin.latitude,
      leg.origin.longitude,
      leg.destination.latitude,
      leg.destination.longitude,
      leg.travelMode,
    );
    const cached = routeMap.get(cacheKey);
    const hasSolidPolyline =
      leg.travelMode !== "transit" &&
      cached !== undefined &&
      cached.source !== "straight_line_fallback" &&
      Array.isArray(cached.polyline) &&
      cached.polyline.length >= 2;

    const coordinates: Array<[number, number]> = hasSolidPolyline
      ? cached.polyline!
      : [
          [leg.origin.latitude, leg.origin.longitude],
          [leg.destination.latitude, leg.destination.longitude],
        ];

    const highlighted = focusedLegId !== null && id === focusedLegId;
    const dimmed = focusedLegId !== null && id !== focusedLegId;

    items.push({
      id,
      dayId: leg.dayId,
      fromEntryId: leg.fromEntryId,
      toEntryId: leg.toEntryId,
      fromStopNumber: stopNumberByEntryId?.get(leg.fromEntryId) ?? null,
      toStopNumber: stopNumberByEntryId?.get(leg.toEntryId) ?? null,
      leg,
      coordinates,
      dashed: !hasSolidPolyline,
      highlighted,
      dimmed,
    });
  }

  return items;
}

/**
 * Pure domain projection deriving visible Map markers, chronological single-Day stops,
 * Travel Leg route polylines, Category counts, unlocated counts, and padded bounding
 * regions from Trip Cards, Schedule Days, and filters.
 */
export function projectTripMap(params: {
  cards: readonly Card[];
  scheduleDays: readonly ScheduleDay[];
  categories: readonly Category[];
  scopeFilter: MapScopeFilter;
  categoryFilter: MapCategoryFilter;
  defaultTravelMode?: TravelMode;
  routeMap?: ReadonlyMap<string, RouteEstimate>;
  routesEnabled?: boolean;
  focusedLegId?: string | null;
}): MapProjectionResult {
  const {
    cards,
    scheduleDays,
    categories,
    scopeFilter,
    categoryFilter,
    defaultTravelMode = DEFAULT_TRAVEL_MODE,
    routeMap = new Map<string, RouteEstimate>(),
    routesEnabled = isDayMapScope(scopeFilter),
    focusedLegId = null,
  } = params;

  const categoryById = new Map<string, Category>(
    categories.map((cat) => [cat.id, cat]),
  );
  const cardById = new Map<string, Card>(cards.map((card) => [card.id, card]));

  // Collect all scheduled occurrences for linked Cards across the entire Trip
  const occurrencesByCardId = new Map<string, MapScheduledOccurrence[]>();
  const allStandaloneLocated: Array<{
    entry: ScheduleEntry;
    occurrence: MapScheduledOccurrence;
  }> = [];
  let totalUnlocatedStandalone = 0;

  scheduleDays.forEach((day, dayIndex) => {
    for (const section of day.sections) {
      for (const entry of section.entries) {
        const occ: MapScheduledOccurrence = {
          dayId: day.id,
          dayIndex,
          sectionId: section.id,
          sectionName: section.name,
          entryId: entry.id,
        };
        if (entry.cardId !== null) {
          const list = occurrencesByCardId.get(entry.cardId) ?? [];
          list.push(occ);
          occurrencesByCardId.set(entry.cardId, list);
        } else {
          if (entry.location && isValidCoordinates(entry.location.latitude, entry.location.longitude)) {
            allStandaloneLocated.push({ entry, occurrence: occ });
          } else {
            totalUnlocatedStandalone += 1;
          }
        }
      }
    }
  });

  // Build deduplicated All-Trip located items (1 per located Card + 1 per located standalone Entry)
  const allLocatedItems: MapMarkerItem[] = [];
  let totalUnlocatedCards = 0;

  for (const card of cards) {
    if (!card.location || !isValidCoordinates(card.location.latitude, card.location.longitude)) {
      totalUnlocatedCards += 1;
      continue;
    }
    const occurrences = occurrencesByCardId.get(card.id) ?? [];
    const scheduled = occurrences.length > 0;
    const dayIndices = Array.from(
      new Set(occurrences.map((o) => o.dayIndex)),
    ).sort((a, b) => a - b);
    const category = card.categoryId ? (categoryById.get(card.categoryId) ?? null) : null;

    allLocatedItems.push({
      id: `card:${card.id}`,
      kind: "card",
      cardId: card.id,
      entryId: occurrences[0]?.entryId ?? null,
      title: cardDisplayTitle(card),
      location: card.location,
      categoryId: category?.id ?? null,
      categoryName: category?.name ?? null,
      categoryColor: normalizeCategoryColor(category?.color),
      scheduled,
      occurrences,
      dayIndices,
      dayBadge: formatCompactDayPill(dayIndices),
      stopNumbers: [],
      glyphText: null,
      displayPriority: scheduled ? "high" : "low",
      clusteringIdentifier: DEFAULT_CLUSTER_ID,
      card,
      entry: null,
    });
  }

  for (const { entry, occurrence } of allStandaloneLocated) {
    const category = entry.categoryId ? (categoryById.get(entry.categoryId) ?? null) : null;
    allLocatedItems.push({
      id: `entry:${entry.id}`,
      kind: "standalone_entry",
      cardId: null,
      entryId: entry.id,
      title: standaloneEntryDisplayTitle(entry),
      location: entry.location!,
      categoryId: category?.id ?? null,
      categoryName: category?.name ?? null,
      categoryColor: normalizeCategoryColor(category?.color),
      scheduled: true,
      occurrences: [occurrence],
      dayIndices: [occurrence.dayIndex],
      dayBadge: formatCompactDayPill([occurrence.dayIndex]),
      stopNumbers: [],
      glyphText: null,
      displayPriority: "high",
      clusteringIdentifier: DEFAULT_CLUSTER_ID,
      card: null,
      entry,
    });
  }

  const tripRegion = computeMapBoundingRegion(
    allLocatedItems.map((item) => item.location),
  );

  // Derive scopeItems, chronological dayStops & unlocatedCount based on scopeFilter
  let scopeItems: MapMarkerItem[] = [];
  let unlocatedCount = 0;
  let allScopeDayStops: MapDayStopItem[] = [];
  let activeDay: ScheduleDay | null = null;
  const stopNumberByEntryId = new Map<string, number>();

  if (scopeFilter === "all") {
    scopeItems = allLocatedItems;
    unlocatedCount = totalUnlocatedCards + totalUnlocatedStandalone;
  } else if (scopeFilter === "unscheduled") {
    scopeItems = allLocatedItems.filter(
      (item) => item.kind === "card" && !item.scheduled,
    );
    unlocatedCount = cards.filter(
      (card) =>
        !(card.location && isValidCoordinates(card.location.latitude, card.location.longitude)) &&
        !(occurrencesByCardId.get(card.id)?.length),
    ).length;
  } else {
    // Specific Day scope: chronological top-to-bottom across sections, merging same-day card revisits
    const dayIndex = scheduleDays.findIndex((day) => day.id === scopeFilter);
    if (dayIndex !== -1) {
      const day = scheduleDays[dayIndex];
      activeDay = day;
      const byMarkerId = new Map<string, MapMarkerItem>();
      let stopCounter = 0;

      for (const section of day.sections) {
        for (const entry of section.entries) {
          const linkedCard =
            entry.cardId !== null
              ? (cardById.get(entry.cardId) ?? entry.linkedCard ?? null)
              : null;
          const loc =
            entry.cardId !== null
              ? (linkedCard?.location ?? null)
              : (entry.location ?? null);

          if (!loc || !isValidCoordinates(loc.latitude, loc.longitude)) {
            unlocatedCount += 1;
            continue;
          }

          stopCounter += 1;
          stopNumberByEntryId.set(entry.id, stopCounter);

          const occ: MapScheduledOccurrence = {
            dayId: day.id,
            dayIndex,
            sectionId: section.id,
            sectionName: section.name,
            entryId: entry.id,
            stopNumber: stopCounter,
          };

          const markerId =
            entry.cardId !== null ? `card:${entry.cardId}` : `entry:${entry.id}`;
          let markerItem = byMarkerId.get(markerId);
          if (markerItem) {
            markerItem.occurrences.push(occ);
            markerItem.stopNumbers.push(stopCounter);
            markerItem.glyphText = markerItem.stopNumbers.join(", ");
          } else {
            const rawCategoryId =
              entry.cardId !== null
                ? (linkedCard?.categoryId ?? null)
                : (entry.categoryId ?? null);
            const category = rawCategoryId
              ? (categoryById.get(rawCategoryId) ?? null)
              : null;

            markerItem = {
              id: markerId,
              kind: entry.cardId !== null ? "card" : "standalone_entry",
              cardId: entry.cardId,
              entryId: entry.id,
              title:
                entry.cardId !== null && linkedCard
                  ? cardDisplayTitle(linkedCard)
                  : standaloneEntryDisplayTitle(entry),
              location: loc,
              categoryId: category?.id ?? null,
              categoryName: category?.name ?? null,
              categoryColor: normalizeCategoryColor(category?.color),
              scheduled: true,
              occurrences: [occ],
              dayIndices: [dayIndex],
              dayBadge: formatCompactDayPill([dayIndex]),
              stopNumbers: [stopCounter],
              glyphText: String(stopCounter),
              displayPriority: "required",
              clusteringIdentifier: DEFAULT_CLUSTER_ID,
              card: linkedCard,
              entry: entry.cardId === null ? entry : null,
            };
            byMarkerId.set(markerId, markerItem);
            scopeItems.push(markerItem);
          }

          allScopeDayStops.push({
            stopNumber: stopCounter,
            markerId: markerItem.id,
            entryId: entry.id,
            sectionId: section.id,
            sectionName: section.name,
            isDefaultAllDay: section.isDefaultAllDay,
            title: markerItem.title,
            location: loc,
            categoryId: markerItem.categoryId,
            categoryName: markerItem.categoryName,
            categoryColor: markerItem.categoryColor,
            marker: markerItem,
          });
        }
      }
    }
  }

  // Category counts computed on scopeItems (before applying categoryFilter)
  const categoryCounts = new Map<string, number>();
  let uncategorizedCount = 0;
  for (const item of scopeItems) {
    if (item.categoryId) {
      categoryCounts.set(
        item.categoryId,
        (categoryCounts.get(item.categoryId) ?? 0) + 1,
      );
    } else {
      uncategorizedCount += 1;
    }
  }

  const markers = scopeItems.filter((item) =>
    matchesCategoryFilter(item, categoryFilter),
  );
  const dayStops = allScopeDayStops.filter((stop) =>
    matchesCategoryFilter(stop, categoryFilter),
  );

  // Day travel summary & route polylines
  const dayTravelSummary: DayTravelSummary | null = activeDay
    ? computeDayTravelSummary(
        hydrateDayLinkedCards(activeDay, cardById),
        defaultTravelMode,
        routeMap,
      )
    : null;

  const routesAvailable = scopeFilter !== "unscheduled";
  let routesPausedByCategoryFilter = false;
  if (categoryFilter !== null && routesAvailable) {
    if (activeDay) {
      routesPausedByCategoryFilter = doesDayHideStopsUnderCategoryFilter(
        activeDay,
        cardById,
        categoryById,
        categoryFilter,
      );
    } else if (scopeFilter === "all") {
      routesPausedByCategoryFilter = scheduleDays.some((day) =>
        doesDayHideStopsUnderCategoryFilter(day, cardById, categoryById, categoryFilter),
      );
    }
  }

  let routeLegs: MapRouteLegItem[] = [];
  if (routesAvailable && routesEnabled && !routesPausedByCategoryFilter) {
    if (dayTravelSummary) {
      routeLegs = buildRouteLegsForSummary({
        summary: dayTravelSummary,
        stopNumberByEntryId,
        routeMap,
        focusedLegId,
      });
    } else if (scopeFilter === "all") {
      for (const day of scheduleDays) {
        const summary = computeDayTravelSummary(
          hydrateDayLinkedCards(day, cardById),
          defaultTravelMode,
          routeMap,
        );
        routeLegs.push(
          ...buildRouteLegsForSummary({
            summary,
            stopNumberByEntryId: null,
            routeMap,
            focusedLegId,
          }),
        );
      }
    }
  }

  const polylines = toNativeMapPolylines(routeLegs);
  const region = computeMapBoundingRegion(markers.map((item) => item.location));

  return {
    allLocatedCount: allLocatedItems.length,
    unlocatedCount,
    scopeItems,
    categoryCounts,
    uncategorizedCount,
    markers,
    dayStops,
    dayTravelSummary,
    routesAvailable,
    routesPausedByCategoryFilter,
    routeLegs,
    polylines,
    region,
    tripRegion,
  };
}

export function toNativeMapMarkers(
  items: readonly MapMarkerItem[],
): NativeMapMarker[] {
  return items.map((item) => ({
    id: item.id,
    title: item.title,
    subtitle: item.location.address ?? item.categoryName ?? null,
    latitude: item.location.latitude,
    longitude: item.location.longitude,
    categoryColor: item.categoryColor,
    scheduled: item.scheduled,
    glyphText: item.glyphText,
    displayPriority: item.displayPriority,
    clusteringIdentifier: item.clusteringIdentifier,
  }));
}

export function toNativeMapPolylines(
  legs: readonly MapRouteLegItem[],
): NativeMapPolyline[] {
  return legs.map((item) => ({
    id: item.id,
    coordinates: item.coordinates,
    dashed: item.dashed,
    highlighted: item.highlighted,
    dimmed: item.dimmed,
  }));
}
