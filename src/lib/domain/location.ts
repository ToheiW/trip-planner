import type {
  DayTravelSummary,
  DistanceUnit,
  Location,
  LocationSearchRegion,
  RouteEstimate,
  ScheduleDay,
  ScheduleEntry,
  TravelLeg,
  TravelMode,
} from "./types";

export const DEFAULT_TRAVEL_MODE: TravelMode = "driving";
export const DEFAULT_DISTANCE_UNIT: DistanceUnit = "km";
export const SAME_SPOT_THRESHOLD_METERS = 50;

const EARTH_RADIUS_METERS = 6_371_000;
const METERS_PER_MILE = 1_609.344;
const FEET_PER_METER = 3.280_839_895;

export const TRAVEL_MODE_LABELS: Record<TravelMode, string> = {
  driving: "Driving",
  transit: "Transit",
  walking: "Walking",
};

export const TRAVEL_MODES: readonly TravelMode[] = [
  "driving",
  "transit",
  "walking",
] as const;

export interface ParsedCoordinates {
  latitude: number;
  longitude: number;
  labelHint: string | null;
}

export type ValidateLocationResult =
  | { ok: true; value: Location }
  | { ok: false; error: string };

export function isValidCoordinates(lat: number, lng: number): boolean {
  return (
    Number.isFinite(lat) &&
    Number.isFinite(lng) &&
    lat >= -90 &&
    lat <= 90 &&
    lng >= -180 &&
    lng <= 180
  );
}

export function validateLocation(location: Location): ValidateLocationResult {
  const name = location.name.trim();
  if (!name) {
    return { ok: false, error: "Location name cannot be empty" };
  }
  if (!Number.isFinite(location.latitude) || location.latitude < -90 || location.latitude > 90) {
    return { ok: false, error: "Latitude must be between -90 and 90" };
  }
  if (!Number.isFinite(location.longitude) || location.longitude < -180 || location.longitude > 180) {
    return { ok: false, error: "Longitude must be between -180 and 180" };
  }
  const address = location.address?.trim() || null;
  return {
    ok: true,
    value: {
      name,
      address,
      latitude: location.latitude,
      longitude: location.longitude,
    },
  };
}

export function quantizeCoordE5(value: number): number {
  return Math.round(value * 100_000);
}

export function routeCacheKeyString(
  originLat: number,
  originLng: number,
  destLat: number,
  destLng: number,
  travelMode: TravelMode,
): string {
  return `${quantizeCoordE5(originLat)},${quantizeCoordE5(originLng)}->${quantizeCoordE5(destLat)},${quantizeCoordE5(destLng)}:${travelMode}`;
}

export function routeEstimateKey(estimate: RouteEstimate): string {
  return `${estimate.originLatE5},${estimate.originLngE5}->${estimate.destLatE5},${estimate.destLngE5}:${estimate.travelMode}`;
}

export function haversineMeters(
  lat1: number,
  lng1: number,
  lat2: number,
  lng2: number,
): number {
  const toRad = (deg: number) => (deg * Math.PI) / 180;
  const dLat = toRad(lat2 - lat1);
  const dLng = toRad(lng2 - lng1);
  const lat1Rad = toRad(lat1);
  const lat2Rad = toRad(lat2);

  const sinHalfLat = Math.sin(dLat / 2);
  const sinHalfLng = Math.sin(dLng / 2);
  const a =
    sinHalfLat * sinHalfLat +
    Math.cos(lat1Rad) * Math.cos(lat2Rad) * sinHalfLng * sinHalfLng;
  const c = 2 * Math.asin(Math.min(1, Math.sqrt(a)));
  return EARTH_RADIUS_METERS * c;
}

export function isSameSpot(
  lat1: number,
  lng1: number,
  lat2: number,
  lng2: number,
): boolean {
  return haversineMeters(lat1, lng1, lat2, lng2) < SAME_SPOT_THRESHOLD_METERS;
}

const RAW_COORD_PAIR_RE =
  /^\(?\s*([+-]?\d{1,2}(?:\.\d+)?)\s*[,;\s]\s*([+-]?\d{1,3}(?:\.\d+)?)\s*\)?$/;
const GOOGLE_AT_RE = /@([+-]?\d{1,2}(?:\.\d+)?),([+-]?\d{1,3}(?:\.\d+)?)/;
const GOOGLE_BANG_RE = /!3d([+-]?\d{1,2}(?:\.\d+)?)!4d([+-]?\d{1,3}(?:\.\d+)?)/;
const GOOGLE_PLACE_NAME_RE = /\/maps\/place\/([^/]+)/;

function parseCoordPairString(value: string): { lat: number; lng: number } | null {
  const match = value.trim().match(RAW_COORD_PAIR_RE);
  if (!match) return null;
  const lat = Number(match[1]);
  const lng = Number(match[2]);
  if (!isValidCoordinates(lat, lng)) return null;
  return { lat, lng };
}

function decodeLabelHint(raw: string | null): string | null {
  if (!raw) return null;
  try {
    const decoded = decodeURIComponent(raw.replace(/\+/g, " ")).trim();
    if (!decoded || parseCoordPairString(decoded)) return null;
    return decoded;
  } catch {
    const trimmed = raw.trim();
    return trimmed && !parseCoordPairString(trimmed) ? trimmed : null;
  }
}

export function parseCoordinatesOrMapUrl(raw: string): ParsedCoordinates | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;

  const direct = parseCoordPairString(trimmed);
  if (direct) {
    return {
      latitude: direct.lat,
      longitude: direct.lng,
      labelHint: null,
    };
  }

  let url: URL;
  try {
    url = new URL(trimmed);
  } catch {
    return null;
  }

  if (url.protocol !== "http:" && url.protocol !== "https:") {
    return null;
  }

  const queryParams = url.searchParams;
  const labelHint =
    decodeLabelHint(queryParams.get("q")) ??
    decodeLabelHint(queryParams.get("name")) ??
    (() => {
      const placeMatch = url.pathname.match(GOOGLE_PLACE_NAME_RE);
      return placeMatch ? decodeLabelHint(placeMatch[1]) : null;
    })();

  // Apple Maps & Google Maps query params: ll=, coordinate=, sll=, daddr=, q=lat,lng
  for (const paramName of ["ll", "coordinate", "sll", "daddr", "q", "center"]) {
    const candidate = queryParams.get(paramName);
    if (!candidate) continue;
    const pair = parseCoordPairString(candidate);
    if (pair) {
      return {
        latitude: pair.lat,
        longitude: pair.lng,
        labelHint,
      };
    }
  }

  // Google Maps !3d<lat>!4d<lng> (more precise pin coordinate than viewport @lat,lng)
  const bangMatch = trimmed.match(GOOGLE_BANG_RE);
  if (bangMatch) {
    const lat = Number(bangMatch[1]);
    const lng = Number(bangMatch[2]);
    if (isValidCoordinates(lat, lng)) {
      return { latitude: lat, longitude: lng, labelHint };
    }
  }

  // Google Maps /@lat,lng,zoom
  const atMatch = trimmed.match(GOOGLE_AT_RE);
  if (atMatch) {
    const lat = Number(atMatch[1]);
    const lng = Number(atMatch[2]);
    if (isValidCoordinates(lat, lng)) {
      return { latitude: lat, longitude: lng, labelHint };
    }
  }

  return null;
}

export function formatDistance(
  meters: number,
  unit: DistanceUnit = DEFAULT_DISTANCE_UNIT,
): string {
  if (!Number.isFinite(meters) || meters < SAME_SPOT_THRESHOLD_METERS) {
    return "Same spot";
  }
  if (unit === "mi") {
    const miles = meters / METERS_PER_MILE;
    if (miles < 0.1) {
      const feet = meters * FEET_PER_METER;
      const rounded = Math.max(50, Math.round(feet / 50) * 50);
      return `${rounded} ft`;
    }
    if (miles < 10) {
      const oneDec = Math.round(miles * 10) / 10;
      return oneDec >= 10 ? "10 mi" : `${oneDec.toFixed(1)} mi`;
    }
    return `${Math.round(miles)} mi`;
  }

  if (meters < 1000) {
    const rounded = Math.round(meters / 10) * 10;
    return rounded >= 1000 ? "1.0 km" : `${rounded} m`;
  }
  const km = meters / 1000;
  if (km < 10) {
    const oneDec = Math.round(km * 10) / 10;
    return oneDec >= 10 ? "10 km" : `${oneDec.toFixed(1)} km`;
  }
  return `${Math.round(km)} km`;
}

export function formatDuration(seconds: number): string {
  const clamped = Math.max(0, Math.round(seconds));
  if (clamped < 60) {
    return "< 1 min";
  }
  const totalMinutes = Math.round(clamped / 60);
  if (totalMinutes < 60) {
    return `${totalMinutes} min`;
  }
  const hours = Math.floor(totalMinutes / 60);
  const mins = totalMinutes % 60;
  return mins === 0 ? `${hours}h` : `${hours}h ${mins}m`;
}

export function formatRouteLabel(
  distanceMeters: number,
  durationSeconds: number | null,
  unit: DistanceUnit,
  isEstimate: boolean,
  isSameSpotLeg: boolean,
): string {
  if (isSameSpotLeg || distanceMeters < SAME_SPOT_THRESHOLD_METERS) {
    return "Same spot";
  }
  const distText = formatDistance(distanceMeters, unit);
  if (isEstimate || durationSeconds === null) {
    return `~${distText}`;
  }
  return `${formatDuration(durationSeconds)} · ${distText}`;
}

export function formatDayTravelSummaryText(
  summary: Pick<
    DayTravelSummary,
    "totalDistanceMeters" | "totalDurationSeconds" | "routedLegCount" | "hasEstimates"
  >,
  unit: DistanceUnit = DEFAULT_DISTANCE_UNIT,
): string {
  if (summary.totalDistanceMeters === 0 && !summary.hasEstimates) {
    return "Same spot";
  }
  const dist = formatDistance(summary.totalDistanceMeters, unit);
  if (!summary.hasEstimates) {
    return `${formatDuration(summary.totalDurationSeconds)} · ${dist}`;
  }
  if (summary.routedLegCount > 0) {
    return `${formatDuration(summary.totalDurationSeconds)} · ~${dist}`;
  }
  return `~${dist}`;
}

export function buildAppleMapsUrl(
  location: Pick<Location, "name" | "latitude" | "longitude">,
): string {
  const lat = location.latitude.toFixed(6);
  const lng = location.longitude.toFixed(6);
  const q = encodeURIComponent(location.name.trim() || `${lat}, ${lng}`);
  return `https://maps.apple.com/?ll=${lat},${lng}&q=${q}`;
}

export function computeTripLocationRegion(
  locations: readonly Location[],
): LocationSearchRegion | null {
  if (locations.length === 0) return null;

  let minLat = Infinity;
  let maxLat = -Infinity;
  let minLng = Infinity;
  let maxLng = -Infinity;

  for (const loc of locations) {
    if (!isValidCoordinates(loc.latitude, loc.longitude)) continue;
    if (loc.latitude < minLat) minLat = loc.latitude;
    if (loc.latitude > maxLat) maxLat = loc.latitude;
    if (loc.longitude < minLng) minLng = loc.longitude;
    if (loc.longitude > maxLng) maxLng = loc.longitude;
  }

  if (!Number.isFinite(minLat) || !Number.isFinite(minLng)) return null;

  const centerLat = (minLat + maxLat) / 2;
  const centerLng = (minLng + maxLng) / 2;
  const spanLatDelta = Math.min(180, Math.max(0.2, (maxLat - minLat) * 1.35));
  const spanLngDelta = Math.min(360, Math.max(0.2, (maxLng - minLng) * 1.35));

  return {
    centerLat,
    centerLng,
    spanLatDelta,
    spanLngDelta,
  };
}

export function resolveEffectiveEntryLocation(
  entry: ScheduleEntry,
): Location | null {
  if (entry.cardId !== null) {
    return entry.linkedCard?.location ?? null;
  }
  return entry.location ?? null;
}

function entryDisplayTitle(entry: ScheduleEntry): string {
  if (entry.linkedCard) {
    return (
      entry.linkedCard.title?.trim() ||
      entry.linkedCard.sourceUrl?.trim() ||
      "Untitled Card"
    );
  }
  return entry.title?.trim() || "Untitled";
}

export function computeDayTravelSummary(
  day: ScheduleDay,
  defaultMode: TravelMode,
  routeMap: ReadonlyMap<string, RouteEstimate>,
): DayTravelSummary {
  const legs: TravelLeg[] = [];
  let prev: {
    entry: ScheduleEntry;
    location: Location;
    sectionId: string;
  } | null = null;

  for (const section of day.sections) {
    for (const entry of section.entries) {
      const location = resolveEffectiveEntryLocation(entry);
      if (!location) continue;

      if (prev) {
        const travelMode = entry.travelModeOverride ?? defaultMode;
        const isModeOverride =
          entry.travelModeOverride !== null &&
          entry.travelModeOverride !== undefined;
        const straightMeters = haversineMeters(
          prev.location.latitude,
          prev.location.longitude,
          location.latitude,
          location.longitude,
        );

        let distanceMeters: number;
        let durationSeconds: number | null;
        let isEstimate: boolean;
        let isSameSpotLeg: boolean;

        if (straightMeters < SAME_SPOT_THRESHOLD_METERS) {
          distanceMeters = 0;
          durationSeconds = 0;
          isEstimate = false;
          isSameSpotLeg = true;
        } else {
          const key = routeCacheKeyString(
            prev.location.latitude,
            prev.location.longitude,
            location.latitude,
            location.longitude,
            travelMode,
          );
          const cached = routeMap.get(key);
          if (cached && cached.source === "same_spot") {
            distanceMeters = 0;
            durationSeconds = 0;
            isEstimate = false;
            isSameSpotLeg = true;
          } else if (
            cached &&
            (cached.source === "cache" || cached.source === "mapkit")
          ) {
            distanceMeters = cached.distanceMeters;
            durationSeconds = cached.durationSeconds;
            isEstimate = cached.durationSeconds === null;
            isSameSpotLeg = false;
          } else {
            distanceMeters = Math.round(straightMeters);
            durationSeconds = null;
            isEstimate = true;
            isSameSpotLeg = false;
          }
        }

        legs.push({
          dayId: day.id,
          fromEntryId: prev.entry.id,
          fromTitle: entryDisplayTitle(prev.entry),
          fromSectionId: prev.sectionId,
          toEntryId: entry.id,
          toTitle: entryDisplayTitle(entry),
          toSectionId: section.id,
          crossesSection: prev.sectionId !== section.id,
          origin: prev.location,
          destination: location,
          travelMode,
          isModeOverride,
          distanceMeters,
          durationSeconds,
          isEstimate,
          isSameSpot: isSameSpotLeg,
        });
      }

      prev = { entry, location, sectionId: section.id };
    }
  }

  let totalDistanceMeters = 0;
  let totalDurationSeconds = 0;
  let routedLegCount = 0;
  let estimatedLegCount = 0;

  for (const leg of legs) {
    totalDistanceMeters += leg.distanceMeters;
    if (leg.durationSeconds !== null) {
      totalDurationSeconds += leg.durationSeconds;
    }
    if (leg.isEstimate) {
      estimatedLegCount += 1;
    } else if (!leg.isSameSpot) {
      routedLegCount += 1;
    }
  }

  return {
    dayId: day.id,
    legCount: legs.length,
    totalDistanceMeters,
    totalDurationSeconds,
    routedLegCount,
    estimatedLegCount,
    hasEstimates: estimatedLegCount > 0,
    legs,
  };
}

export function computeTripTravelSummaries(
  days: readonly ScheduleDay[],
  defaultMode: TravelMode,
  routeMap: ReadonlyMap<string, RouteEstimate>,
): DayTravelSummary[] {
  return days.map((day) => computeDayTravelSummary(day, defaultMode, routeMap));
}
