import { describe, expect, it } from "vitest";
import {
  buildAppleMapsUrl,
  computeDayTravelSummary,
  computeTripLocationRegion,
  computeTripTravelSummaries,
  formatDistance,
  formatDuration,
  formatRouteLabel,
  haversineMeters,
  isSameSpot,
  parseCoordinatesOrMapUrl,
  routeCacheKeyString,
  validateLocation,
} from "./location";
import type { Location, RouteEstimate, ScheduleDay } from "./types";

const KYOTO_STATION: Location = {
  name: "Kyoto Station",
  address: "Shimogyo Ward, Kyoto",
  latitude: 34.985849,
  longitude: 135.758767,
};

const FUSHIMI_INARI: Location = {
  name: "Fushimi Inari",
  address: "68 Fukakusa Yabunouchicho, Fushimi Ward, Kyoto",
  latitude: 34.96714,
  longitude: 135.772672,
};

const KIYOMIZU: Location = {
  name: "Kiyomizu-dera",
  address: "1-294 Kiyomizu, Higashiyama Ward, Kyoto",
  latitude: 34.994856,
  longitude: 135.785046,
};

describe("location domain helpers", () => {
  it("computes Haversine distance and < 50m same-spot threshold", () => {
    const meters = haversineMeters(
      KYOTO_STATION.latitude,
      KYOTO_STATION.longitude,
      FUSHIMI_INARI.latitude,
      FUSHIMI_INARI.longitude,
    );
    expect(meters).toBeGreaterThan(2_300);
    expect(meters).toBeLessThan(2_600);
    expect(isSameSpot(35.71476, 139.79665, 35.7148, 139.79668)).toBe(true);
    expect(
      isSameSpot(
        KYOTO_STATION.latitude,
        KYOTO_STATION.longitude,
        FUSHIMI_INARI.latitude,
        FUSHIMI_INARI.longitude,
      ),
    ).toBe(false);
  });

  it("parses raw coordinates, Apple Maps URLs, and Google Maps URLs", () => {
    expect(parseCoordinatesOrMapUrl("35.7148, 139.7967")).toEqual({
      latitude: 35.7148,
      longitude: 139.7967,
      labelHint: null,
    });
    expect(parseCoordinatesOrMapUrl("(-33.8688, 151.2093)")).toEqual({
      latitude: -33.8688,
      longitude: 151.2093,
      labelHint: null,
    });
    expect(
      parseCoordinatesOrMapUrl(
        "https://maps.apple.com/?ll=35.7148,139.7967&q=Senso-ji%20Temple",
      ),
    ).toEqual({
      latitude: 35.7148,
      longitude: 139.7967,
      labelHint: "Senso-ji Temple",
    });
    expect(
      parseCoordinatesOrMapUrl(
        "https://www.google.com/maps/place/Senso-ji/@35.714765,139.796655,17z/data=!3m1!4b1!4m5!3m4!1s0x0:0x0!8m2!3d35.714800!4d139.796700",
      ),
    ).toEqual({
      latitude: 35.7148,
      longitude: 139.7967,
      labelHint: "Senso-ji",
    });
    expect(
      parseCoordinatesOrMapUrl("https://maps.google.com/?q=34.9858,135.7588"),
    ).toEqual({
      latitude: 34.9858,
      longitude: 135.7588,
      labelHint: null,
    });

    // Reject out-of-range coordinates or plain search text
    expect(parseCoordinatesOrMapUrl("95.0, 139.7")).toBeNull();
    expect(parseCoordinatesOrMapUrl("35.7, 200.0")).toBeNull();
    expect(parseCoordinatesOrMapUrl("Senso-ji Temple")).toBeNull();
  });

  it("validates Location bounds and trims fields", () => {
    expect(
      validateLocation({
        name: "  Senso-ji  ",
        address: "  Asakusa  ",
        latitude: 35.7148,
        longitude: 139.7967,
      }),
    ).toEqual({
      ok: true,
      value: {
        name: "Senso-ji",
        address: "Asakusa",
        latitude: 35.7148,
        longitude: 139.7967,
      },
    });
    expect(
      validateLocation({ name: "  ", address: null, latitude: 0, longitude: 0 }).ok,
    ).toBe(false);
    expect(
      validateLocation({ name: "Bad", address: null, latitude: 91, longitude: 0 }).ok,
    ).toBe(false);
    expect(
      validateLocation({ name: "Bad", address: null, latitude: 0, longitude: -181 }).ok,
    ).toBe(false);
  });

  it("formats metric and imperial distances, durations, and route labels", () => {
    expect(formatDistance(20, "km")).toBe("Same spot");
    expect(formatDistance(354, "km")).toBe("350 m");
    expect(formatDistance(1_420, "km")).toBe("1.4 km");
    expect(formatDistance(14_200, "km")).toBe("14 km");

    expect(formatDistance(20, "mi")).toBe("Same spot");
    expect(formatDistance(100, "mi")).toBe("350 ft");
    expect(formatDistance(3_700, "mi")).toBe("2.3 mi");
    expect(formatDistance(29_000, "mi")).toBe("18 mi");

    expect(formatDuration(30)).toBe("< 1 min");
    expect(formatDuration(840)).toBe("14 min");
    expect(formatDuration(4_800)).toBe("1h 20m");
    expect(formatDuration(7_200)).toBe("2h");

    expect(formatRouteLabel(6_200, 840, "km", false, false)).toBe("14 min · 6.2 km");
    expect(formatRouteLabel(6_200, null, "km", true, false)).toBe("~6.2 km");
    expect(formatRouteLabel(0, 0, "km", false, true)).toBe("Same spot");
  });

  it("builds Apple Maps links and Trip search region bias", () => {
    expect(buildAppleMapsUrl(KYOTO_STATION)).toBe(
      "https://maps.apple.com/?ll=34.985849,135.758767&q=Kyoto%20Station",
    );
    expect(computeTripLocationRegion([])).toBeNull();
    const region = computeTripLocationRegion([KYOTO_STATION, FUSHIMI_INARI, KIYOMIZU]);
    expect(region).not.toBeNull();
    expect(region!.centerLat).toBeCloseTo((34.96714 + 34.994856) / 2, 4);
    expect(region!.spanLatDelta).toBeGreaterThanOrEqual(0.2);
  });

  it("chains per-day Travel Legs across sections, skips unlocated entries, and resets per day", () => {
    const days: ScheduleDay[] = [
      {
        id: "day-1",
        tripId: "trip-1",
        sortOrder: 0,
        sections: [
          {
            id: "sec-all-day",
            dayId: "day-1",
            name: "All-Day",
            isDefaultAllDay: true,
            sortOrder: 0,
            entries: [
              {
                id: "e1",
                sectionId: "sec-all-day",
                cardId: null,
                title: "Arrive Kyoto",
                notes: null,
                location: KYOTO_STATION,
                sortOrder: 0,
              },
              {
                id: "e2",
                sectionId: "sec-all-day",
                cardId: null,
                title: "Buy ICOCA",
                notes: null,
                location: null,
                sortOrder: 1,
              },
            ],
          },
          {
            id: "sec-morning",
            dayId: "day-1",
            name: "Morning",
            isDefaultAllDay: false,
            sortOrder: 1,
            entries: [
              {
                id: "e3",
                sectionId: "sec-morning",
                cardId: null,
                title: "Fushimi Inari",
                notes: null,
                location: FUSHIMI_INARI,
                travelModeOverride: "transit",
                sortOrder: 0,
              },
              {
                id: "e4",
                sectionId: "sec-morning",
                cardId: "card-kiyomizu",
                title: null,
                notes: null,
                sortOrder: 1,
                linkedCard: {
                  id: "card-kiyomizu",
                  tripId: "trip-1",
                  groupId: null,
                  categoryId: null,
                  sortOrder: 0,
                  title: "Kiyomizu-dera",
                  notes: null,
                  sourceUrl: null,
                  location: KIYOMIZU,
                  imagePath: null,
                  imageFit: "fill",
                  posX: 0,
                  posY: 0,
                  width: 240,
                  imageHeight: 160,
                  createdAt: "2026-01-01T00:00:00Z",
                  updatedAt: "2026-01-01T00:00:00Z",
                },
              },
            ],
          },
        ],
      },
      {
        id: "day-2",
        tripId: "trip-1",
        sortOrder: 1,
        sections: [
          {
            id: "sec-day2",
            dayId: "day-2",
            name: "All-Day",
            isDefaultAllDay: true,
            sortOrder: 0,
            entries: [
              {
                id: "e5",
                sectionId: "sec-day2",
                cardId: null,
                title: "Departure",
                notes: null,
                location: KYOTO_STATION,
                sortOrder: 0,
              },
            ],
          },
        ],
      },
    ];

    const key = routeCacheKeyString(
      KYOTO_STATION.latitude,
      KYOTO_STATION.longitude,
      FUSHIMI_INARI.latitude,
      FUSHIMI_INARI.longitude,
      "transit",
    );
    const routeMap = new Map<string, RouteEstimate>([
      [
        key,
        {
          originLatE5: 3498585,
          originLngE5: 13575877,
          destLatE5: 3496714,
          destLngE5: 13577267,
          travelMode: "transit",
          distanceMeters: 3_100,
          durationSeconds: 600,
          source: "cache",
          fetchedAt: "2026-01-01T00:00:00Z",
        },
      ],
    ]);

    const summaries = computeTripTravelSummaries(days, "driving", routeMap);
    expect(summaries).toHaveLength(2);

    const day1 = computeDayTravelSummary(days[0], "driving", routeMap);
    expect(day1.legCount).toBe(2);
    expect(day1.routedLegCount).toBe(1);
    expect(day1.estimatedLegCount).toBe(1);
    expect(day1.hasEstimates).toBe(true);
    expect(day1.legs[0]).toMatchObject({
      fromEntryId: "e1",
      toEntryId: "e3",
      crossesSection: true,
      travelMode: "transit",
      isModeOverride: true,
      distanceMeters: 3_100,
      durationSeconds: 600,
      isEstimate: false,
      isSameSpot: false,
    });
    expect(day1.legs[1]).toMatchObject({
      fromEntryId: "e3",
      toEntryId: "e4",
      crossesSection: false,
      travelMode: "driving",
      isModeOverride: false,
      durationSeconds: null,
      isEstimate: true,
      isSameSpot: false,
    });

    // Day 2 resets chain -> 0 legs
    expect(summaries[1].legCount).toBe(0);
  });

  it("does not count SameSpot legs as routed when mixed with StraightLineFallback", () => {
    const day: ScheduleDay = {
      id: "day-mix",
      tripId: "trip-1",
      sortOrder: 0,
      sections: [
        {
          id: "sec-1",
          dayId: "day-mix",
          name: "All-Day",
          isDefaultAllDay: true,
          sortOrder: 0,
          entries: [
            {
              id: "e1",
              sectionId: "sec-1",
              cardId: null,
              title: "Hotel",
              notes: null,
              location: KYOTO_STATION,
              sortOrder: 0,
            },
            {
              id: "e2",
              sectionId: "sec-1",
              cardId: null,
              title: "Hotel Cafe",
              notes: null,
              location: {
                ...KYOTO_STATION,
                latitude: KYOTO_STATION.latitude + 0.00005,
              },
              sortOrder: 1,
            },
            {
              id: "e3",
              sectionId: "sec-1",
              cardId: null,
              title: "Fushimi Inari",
              notes: null,
              location: FUSHIMI_INARI,
              sortOrder: 2,
            },
          ],
        },
      ],
    };

    const summary = computeDayTravelSummary(day, "walking", new Map());
    expect(summary.legCount).toBe(2);
    expect(summary.legs[0].isSameSpot).toBe(true);
    expect(summary.legs[1].isEstimate).toBe(true);
    expect(summary.routedLegCount).toBe(0);
    expect(summary.estimatedLegCount).toBe(1);
    expect(summary.hasEstimates).toBe(true);
  });
});
