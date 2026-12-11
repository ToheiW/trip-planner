import { describe, expect, it } from "vitest";
import { quantizeCoordE5, routeCacheKeyString } from "./location";
import {
  computeMapBoundingRegion,
  formatCompactDayPill,
  makeMapRouteLegId,
  projectTripMap,
  SINGLE_MARKER_SPAN_LAT_DELTA,
  toNativeMapMarkers,
} from "./mapProjection";
import type { Card, Category, RouteEstimate, ScheduleDay } from "./types";

const now = "2026-01-01T00:00:00Z";

function makeCategory(id: string, name: string, color: string, sortOrder = 0): Category {
  return { id, tripId: "t1", name, color, sortOrder, createdAt: now, updatedAt: now };
}

function makeCard(overrides: Partial<Card> & { id: string }): Card {
  return {
    tripId: "t1",
    groupId: null,
    categoryId: null,
    sortOrder: 0,
    title: "Card",
    notes: null,
    sourceUrl: null,
    imagePath: null,
    imageFit: "fill",
    posX: 0,
    posY: 0,
    width: 240,
    imageHeight: 160,
    createdAt: now,
    updatedAt: now,
    ...overrides,
  };
}

describe("mapProjection", () => {
  const categories: Category[] = [
    makeCategory("cat-go", "Places to Go", "sky", 0),
    makeCategory("cat-eat", "Places to Eat", "peach", 1),
    makeCategory("cat-stay", "Places to Stay", "lavender", 2),
  ];

  const hotelCard = makeCard({
    id: "c-hotel",
    title: "Park Hyatt Kyoto",
    categoryId: "cat-stay",
    location: { name: "Park Hyatt", address: "Higashiyama, Kyoto", latitude: 34.998, longitude: 135.781 },
  });

  const templeCard = makeCard({
    id: "c-temple",
    title: "Kiyomizu-dera",
    categoryId: "cat-go",
    location: { name: "Kiyomizu-dera", address: "1-294 Kiyomizu", latitude: 34.9949, longitude: 135.785 },
  });

  const unscheduledRamenCard = makeCard({
    id: "c-ramen",
    title: "Gion Ramen",
    categoryId: "cat-eat",
    location: { name: "Gion Ramen", address: "Gion, Kyoto", latitude: 35.0037, longitude: 135.7756 },
  });

  const unlocatedCard = makeCard({
    id: "c-notes",
    title: "Packing List",
    categoryId: null,
    location: null,
  });

  const scheduleDays: ScheduleDay[] = [
    {
      id: "day-1",
      tripId: "t1",
      sortOrder: 0,
      sections: [
        {
          id: "s1-all",
          dayId: "day-1",
          name: "All-Day",
          isDefaultAllDay: true,
          sortOrder: 0,
          entries: [
            {
              id: "e1",
              sectionId: "s1-all",
              cardId: hotelCard.id,
              title: null,
              notes: "Check in",
              sortOrder: 0,
              linkedCard: hotelCard,
            },
            {
              id: "e2",
              sectionId: "s1-all",
              cardId: null,
              title: "Kyoto Station",
              notes: "Shinkansen arrival",
              categoryId: null,
              location: { name: "Kyoto Station", address: "Shimogyo Ward", latitude: 34.9858, longitude: 135.7588 },
              sortOrder: 1,
              linkedCard: null,
            },
            {
              id: "e3",
              sectionId: "s1-all",
              cardId: null,
              title: "Buy ICOCA card",
              notes: null,
              location: null,
              sortOrder: 2,
              linkedCard: null,
            },
          ],
        },
        {
          id: "s1-eve",
          dayId: "day-1",
          name: "Evening",
          isDefaultAllDay: false,
          sortOrder: 1,
          entries: [
            {
              id: "e4",
              sectionId: "s1-eve",
              cardId: hotelCard.id,
              title: null,
              notes: "Return to hotel",
              sortOrder: 0,
              linkedCard: hotelCard,
            },
          ],
        },
      ],
    },
    {
      id: "day-2",
      tripId: "t1",
      sortOrder: 1,
      sections: [
        {
          id: "s2-all",
          dayId: "day-2",
          name: "All-Day",
          isDefaultAllDay: true,
          sortOrder: 0,
          entries: [
            {
              id: "e5",
              sectionId: "s2-all",
              cardId: templeCard.id,
              title: null,
              notes: null,
              sortOrder: 0,
              linkedCard: templeCard,
            },
          ],
        },
      ],
    },
    {
      id: "day-3",
      tripId: "t1",
      sortOrder: 2,
      sections: [
        {
          id: "s3-all",
          dayId: "day-3",
          name: "All-Day",
          isDefaultAllDay: true,
          sortOrder: 0,
          entries: [
            {
              id: "e6",
              sectionId: "s3-all",
              cardId: hotelCard.id,
              title: null,
              notes: "Check out",
              sortOrder: 0,
              linkedCard: hotelCard,
            },
          ],
        },
      ],
    },
  ];

  const cards = [hotelCard, templeCard, unscheduledRamenCard, unlocatedCard];

  it("plots all located Cards and standalone Schedule Entries, deduplicating multi-day Cards in All view", () => {
    const result = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "all",
      categoryFilter: null,
    });

    expect(result.allLocatedCount).toBe(4);
    expect(result.markers).toHaveLength(4);
    // 1 unlocated Card + 1 unlocated standalone Schedule Entry
    expect(result.unlocatedCount).toBe(2);

    const hotel = result.markers.find((m) => m.id === "card:c-hotel");
    expect(hotel).toBeDefined();
    expect(hotel?.scheduled).toBe(true);
    expect(hotel?.dayIndices).toEqual([0, 2]);
    expect(hotel?.dayBadge).toBe("D1 · D3");
    expect(hotel?.occurrences).toHaveLength(3);
    expect(hotel?.categoryColor).toBe("lavender");
    expect(hotel?.displayPriority).toBe("high");

    const ramen = result.markers.find((m) => m.id === "card:c-ramen");
    expect(ramen?.scheduled).toBe(false);
    expect(ramen?.dayBadge).toBeNull();
    expect(ramen?.displayPriority).toBe("low");

    const station = result.markers.find((m) => m.id === "entry:e2");
    expect(station?.kind).toBe("standalone_entry");
    expect(station?.scheduled).toBe(true);
    expect(station?.dayBadge).toBe("D1");
    expect(station?.categoryColor).toBeNull();
  });

  it("filters by Unscheduled scope and computes unscheduled unlocated count", () => {
    const result = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "unscheduled",
      categoryFilter: null,
    });

    expect(result.allLocatedCount).toBe(4);
    expect(result.markers.map((m) => m.id)).toEqual(["card:c-ramen"]);
    expect(result.unlocatedCount).toBe(1);
    expect(result.categoryCounts.get("cat-eat")).toBe(1);
    expect(result.uncategorizedCount).toBe(0);
  });

  it("projects single-Day scope chronologically and combines revisited Card stop numbers", () => {
    const result = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "day-1",
      categoryFilter: null,
    });

    expect(result.markers.map((m) => m.id)).toEqual(["card:c-hotel", "entry:e2"]);
    expect(result.markers[0].glyphText).toBe("1, 3");
    expect(result.markers[0].stopNumbers).toEqual([1, 3]);
    expect(result.markers[0].displayPriority).toBe("required");
    expect(result.markers[1].glyphText).toBe("2");
    // e3 is unlocated on Day 1
    expect(result.unlocatedCount).toBe(1);
  });

  it("applies Scope and Category filters independently while preserving Trip region on empty filter", () => {
    const emptyFilter = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "day-2",
      categoryFilter: "cat-eat",
    });

    expect(emptyFilter.allLocatedCount).toBe(4);
    expect(emptyFilter.scopeItems).toHaveLength(1);
    expect(emptyFilter.markers).toHaveLength(0);
    expect(emptyFilter.region).toBeNull();
    expect(emptyFilter.tripRegion).not.toBeNull();

    const uncat = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "all",
      categoryFilter: "uncategorized",
    });
    expect(uncat.markers.map((m) => m.id)).toEqual(["entry:e2"]);
  });

  it("computes ~1.5 km neighborhood span for a single marker and padded bounds for multiple markers", () => {
    expect(computeMapBoundingRegion([])).toBeNull();

    const single = computeMapBoundingRegion([templeCard.location!]);
    expect(single).not.toBeNull();
    expect(single!.centerLat).toBeCloseTo(34.9949, 5);
    expect(single!.centerLng).toBeCloseTo(135.785, 5);
    expect(single!.spanLatDelta).toBeCloseTo(SINGLE_MARKER_SPAN_LAT_DELTA, 5);
    expect(single!.spanLngDelta).toBeGreaterThan(SINGLE_MARKER_SPAN_LAT_DELTA);

    const multi = computeMapBoundingRegion([
      { name: "A", address: null, latitude: 35.0, longitude: 135.0 },
      { name: "B", address: null, latitude: 36.0, longitude: 137.0 },
    ]);
    expect(multi).not.toBeNull();
    expect(multi!.centerLat).toBeCloseTo(35.5, 5);
    expect(multi!.centerLng).toBeCloseTo(136.0, 5);
    expect(multi!.spanLatDelta).toBeCloseTo(1.35, 5);
    expect(multi!.spanLngDelta).toBeCloseTo(2.7, 5);
  });

  it("maps projected items cleanly to NativeMapMarker payloads and formats compact day pills", () => {
    expect(formatCompactDayPill([])).toBeNull();
    expect(formatCompactDayPill([2, 0, 2])).toBe("D1 · D3");

    const result = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "all",
      categoryFilter: null,
    });
    const nativeMarkers = toNativeMapMarkers(result.markers);
    expect(nativeMarkers).toHaveLength(4);
    expect(nativeMarkers[0]).toMatchObject({
      id: "card:c-hotel",
      categoryColor: "lavender",
      scheduled: true,
      displayPriority: "high",
      clusteringIdentifier: "trip-locations",
    });
  });

  it("projects single-Day chronological dayStops (including 1, 4 revisits) and solid vs dashed Travel Leg polylines", () => {
    const dayWithRevisit: ScheduleDay = {
      id: "day-revisit",
      tripId: "t1",
      sortOrder: 0,
      sections: [
        {
          id: "sec-am",
          dayId: "day-revisit",
          name: "Morning",
          isDefaultAllDay: false,
          sortOrder: 0,
          entries: [
            {
              id: "e-stop-1",
              sectionId: "sec-am",
              cardId: hotelCard.id,
              title: null,
              notes: "Depart hotel",
              sortOrder: 0,
              linkedCard: hotelCard,
            },
            {
              id: "e-stop-2",
              sectionId: "sec-am",
              cardId: templeCard.id,
              title: null,
              notes: "Visit temple",
              sortOrder: 1,
              linkedCard: templeCard,
            },
            {
              id: "e-stop-3",
              sectionId: "sec-am",
              cardId: unscheduledRamenCard.id,
              title: null,
              notes: "Lunch",
              travelModeOverride: "transit",
              sortOrder: 2,
              linkedCard: unscheduledRamenCard,
            },
          ],
        },
        {
          id: "sec-pm",
          dayId: "day-revisit",
          name: "Evening",
          isDefaultAllDay: false,
          sortOrder: 1,
          entries: [
            {
              id: "e-stop-4",
              sectionId: "sec-pm",
              cardId: hotelCard.id,
              title: null,
              notes: "Return to hotel",
              travelModeOverride: "walking",
              sortOrder: 0,
              linkedCard: hotelCard,
            },
          ],
        },
      ],
    };

    const leg1Key = routeCacheKeyString(
      hotelCard.location!.latitude,
      hotelCard.location!.longitude,
      templeCard.location!.latitude,
      templeCard.location!.longitude,
      "driving",
    );
    const leg2Key = routeCacheKeyString(
      templeCard.location!.latitude,
      templeCard.location!.longitude,
      unscheduledRamenCard.location!.latitude,
      unscheduledRamenCard.location!.longitude,
      "transit",
    );

    const routeMap = new Map<string, RouteEstimate>([
      [
        leg1Key,
        {
          originLatE5: quantizeCoordE5(hotelCard.location!.latitude),
          originLngE5: quantizeCoordE5(hotelCard.location!.longitude),
          destLatE5: quantizeCoordE5(templeCard.location!.latitude),
          destLngE5: quantizeCoordE5(templeCard.location!.longitude),
          travelMode: "driving",
          distanceMeters: 950,
          durationSeconds: 300,
          source: "cache",
          fetchedAt: now,
          polyline: [
            [34.998, 135.781],
            [34.9965, 135.783],
            [34.9949, 135.785],
          ],
        },
      ],
      [
        leg2Key,
        {
          originLatE5: quantizeCoordE5(templeCard.location!.latitude),
          originLngE5: quantizeCoordE5(templeCard.location!.longitude),
          destLatE5: quantizeCoordE5(unscheduledRamenCard.location!.latitude),
          destLngE5: quantizeCoordE5(unscheduledRamenCard.location!.longitude),
          travelMode: "transit",
          distanceMeters: 1600,
          durationSeconds: 720,
          source: "mapkit",
          fetchedAt: now,
          polyline: null,
        },
      ],
    ]);

    const leg1Id = makeMapRouteLegId("day-revisit", "e-stop-1", "e-stop-2");
    const result = projectTripMap({
      cards,
      scheduleDays: [dayWithRevisit],
      categories,
      scopeFilter: "day-revisit",
      categoryFilter: null,
      defaultTravelMode: "driving",
      routeMap,
      routesEnabled: true,
      focusedLegId: leg1Id,
    });

    // Deduplicated markers merge revisit stop numbers into "1, 4"
    expect(result.markers).toHaveLength(3);
    const hotelMarker = result.markers.find((m) => m.id === "card:c-hotel");
    expect(hotelMarker?.glyphText).toBe("1, 4");
    expect(hotelMarker?.stopNumbers).toEqual([1, 4]);
    expect(hotelMarker?.displayPriority).toBe("required");

    // Chronological dayStops lists all 4 stops in order
    expect(result.dayStops.map((s) => `${s.stopNumber}:${s.title}`)).toEqual([
      "1:Park Hyatt Kyoto",
      "2:Kiyomizu-dera",
      "3:Gion Ramen",
      "4:Park Hyatt Kyoto",
    ]);

    // 3 route legs: leg 1 solid cached driving, leg 2 dashed transit, leg 3 dashed loading walking
    expect(result.routeLegs).toHaveLength(3);
    expect(result.polylines).toHaveLength(3);
    expect(result.polylines[0]).toMatchObject({
      id: leg1Id,
      dashed: false,
      highlighted: true,
      dimmed: false,
      coordinates: [
        [34.998, 135.781],
        [34.9965, 135.783],
        [34.9949, 135.785],
      ],
    });
    expect(result.polylines[1]).toMatchObject({
      dashed: true,
      highlighted: false,
      dimmed: true,
    });
    expect(result.polylines[1].coordinates).toHaveLength(2);
    expect(result.polylines[2]).toMatchObject({
      dashed: true,
      highlighted: false,
      dimmed: true,
    });
  });

  it("pauses Day routes when a Category filter hides intermediate stops and respects All-view route toggle", () => {
    // Filtering Day 1 by Places to Stay hides Kyoto Station (uncategorized) -> routes paused
    const paused = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "day-1",
      categoryFilter: "cat-stay",
      routesEnabled: true,
    });
    expect(paused.routesPausedByCategoryFilter).toBe(true);
    expect(paused.routeLegs).toHaveLength(0);
    expect(paused.polylines).toHaveLength(0);

    // All view defaults routesEnabled to false; enabling it projects Day 1's 2 legs
    const allOff = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "all",
      categoryFilter: null,
    });
    expect(allOff.routesAvailable).toBe(true);
    expect(allOff.polylines).toHaveLength(0);

    const allOn = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "all",
      categoryFilter: null,
      routesEnabled: true,
    });
    expect(allOn.polylines).toHaveLength(2);

    // Unscheduled scope disables routes
    const unsched = projectTripMap({
      cards,
      scheduleDays,
      categories,
      scopeFilter: "unscheduled",
      categoryFilter: null,
      routesEnabled: true,
    });
    expect(unsched.routesAvailable).toBe(false);
    expect(unsched.polylines).toHaveLength(0);
  });
});
