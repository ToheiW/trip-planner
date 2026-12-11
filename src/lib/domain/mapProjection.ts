import { isValidCoordinates } from "./location";
import type {
  Card,
  Category,
  CategoryColor,
  Location,
  MapCategoryFilter,
  MapRegion,
  MapScopeFilter,
  NativeMapDisplayPriority,
  NativeMapMarker,
  ScheduleDay,
  ScheduleEntry,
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

export interface MapProjectionResult {
  allLocatedCount: number;
  unlocatedCount: number;
  scopeItems: MapMarkerItem[];
  categoryCounts: Map<string, number>;
  uncategorizedCount: number;
  markers: MapMarkerItem[];
  region: MapRegion | null;
  tripRegion: MapRegion | null;
}

export function isDayMapScope(scope: MapScopeFilter): boolean {
  return scope !== "all" && scope !== "unscheduled";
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

/**
 * Pure domain projection deriving visible Map markers, Category counts, unlocated
 * counts, and padded bounding regions from Trip Cards, Schedule Days, and filters.
 */
export function projectTripMap(params: {
  cards: readonly Card[];
  scheduleDays: readonly ScheduleDay[];
  categories: readonly Category[];
  scopeFilter: MapScopeFilter;
  categoryFilter: MapCategoryFilter;
}): MapProjectionResult {
  const { cards, scheduleDays, categories, scopeFilter, categoryFilter } = params;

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

  // Derive scopeItems & unlocatedCount based on scopeFilter
  let scopeItems: MapMarkerItem[] = [];
  let unlocatedCount = 0;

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
          const existing = byMarkerId.get(markerId);
          if (existing) {
            existing.occurrences.push(occ);
            existing.stopNumbers.push(stopCounter);
            existing.glyphText = existing.stopNumbers.join(", ");
          } else {
            const rawCategoryId =
              entry.cardId !== null
                ? (linkedCard?.categoryId ?? null)
                : (entry.categoryId ?? null);
            const category = rawCategoryId
              ? (categoryById.get(rawCategoryId) ?? null)
              : null;

            const item: MapMarkerItem = {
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
            byMarkerId.set(markerId, item);
            scopeItems.push(item);
          }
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
  const region = computeMapBoundingRegion(markers.map((item) => item.location));

  return {
    allLocatedCount: allLocatedItems.length,
    unlocatedCount,
    scopeItems,
    categoryCounts,
    uncategorizedCount,
    markers,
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
