import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { Card, ScheduleDay, Trip } from "./lib/domain/types";
import { createStubServices, makeDefaultCategories, makeScheduleDays } from "./test/stubServices";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "t1",
    title: "Kyoto Spring",
    startDate: "2026-04-01",
    currency: "JPY",
    budgetMinor: null,
    cameraX: 0,
    cameraY: 0,
    cameraZoom: 1,
    cameraInitialized: false,
    dayCount: 3,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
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
    posX: 80,
    posY: 80,
    width: 240,
    imageHeight: 160,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function makeRichMapScenario() {
  const trip = makeTrip();
  const categories = makeDefaultCategories(trip.id);
  const hotel = makeCard({
    id: "c-hotel",
    title: "Park Hyatt Kyoto",
    categoryId: categories[2].id,
    location: { name: "Park Hyatt Kyoto", address: "Higashiyama Ward", latitude: 34.998, longitude: 135.781 },
  });
  const ramen = makeCard({
    id: "c-ramen",
    title: "Gion Ramen",
    categoryId: categories[1].id,
    location: { name: "Gion Ramen", address: "Gion, Kyoto", latitude: 35.0037, longitude: 135.7756 },
  });
  const unlocated = makeCard({
    id: "c-notes",
    title: "Packing List",
    categoryId: null,
    location: null,
  });

  const days: ScheduleDay[] = makeScheduleDays(trip);
  days[0].sections[0].entries = [
    {
      id: "e-hotel-1",
      sectionId: days[0].sections[0].id,
      cardId: hotel.id,
      title: null,
      notes: "Check in",
      sortOrder: 0,
      linkedCard: hotel,
    },
    {
      id: "e-station",
      sectionId: days[0].sections[0].id,
      cardId: null,
      title: "Kyoto Station",
      notes: null,
      categoryId: null,
      location: { name: "Kyoto Station", address: "Shimogyo Ward", latitude: 34.9858, longitude: 135.7588 },
      sortOrder: 1,
      linkedCard: null,
    },
  ];
  days[2].sections[0].entries = [
    {
      id: "e-hotel-3",
      sectionId: days[2].sections[0].id,
      cardId: hotel.id,
      title: null,
      notes: "Check out",
      sortOrder: 0,
      linkedCard: hotel,
    },
  ];

  return createStubServices({
    trips: [trip],
    snapshots: {
      [trip.id]: {
        cards: [hotel, ramen, unlocated],
        groups: [],
        categories,
        scheduleDays: days,
      },
    },
  });
}

describe("Map Workspace Tab & View", () => {
  it("supports 3 peer workspace tabs with Cmd+1/2/3, Cmd+. cycling, and Arrow/Home/End navigation", async () => {
    const adapter = makeRichMapScenario();
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    const tablist = screen.getByRole("tablist", { name: /Trip workspace views/i });
    const canvasTab = within(tablist).getByRole("tab", { name: /^Canvas$/i });
    const scheduleTab = within(tablist).getByRole("tab", { name: /Schedule/i });
    const mapTab = within(tablist).getByRole("tab", { name: /^Map$/i });

    expect(canvasTab).toHaveAttribute("aria-selected", "true");

    // Cmd+3 -> Map, Cmd+2 -> Schedule, Cmd+1 -> Canvas
    await fireEvent.keyDown(window, { key: "3", metaKey: true });
    expect(mapTab).toHaveAttribute("aria-selected", "true");
    expect(await screen.findByRole("toolbar", { name: "Map Toolbar" })).toBeInTheDocument();

    await fireEvent.keyDown(window, { key: "2", metaKey: true });
    expect(scheduleTab).toHaveAttribute("aria-selected", "true");

    await fireEvent.keyDown(window, { key: "1", metaKey: true });
    expect(canvasTab).toHaveAttribute("aria-selected", "true");

    // Cmd+. cycles Canvas -> Schedule -> Map -> Canvas
    await fireEvent.keyDown(window, { key: ".", metaKey: true });
    expect(scheduleTab).toHaveAttribute("aria-selected", "true");
    await fireEvent.keyDown(window, { key: ".", metaKey: true });
    expect(mapTab).toHaveAttribute("aria-selected", "true");
    await fireEvent.keyDown(window, { key: ".", metaKey: true });
    expect(canvasTab).toHaveAttribute("aria-selected", "true");

    // ArrowLeft wraps Canvas -> Map, Home -> Canvas, End -> Map
    canvasTab.focus();
    await fireEvent.keyDown(canvasTab, { key: "ArrowLeft" });
    expect(mapTab).toHaveAttribute("aria-selected", "true");
    await fireEvent.keyDown(mapTab, { key: "Home" });
    expect(canvasTab).toHaveAttribute("aria-selected", "true");
    await fireEvent.keyDown(canvasTab, { key: "End" });
    expect(mapTab).toHaveAttribute("aria-selected", "true");
  });

  it("shows empty-Trip state with Go to Canvas CTA and hides native map when 0 items are located", async () => {
    const trip = makeTrip();
    const adapter = createStubServices({
      trips: [trip],
      snapshots: {
        [trip.id]: {
          cards: [makeCard({ id: "c1", title: "No Pin Card", location: null })],
          groups: [],
          categories: makeDefaultCategories(trip.id),
          scheduleDays: makeScheduleDays(trip),
        },
      },
    });

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    expect(await screen.findByTestId("map-empty-trip")).toBeInTheDocument();
    expect(adapter.maps?.hideNativeMap).toHaveBeenCalled();

    await fireEvent.click(screen.getByRole("button", { name: /Go to Canvas/i }));
    expect(screen.getByRole("tab", { name: /^Canvas$/i })).toHaveAttribute("aria-selected", "true");
  });

  it("plots deduplicated multi-day Cards, standalone Entries, unlocated count, filters, style toggle, and empty-filter reset", async () => {
    const adapter = makeRichMapScenario();
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    const panel = await screen.findByRole("complementary", { name: /Map locations panel/i });

    expect(panel).toHaveTextContent("3 locations");
    expect(panel).toHaveTextContent("Park Hyatt Kyoto");
    expect(panel).toHaveTextContent("D1 · D3");
    expect(panel).toHaveTextContent("Gion Ramen");
    expect(panel).toHaveTextContent("Unscheduled");
    expect(panel).toHaveTextContent("Kyoto Station");
    expect(screen.getByTestId("map-unlocated-footer")).toHaveTextContent("1 item has no Location");

    // Stub map surface shows 3 markers and responds to style switching
    const stub = screen.getByTestId("map-stub-surface");
    expect(stub).toHaveAttribute("data-map-style", "standard");
    await fireEvent.click(screen.getByRole("button", { name: /^Satellite$/i }));
    expect(stub).toHaveAttribute("data-map-style", "satellite");

    // Filter to Unscheduled -> only Gion Ramen
    const scopeGroup = screen.getByRole("group", { name: /Filter by scope or day/i });
    await fireEvent.click(within(scopeGroup).getByRole("button", { name: /^Unscheduled$/i }));
    expect(panel).toHaveTextContent("1 location");
    expect(within(panel).queryByText("Park Hyatt Kyoto")).not.toBeInTheDocument();

    // Filter to Day 2 (which has 0 entries) -> empty-filter state in panel while map stays visible
    await fireEvent.click(within(scopeGroup).getByRole("button", { name: /^Day 2$/i }));
    expect(screen.getByTestId("map-empty-filter")).toBeInTheDocument();
    expect(screen.getByTestId("map-stub-surface")).toBeInTheDocument();

    // Show All resets back to 3 locations
    await fireEvent.click(screen.getByRole("button", { name: /^Show All$/i }));
    expect(panel).toHaveTextContent("3 locations");

    // Collapsing left panel hides it and keeps map surface visible
    await fireEvent.click(screen.getByRole("button", { name: /Collapse locations panel/i }));
    expect(screen.queryByRole("complementary", { name: /Map locations panel/i })).not.toBeInTheDocument();
    expect(screen.getByTestId("map-stub-surface")).toBeInTheDocument();
  });

  it("focuses marker on row/stub click, preserves session camera across tab switches, and hides native map on modal open or tab exit", async () => {
    const adapter = makeRichMapScenario();
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    await screen.findByTestId("map-stub-surface");

    await waitFor(() => {
      expect(adapter.maps?.fitNativeMap).toHaveBeenCalledTimes(1);
    });

    // Click a list row -> focuses marker
    const panel = screen.getByRole("complementary", { name: /Map locations panel/i });
    await fireEvent.click(within(panel).getByRole("option", { name: /Park Hyatt Kyoto/i }));
    expect(adapter.maps?.focusNativeMapMarker).toHaveBeenCalledWith(
      "card:c-hotel",
      34.998,
      135.781,
      expect.any(Boolean),
    );

    // Flip to Canvas and back to Map -> hides native map on exit, does NOT force-refit on return
    vi.mocked(adapter.maps!.hideNativeMap!).mockClear();
    await fireEvent.click(screen.getByRole("tab", { name: /^Canvas$/i }));
    expect(adapter.maps?.hideNativeMap).toHaveBeenCalled();

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    await screen.findByTestId("map-stub-surface");
    expect(adapter.maps?.fitNativeMap).toHaveBeenCalledTimes(1);

    // Clicking Fit All explicitly fits again
    await fireEvent.click(screen.getByRole("button", { name: /Fit All/i }));
    expect(adapter.maps?.fitNativeMap).toHaveBeenCalledTimes(2);

    // Opening Edit Trip modal immediately hides native map and hides stub surface
    vi.mocked(adapter.maps!.hideNativeMap!).mockClear();
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    await waitFor(() => {
      expect(adapter.maps?.hideNativeMap).toHaveBeenCalled();
    });
    expect(screen.queryByTestId("map-stub-surface")).not.toBeInTheDocument();

    // Closing modal restores map surface
    await fireEvent.click(screen.getByRole("button", { name: /^Cancel$/i }));
    expect(await screen.findByTestId("map-stub-surface")).toBeInTheDocument();
  });
});
