import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { quantizeCoordE5 } from "./lib/domain/location";
import type {
  Card,
  NativeMapEvent,
  RouteEstimate,
  RoutePairQuery,
  ScheduleDay,
  Trip,
} from "./lib/domain/types";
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

  it("swaps left panel into Inspector with rich details and dismisses via Back, Escape, stub background, and native events", async () => {
    const trip = makeTrip();
    const categories = makeDefaultCategories(trip.id);
    const hotel = makeCard({
      id: "c-hotel",
      title: "Park Hyatt Kyoto",
      categoryId: categories[2].id,
      imagePath: "images/park-hyatt.jpg",
      priceMinMinor: 8_500_000,
      priceMaxMinor: 12_000_000,
      notes: "Request a pagoda-view suite.",
      location: {
        name: "Park Hyatt Kyoto",
        address: "360 Kodaiji Masuyacho, Higashiyama Ward",
        latitude: 34.998,
        longitude: 135.781,
      },
    });
    const ramen = makeCard({
      id: "c-ramen",
      title: "Gion Ramen",
      categoryId: categories[1].id,
      priceMinMinor: 150_000,
      priceMaxMinor: 150_000,
      notes: "Cash only.",
      location: {
        name: "Gion Ramen",
        address: "Gion, Kyoto",
        latitude: 35.0037,
        longitude: 135.7756,
      },
    });
    const days = makeScheduleDays(trip);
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
        notes: "Shinkansen arrival",
        categoryId: null,
        priceMinMinor: 0,
        priceMaxMinor: 0,
        location: {
          name: "Kyoto Station",
          address: "Shimogyo Ward",
          latitude: 34.9858,
          longitude: 135.7588,
        },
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

    let emitNativeEvent: ((event: NativeMapEvent) => void) | null = null;
    const adapter = createStubServices({
      trips: [trip],
      snapshots: {
        [trip.id]: {
          cards: [hotel, ramen],
          groups: [],
          categories,
          scheduleDays: days,
        },
      },
      maps: {
        onNativeMapEvent: (listener) => {
          emitNativeEvent = listener;
          return () => {
            emitNativeEvent = null;
          };
        },
      },
    });

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    const panel = await screen.findByRole("complementary", { name: /Map locations panel/i });

    // Click list row -> swaps panel cleanly to Inspector with cover image, Category, Price, Days, Location, Notes
    await fireEvent.click(within(panel).getByRole("option", { name: /Park Hyatt Kyoto/i }));
    const inspector = await within(panel).findByTestId("map-inspector");
    expect(within(inspector).getByTestId("map-inspector-cover").querySelector("img")).toHaveAttribute(
      "src",
      "images/park-hyatt.jpg",
    );
    expect(within(inspector).getByRole("heading", { name: "Park Hyatt Kyoto" })).toBeInTheDocument();
    expect(within(inspector).getByTestId("map-inspector-category")).toHaveTextContent("Places to Stay");
    expect(within(inspector).getByTestId("map-inspector-price")).toHaveTextContent("JP¥85,000–JP¥120,000");
    expect(within(inspector).getByTestId("map-inspector-schedule")).toHaveTextContent("Day 1 · All-Day");
    expect(within(inspector).getByTestId("map-inspector-schedule")).toHaveTextContent("Day 3 · All-Day");
    expect(within(inspector).getByTestId("map-inspector-location")).toHaveTextContent("360 Kodaiji Masuyacho, Higashiyama Ward");
    expect(within(inspector).getByTestId("map-inspector-coords")).toHaveTextContent("34.99800, 135.78100");
    expect(within(inspector).getByTestId("map-inspector-notes")).toHaveTextContent("Request a pagoda-view suite.");
    expect(within(inspector).getByRole("button", { name: /^Jump to Canvas$/i })).toBeInTheDocument();
    expect(within(inspector).getByRole("button", { name: /^Jump to Schedule$/i })).toBeInTheDocument();

    // Open in Apple Maps calls desktop.openExternalUrl
    await fireEvent.click(within(inspector).getByRole("button", { name: /Open in Apple Maps/i }));
    expect(adapter.desktop.openExternalUrl).toHaveBeenCalledWith(
      expect.stringContaining("https://maps.apple.com/?ll=34.998000,135.781000"),
    );

    // Dismiss via <- Back
    await fireEvent.click(within(inspector).getByRole("button", { name: /Back to All \(3\)/i }));
    expect(within(panel).queryByTestId("map-inspector")).not.toBeInTheDocument();
    expect(within(panel).getByRole("listbox", { name: /Located items/i })).toBeInTheDocument();

    // Click stub map marker for unscheduled Card -> Inspector opens without cover image or Jump to Schedule
    const stub = screen.getByTestId("map-stub-surface");
    await fireEvent.click(within(stub).getByRole("button", { name: /Gion Ramen/i }));
    const ramenInspector = await within(panel).findByTestId("map-inspector");
    expect(within(ramenInspector).queryByTestId("map-inspector-cover")).not.toBeInTheDocument();
    expect(within(ramenInspector).getByTestId("map-inspector-schedule")).toHaveTextContent("Unscheduled");
    expect(within(ramenInspector).getByRole("button", { name: /^Jump to Canvas$/i })).toBeInTheDocument();
    expect(within(ramenInspector).queryByRole("button", { name: /^Jump to Schedule$/i })).not.toBeInTheDocument();

    // Dismiss via Escape
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(within(panel).queryByTestId("map-inspector")).not.toBeInTheDocument();
    });

    // Native marker_selected event opens Inspector for standalone Schedule Entry
    expect(emitNativeEvent).not.toBeNull();
    emitNativeEvent!({ kind: "marker_selected", markerId: "entry:e-station" });
    const stationInspector = await within(panel).findByTestId("map-inspector");
    expect(within(stationInspector).getByRole("heading", { name: "Kyoto Station" })).toBeInTheDocument();
    expect(within(stationInspector).getByTestId("map-inspector-price")).toHaveTextContent("Free");
    expect(within(stationInspector).getByTestId("map-inspector-notes")).toHaveTextContent("Shinkansen arrival");
    expect(within(stationInspector).queryByRole("button", { name: /^Jump to Canvas$/i })).not.toBeInTheDocument();
    expect(within(stationInspector).queryByRole("button", { name: /Add to Day/i })).not.toBeInTheDocument();
    expect(within(stationInspector).getByRole("button", { name: /^Jump to Schedule$/i })).toBeInTheDocument();

    // Native background_clicked dismisses Inspector
    emitNativeEvent!({ kind: "background_clicked" });
    await waitFor(() => {
      expect(within(panel).queryByTestId("map-inspector")).not.toBeInTheDocument();
    });

    // Stub background click also dismisses Inspector
    await fireEvent.click(within(stub).getByRole("button", { name: /Park Hyatt Kyoto/i }));
    expect(await within(panel).findByTestId("map-inspector")).toBeInTheDocument();
    await fireEvent.click(stub);
    await waitFor(() => {
      expect(within(panel).queryByTestId("map-inspector")).not.toBeInTheDocument();
    });

    // Clicking a marker while the left panel is collapsed re-expands the panel and shows the Inspector
    await fireEvent.click(screen.getByRole("button", { name: /Collapse locations panel/i }));
    expect(screen.queryByRole("complementary", { name: /Map locations panel/i })).not.toBeInTheDocument();
    await fireEvent.click(within(stub).getByRole("button", { name: /Park Hyatt Kyoto/i }));
    const reopenedInspector = await screen.findByTestId("map-inspector");
    expect(within(reopenedInspector).getByRole("heading", { name: "Park Hyatt Kyoto" })).toBeInTheDocument();
  });

  it("schedules an unscheduled Card inline via Add to Day accordion and immediately upgrades its marker and badges", async () => {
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
    ];

    const adapter = createStubServices({
      trips: [trip],
      snapshots: {
        [trip.id]: {
          cards: [hotel, ramen],
          groups: [],
          categories,
          scheduleDays: days,
        },
      },
      vault: {
        createLinkedEntry: async (input) => {
          const section = days.flatMap((d) => d.sections).find((s) => s.id === input.sectionId);
          const created = {
            id: "e-ramen-day2",
            sectionId: input.sectionId,
            cardId: input.cardId,
            title: null,
            notes: null,
            sortOrder: section ? section.entries.length : 0,
            linkedCard: ramen,
          };
          if (section) {
            section.entries = [...section.entries, created];
          }
          return created;
        },
        getTripScheduleDays: async () => days.map((d) => ({
          ...d,
          sections: d.sections.map((s) => ({ ...s, entries: [...s.entries] })),
        })),
      },
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    const panel = await screen.findByRole("complementary", { name: /Map locations panel/i });

    // Filter to Unscheduled and open Gion Ramen in Inspector
    const scopeGroup = screen.getByRole("group", { name: /Filter by scope or day/i });
    await fireEvent.click(within(scopeGroup).getByRole("button", { name: /^Unscheduled$/i }));
    await fireEvent.click(within(panel).getByRole("option", { name: /Gion Ramen/i }));

    const inspector = await within(panel).findByTestId("map-inspector");
    expect(within(inspector).getByTestId("map-inspector-schedule")).toHaveTextContent("Unscheduled");

    // Expand inline Add to Day… accordion strictly inside the left panel
    const addBtn = within(inspector).getByRole("button", { name: /Add to Day/i });
    expect(addBtn).toHaveAttribute("aria-expanded", "false");
    await fireEvent.click(addBtn);
    expect(addBtn).toHaveAttribute("aria-expanded", "true");

    const picker = within(inspector).getByTestId("map-inspector-add-to-day-picker");
    expect(panel.contains(picker)).toBe(true);

    // Pick Day 2 · All-Day
    await fireEvent.click(within(picker).getByRole("button", { name: /Add to Day 2 · All-Day/i }));

    await waitFor(() => {
      expect(adapter.vault.createLinkedEntry).toHaveBeenCalledWith({
        sectionId: days[1].sections[0].id,
        cardId: "c-ramen",
      });
    });

    // Inspector stays open (switched from Unscheduled to All) with upgraded Day 2 · All-Day chip and Jump to Schedule
    await waitFor(() => {
      expect(within(panel).getByTestId("map-inspector-schedule")).toHaveTextContent("Day 2 · All-Day");
      expect(within(panel).getByRole("button", { name: /^Jump to Schedule$/i })).toBeInTheDocument();
    });

    // Sync call to native map upgrades c-ramen marker to scheduled: true
    await waitFor(() => {
      const syncCalls = vi.mocked(adapter.maps!.syncNativeMap!).mock.calls;
      const lastState = syncCalls[syncCalls.length - 1]?.[0];
      const ramenMarker = lastState?.markers.find((m) => m.id === "card:c-ramen");
      expect(ramenMarker?.scheduled).toBe(true);
    });
  });

  it("supports two-way Show on Map <-> Jump to Canvas and Show on Map <-> Jump to Schedule navigation", async () => {
    const adapter = makeRichMapScenario();
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    // 1. Canvas LocationPopover -> Show on Map -> focuses & opens Inspector on Map tab
    const hotelLocationBtn = await screen.findByRole("button", { name: /Location: Park Hyatt Kyoto/i });
    await fireEvent.click(hotelLocationBtn);
    const locationDialog = await screen.findByRole("dialog", { name: /Edit location/i });
    await fireEvent.click(within(locationDialog).getByRole("button", { name: /Show on Map/i }));

    expect(screen.getByRole("tab", { name: /^Map$/i })).toHaveAttribute("aria-selected", "true");
    const inspector = await screen.findByTestId("map-inspector");
    expect(within(inspector).getByRole("heading", { name: "Park Hyatt Kyoto" })).toBeInTheDocument();
    expect(adapter.maps?.focusNativeMapMarker).toHaveBeenCalledWith(
      "card:c-hotel",
      34.998,
      135.781,
      expect.any(Boolean),
    );

    // 2. Map Inspector -> Jump to Canvas -> switches to Canvas and selects Park Hyatt Kyoto
    await fireEvent.click(within(inspector).getByRole("button", { name: /^Jump to Canvas$/i }));
    expect(screen.getByRole("tab", { name: /^Canvas$/i })).toHaveAttribute("aria-selected", "true");
    await waitFor(() => {
      const cardEl = document.querySelector<HTMLElement>('[data-card-id="c-hotel"]');
      expect(cardEl).not.toBeNull();
      expect(cardEl?.className).toContain("ring-2");
    });

    // 3. Schedule Board -> Show on Map on standalone located Schedule Entry -> switches to Map filtered to Day 1
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const showStationBtn = await screen.findByRole("button", { name: /Show Kyoto Station on Map/i });
    await fireEvent.click(showStationBtn);

    expect(screen.getByRole("tab", { name: /^Map$/i })).toHaveAttribute("aria-selected", "true");
    const stationInspector = await screen.findByTestId("map-inspector");
    expect(within(stationInspector).getByRole("heading", { name: "Kyoto Station" })).toBeInTheDocument();
    expect(within(stationInspector).getByRole("button", { name: /Back to Day 1/i })).toBeInTheDocument();
    expect(adapter.maps?.focusNativeMapMarker).toHaveBeenCalledWith(
      "entry:e-station",
      34.9858,
      135.7588,
      expect.any(Boolean),
    );

    // 4. Map Inspector -> Jump to Schedule -> switches to Schedule and highlights Kyoto Station entry
    await fireEvent.click(within(stationInspector).getByRole("button", { name: /^Jump to Schedule$/i }));
    expect(screen.getByRole("tab", { name: /Schedule/i })).toHaveAttribute("aria-selected", "true");
    await waitFor(() => {
      const entryEl = document.querySelector<HTMLElement>('[data-entry-id="e-station"]');
      expect(entryEl).not.toBeNull();
      expect(entryEl?.getAttribute("data-highlighted")).toBe("true");
    });
  });

  it("renders single-Day numbered stops (including 1, 4 revisits), daily travel totals, Routes defaults, and Category-filter route pause", async () => {
    const trip = makeTrip({ defaultTravelMode: "driving", distanceUnit: "km" });
    const categories = makeDefaultCategories(trip.id);
    const hotel = makeCard({
      id: "c-hotel",
      title: "Park Hyatt Kyoto",
      categoryId: categories[2].id,
      location: { name: "Park Hyatt Kyoto", address: "Higashiyama Ward", latitude: 34.998, longitude: 135.781 },
    });
    const temple = makeCard({
      id: "c-temple",
      title: "Kiyomizu-dera",
      categoryId: categories[0].id,
      location: { name: "Kiyomizu-dera", address: "1-294 Kiyomizu", latitude: 34.9949, longitude: 135.785 },
    });
    const ramen = makeCard({
      id: "c-ramen",
      title: "Gion Ramen",
      categoryId: categories[1].id,
      location: { name: "Gion Ramen", address: "Gion, Kyoto", latitude: 35.0037, longitude: 135.7756 },
    });

    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      {
        id: "e1",
        sectionId: days[0].sections[0].id,
        cardId: hotel.id,
        title: null,
        notes: "Depart",
        sortOrder: 0,
        linkedCard: hotel,
      },
      {
        id: "e2",
        sectionId: days[0].sections[0].id,
        cardId: temple.id,
        title: null,
        notes: null,
        sortOrder: 1,
        linkedCard: temple,
      },
      {
        id: "e3",
        sectionId: days[0].sections[0].id,
        cardId: ramen.id,
        title: null,
        notes: null,
        travelModeOverride: "transit",
        sortOrder: 2,
        linkedCard: ramen,
      },
      {
        id: "e4",
        sectionId: days[0].sections[0].id,
        cardId: hotel.id,
        title: null,
        notes: "Return",
        travelModeOverride: "walking",
        sortOrder: 3,
        linkedCard: hotel,
      },
    ];

    const cachedEstimates: RouteEstimate[] = [
      {
        originLatE5: quantizeCoordE5(34.998),
        originLngE5: quantizeCoordE5(135.781),
        destLatE5: quantizeCoordE5(34.9949),
        destLngE5: quantizeCoordE5(135.785),
        travelMode: "driving",
        distanceMeters: 1200,
        durationSeconds: 360,
        source: "cache",
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: [
          [34.998, 135.781],
          [34.9964, 135.7831],
          [34.9949, 135.785],
        ],
      },
      {
        originLatE5: quantizeCoordE5(34.9949),
        originLngE5: quantizeCoordE5(135.785),
        destLatE5: quantizeCoordE5(35.0037),
        destLngE5: quantizeCoordE5(135.7756),
        travelMode: "transit",
        distanceMeters: 2100,
        durationSeconds: 780,
        source: "cache",
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: null,
      },
      {
        originLatE5: quantizeCoordE5(35.0037),
        originLngE5: quantizeCoordE5(135.7756),
        destLatE5: quantizeCoordE5(34.998),
        destLngE5: quantizeCoordE5(135.781),
        travelMode: "walking",
        distanceMeters: 900,
        durationSeconds: 720,
        source: "cache",
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: [
          [35.0037, 135.7756],
          [35.001, 135.7782],
          [34.998, 135.781],
        ],
      },
    ];

    const adapter = createStubServices({
      trips: [trip],
      snapshots: {
        [trip.id]: {
          cards: [hotel, temple, ramen],
          groups: [],
          categories,
          scheduleDays: days,
        },
      },
      maps: {
        getCachedRoutes: async () => cachedEstimates,
      },
    });

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    await screen.findByTestId("map-stub-surface");

    // In All view, Routes defaults OFF
    const routesToggle = screen.getByTestId("map-routes-toggle");
    expect(routesToggle).toHaveAttribute("aria-pressed", "false");
    expect(routesToggle).not.toBeDisabled();
    expect(screen.queryAllByTestId("stub-map-polyline")).toHaveLength(0);

    // User can toggle Routes ON in All view
    await fireEvent.click(routesToggle);
    expect(routesToggle).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => {
      expect(screen.getAllByTestId("stub-map-polyline")).toHaveLength(3);
    });

    // Toggle OFF again in All view, then switch to Day 1 -> Routes defaults ON in single-Day view
    await fireEvent.click(routesToggle);
    expect(routesToggle).toHaveAttribute("aria-pressed", "false");

    const scopeGroup = screen.getByRole("group", { name: /Filter by scope or day/i });
    await fireEvent.click(within(scopeGroup).getByRole("button", { name: /^Day 1$/i }));

    expect(routesToggle).toHaveAttribute("aria-pressed", "true");

    // Marker combines same-day revisit numbers into "1, 4" with displayPriority="required"
    const stub = screen.getByTestId("map-stub-surface");
    const hotelMarkerBtn = stub.querySelector('button[data-marker-id="card:c-hotel"]');
    expect(hotelMarkerBtn).toHaveAttribute("data-glyph-text", "1, 4");
    expect(hotelMarkerBtn).toHaveAttribute("data-display-priority", "required");

    // Left panel header shows 4 stops + daily travel total (6 + 13 + 12 = 31 min · 4.2 km)
    await waitFor(() => {
      expect(screen.getByTestId("map-panel-summary")).toHaveTextContent("4 stops · 31 min · 4.2 km");
    });

    // Left panel shows 4 chronological numbered stop rows interleaved with 3 Travel Leg connector pills
    const stopRows = screen.getAllByTestId("map-day-stop-row");
    expect(stopRows.map((el) => el.getAttribute("data-stop-number"))).toEqual(["1", "2", "3", "4"]);
    const legPills = screen.getAllByTestId("map-travel-leg");
    expect(legPills).toHaveLength(3);
    expect(legPills[0]).toHaveTextContent("6 min · 1.2 km");
    expect(legPills[1]).toHaveTextContent("13 min · 2.1 km");
    expect(legPills[2]).toHaveTextContent("12 min · 900 m");

    // Polylines: Driving (solid), Transit (dashed), Walking (solid)
    const polylines = screen.getAllByTestId("stub-map-polyline");
    expect(polylines).toHaveLength(3);
    expect(polylines[0]).toHaveAttribute("data-polyline-style", "solid");
    expect(polylines[1]).toHaveAttribute("data-polyline-style", "dashed");
    expect(polylines[2]).toHaveAttribute("data-polyline-style", "solid");

    // Filtering Day 1 by Category pauses routes with clear tooltip
    const categoryGroup = screen.getByRole("group", { name: /Filter by category/i });
    await fireEvent.click(within(categoryGroup).getByRole("button", { name: /Places to Stay/i }));

    expect(routesToggle).toBeDisabled();
    expect(routesToggle).toHaveAttribute("title", "Clear category filter to view Day routes");
    expect(screen.queryAllByTestId("stub-map-polyline")).toHaveLength(0);
    expect(screen.queryAllByTestId("map-travel-leg")).toHaveLength(0);

    // Clearing the Category filter restores Day routes
    await fireEvent.click(within(categoryGroup).getByRole("button", { name: /^All\b/i }));
    expect(routesToggle).not.toBeDisabled();
    expect(screen.getAllByTestId("stub-map-polyline")).toHaveLength(3);
  });

  it("upgrades Driving/Walking legs smoothly from dashed to solid as lazy polyline fetches resolve and supports click-to-focus Travel Leg", async () => {
    const trip = makeTrip({ defaultTravelMode: "driving", distanceUnit: "km" });
    const categories = makeDefaultCategories(trip.id);
    const stopA = makeCard({
      id: "c-a",
      title: "Fushimi Inari",
      categoryId: categories[0].id,
      location: { name: "Fushimi Inari", address: "Fushimi Ward", latitude: 34.9671, longitude: 135.7727 },
    });
    const stopB = makeCard({
      id: "c-b",
      title: "Tofuku-ji",
      categoryId: categories[0].id,
      location: { name: "Tofuku-ji", address: "Higashiyama Ward", latitude: 34.9762, longitude: 135.7736 },
    });
    const stopC = makeCard({
      id: "c-c",
      title: "Kiyomizu-dera",
      categoryId: categories[0].id,
      location: { name: "Kiyomizu-dera", address: "1-294 Kiyomizu", latitude: 34.9949, longitude: 135.785 },
    });
    const stopDSameSpot = makeCard({
      id: "c-d",
      title: "Kiyomizu Terrace Cafe",
      categoryId: categories[1].id,
      location: { name: "Kiyomizu Terrace", address: "Next to gate", latitude: 34.99495, longitude: 135.78505 },
    });

    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      { id: "e-a", sectionId: days[0].sections[0].id, cardId: stopA.id, title: null, notes: null, sortOrder: 0, linkedCard: stopA },
      { id: "e-b", sectionId: days[0].sections[0].id, cardId: stopB.id, title: null, notes: null, sortOrder: 1, linkedCard: stopB },
      { id: "e-c", sectionId: days[0].sections[0].id, cardId: stopC.id, title: null, notes: null, travelModeOverride: "transit", sortOrder: 2, linkedCard: stopC },
      { id: "e-d", sectionId: days[0].sections[0].id, cardId: stopDSameSpot.id, title: null, notes: null, sortOrder: 3, linkedCard: stopDSameSpot },
    ];

    let resolveDriving!: (estimate: RouteEstimate) => void;
    const drivingPromise = new Promise<RouteEstimate>((resolve) => {
      resolveDriving = resolve;
    });

    const resolveRoute = vi.fn(async (query: RoutePairQuery): Promise<RouteEstimate> => {
      if (query.travelMode === "driving" && query.includePolyline) {
        return drivingPromise;
      }
      if (query.travelMode === "driving") {
        return {
          originLatE5: quantizeCoordE5(query.originLat),
          originLngE5: quantizeCoordE5(query.originLng),
          destLatE5: quantizeCoordE5(query.destLat),
          destLngE5: quantizeCoordE5(query.destLng),
          travelMode: query.travelMode,
          distanceMeters: 1400,
          durationSeconds: 300,
          source: "mapkit",
          fetchedAt: "2026-01-01T00:00:00Z",
          polyline: null,
        };
      }
      return {
        originLatE5: quantizeCoordE5(query.originLat),
        originLngE5: quantizeCoordE5(query.originLng),
        destLatE5: quantizeCoordE5(query.destLat),
        destLngE5: quantizeCoordE5(query.destLng),
        travelMode: query.travelMode,
        distanceMeters: 2600,
        durationSeconds: 900,
        source: "mapkit",
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: null,
      };
    });

    const adapter = createStubServices({
      trips: [trip],
      snapshots: {
        [trip.id]: {
          cards: [stopA, stopB, stopC, stopDSameSpot],
          groups: [],
          categories,
          scheduleDays: days,
        },
      },
      maps: {
        getCachedRoutes: async () => [],
        resolveRoute,
      },
    });

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    await screen.findByTestId("map-stub-surface");

    const scopeGroup = screen.getByRole("group", { name: /Filter by scope or day/i });
    await fireEvent.click(within(scopeGroup).getByRole("button", { name: /^Day 1$/i }));

    // Immediately renders 2 dashed geodesic polylines (A->B loading driving, B->C transit) + Same spot pill for C->D
    const initialPolylines = screen.getAllByTestId("stub-map-polyline");
    expect(initialPolylines).toHaveLength(2);
    expect(initialPolylines[0]).toHaveAttribute("data-polyline-style", "dashed");
    expect(initialPolylines[1]).toHaveAttribute("data-polyline-style", "dashed");

    const legPills = screen.getAllByTestId("map-travel-leg");
    expect(legPills).toHaveLength(3);
    expect(legPills[2]).toHaveTextContent("Same spot");

    // Verify lazy polyline request included includePolyline: true for driving leg
    await waitFor(() => {
      expect(resolveRoute).toHaveBeenCalledWith(
        expect.objectContaining({ travelMode: "driving", includePolyline: true }),
      );
    });

    // Resolve background Driving polyline fetch -> leg 1 smoothly upgrades to solid while Transit stays dashed
    resolveDriving({
      originLatE5: quantizeCoordE5(34.9671),
      originLngE5: quantizeCoordE5(135.7727),
      destLatE5: quantizeCoordE5(34.9762),
      destLngE5: quantizeCoordE5(135.7736),
      travelMode: "driving",
      distanceMeters: 1400,
      durationSeconds: 300,
      source: "mapkit",
      fetchedAt: "2026-01-01T00:00:00Z",
      polyline: [
        [34.9671, 135.7727],
        [34.9718, 135.7731],
        [34.9762, 135.7736],
      ],
    });

    await waitFor(() => {
      const upgraded = screen.getAllByTestId("stub-map-polyline");
      expect(upgraded[0]).toHaveAttribute("data-polyline-style", "solid");
      expect(upgraded[0]).toHaveAttribute("data-point-count", "3");
      expect(upgraded[1]).toHaveAttribute("data-polyline-style", "dashed");
    });

    // Click leg 1 in the left panel -> highlights leg 1, dims leg 2, and fits camera to leg 1 endpoints
    vi.mocked(adapter.maps!.fitNativeMap!).mockClear();
    await fireEvent.click(screen.getAllByTestId("map-travel-leg")[0]);

    const focusedPolylines = screen.getAllByTestId("stub-map-polyline");
    expect(focusedPolylines[0]).toHaveAttribute("data-polyline-highlighted", "true");
    expect(focusedPolylines[0]).toHaveAttribute("data-polyline-dimmed", "false");
    expect(focusedPolylines[1]).toHaveAttribute("data-polyline-highlighted", "false");
    expect(focusedPolylines[1]).toHaveAttribute("data-polyline-dimmed", "true");

    expect(adapter.maps?.fitNativeMap).toHaveBeenCalledTimes(1);
    const [fittedRegion] = vi.mocked(adapter.maps!.fitNativeMap!).mock.calls[0];
    expect(fittedRegion.centerLat).toBeCloseTo((34.9671 + 34.9762) / 2, 4);
    expect(fittedRegion.centerLng).toBeCloseTo((135.7727 + 135.7736) / 2, 4);

    // Synced native map payload reflects highlighted/dimmed states
    expect(adapter.maps?.syncNativeMap).toHaveBeenLastCalledWith(
      expect.objectContaining({
        polylines: expect.arrayContaining([
          expect.objectContaining({ dashed: false, highlighted: true, dimmed: false }),
          expect.objectContaining({ dashed: true, highlighted: false, dimmed: true }),
        ]),
      }),
    );

    // Clicking empty map background clears leg focus
    await fireEvent.click(screen.getByTestId("map-stub-surface"));
    const clearedPolylines = screen.getAllByTestId("stub-map-polyline");
    expect(clearedPolylines[0]).toHaveAttribute("data-polyline-highlighted", "false");
    expect(clearedPolylines[1]).toHaveAttribute("data-polyline-dimmed", "false");
  });

  it("does not loop getCachedRoutes on polyline-less cached rows and only hydrates cached polylines in All view", async () => {
    const trip = makeTrip({ defaultTravelMode: "driving", distanceUnit: "km" });
    const categories = makeDefaultCategories(trip.id);
    const stopA = makeCard({
      id: "c-a",
      title: "Kyoto Station",
      categoryId: categories[0].id,
      location: { name: "Kyoto Station", address: "Shimogyo Ward", latitude: 34.9858, longitude: 135.7588 },
    });
    const stopB = makeCard({
      id: "c-b",
      title: "Fushimi Inari",
      categoryId: categories[0].id,
      location: { name: "Fushimi Inari", address: "Fushimi Ward", latitude: 34.9671, longitude: 135.7727 },
    });

    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      { id: "e-a", sectionId: days[0].sections[0].id, cardId: stopA.id, title: null, notes: null, sortOrder: 0, linkedCard: stopA },
      { id: "e-b", sectionId: days[0].sections[0].id, cardId: stopB.id, title: null, notes: null, sortOrder: 1, linkedCard: stopB },
    ];

    const legacyCachedDrivingRow: RouteEstimate = {
      originLatE5: quantizeCoordE5(34.9858),
      originLngE5: quantizeCoordE5(135.7588),
      destLatE5: quantizeCoordE5(34.9671),
      destLngE5: quantizeCoordE5(135.7727),
      travelMode: "driving",
      distanceMeters: 3100,
      durationSeconds: 540,
      source: "cache",
      fetchedAt: "2026-01-01T00:00:00Z",
      polyline: null,
    };

    const getCachedRoutes = vi.fn(async () => [legacyCachedDrivingRow]);
    const resolveRoute = vi.fn(async (query: RoutePairQuery): Promise<RouteEstimate> => ({
      originLatE5: quantizeCoordE5(query.originLat),
      originLngE5: quantizeCoordE5(query.originLng),
      destLatE5: quantizeCoordE5(query.destLat),
      destLngE5: quantizeCoordE5(query.destLng),
      travelMode: query.travelMode,
      distanceMeters: 3100,
      durationSeconds: 540,
      source: "straight_line_fallback",
      fetchedAt: null,
      polyline: null,
    }));

    const adapter = createStubServices({
      trips: [trip],
      snapshots: {
        [trip.id]: {
          cards: [stopA, stopB],
          groups: [],
          categories,
          scheduleDays: days,
        },
      },
      maps: {
        getCachedRoutes,
        resolveRoute,
      },
    });

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    await screen.findByTestId("map-stub-surface");

    // In All view with Routes toggled ON: should NOT dispatch background includePolyline fetches
    await fireEvent.click(screen.getByTestId("map-routes-toggle"));
    await new Promise((resolve) => setTimeout(resolve, 25));

    const polylineCallsInAll = resolveRoute.mock.calls.filter(
      ([q]) => Boolean(q.includePolyline),
    );
    expect(polylineCallsInAll).toHaveLength(0);
    expect(screen.getAllByTestId("stub-map-polyline")[0]).toHaveAttribute(
      "data-polyline-style",
      "dashed",
    );

    // Switch to Day 1: attempts polyline upgrade once, falls back to dashed, and does NOT spin getCachedRoutes
    const scopeGroup = screen.getByRole("group", { name: /Filter by scope or day/i });
    await fireEvent.click(within(scopeGroup).getByRole("button", { name: /^Day 1$/i }));
    await new Promise((resolve) => setTimeout(resolve, 40));

    expect(getCachedRoutes.mock.calls.length).toBeLessThanOrEqual(2);
    const polylineCallsInDay = resolveRoute.mock.calls.filter(
      ([q]) => Boolean(q.includePolyline),
    );
    expect(polylineCallsInDay).toHaveLength(1);
    expect(screen.getAllByTestId("stub-map-polyline")[0]).toHaveAttribute(
      "data-polyline-style",
      "dashed",
    );
  });

  it("handles external vault-changed live sync without resetting camera, preserving Inspector on update and exiting on delete or cleared Location", async () => {
    const trip = makeTrip();
    const categories = makeDefaultCategories(trip.id);
    let hotel = makeCard({
      id: "c-hotel",
      title: "Park Hyatt Kyoto",
      categoryId: categories[2].id,
      notes: "Original note",
      location: { name: "Park Hyatt Kyoto", address: "Higashiyama Ward", latitude: 34.998, longitude: 135.781 },
    });
    let ramen = makeCard({
      id: "c-ramen",
      title: "Gion Ramen",
      categoryId: categories[1].id,
      location: { name: "Gion Ramen", address: "Gion, Kyoto", latitude: 35.0037, longitude: 135.7756 },
    });
    let cards: Card[] = [hotel, ramen];
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      { id: "e-hotel", sectionId: days[0].sections[0].id, cardId: hotel.id, title: null, notes: null, sortOrder: 0, linkedCard: hotel },
      { id: "e-ramen", sectionId: days[0].sections[0].id, cardId: ramen.id, title: null, notes: null, sortOrder: 1, linkedCard: ramen },
    ];

    let emitVaultChanged: (() => void) | null = null;
    const adapter = createStubServices({
      trips: [trip],
      vault: {
        listTrips: async () => [structuredClone(trip)],
        getTripSnapshot: async () => ({
          cards: structuredClone(cards),
          groups: [],
          categories: structuredClone(categories),
          scheduleDays: days.map((d) => ({
            ...d,
            sections: d.sections.map((s) => ({
              ...s,
              entries: s.entries.map((e) => ({
                ...e,
                linkedCard: e.cardId ? structuredClone(cards.find((c) => c.id === e.cardId) ?? null) : null,
              })),
            })),
          })),
        }),
      },
      desktop: {
        onVaultChanged: (listener) => {
          emitVaultChanged = listener;
          return () => {
            emitVaultChanged = null;
          };
        },
      },
    });

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    const panel = await screen.findByRole("complementary", { name: /Map locations panel/i });

    await waitFor(() => {
      expect(adapter.maps?.fitNativeMap).toHaveBeenCalledTimes(1);
    });

    // Open Inspector on Park Hyatt Kyoto
    await fireEvent.click(within(panel).getByRole("option", { name: /Park Hyatt Kyoto/i }));
    expect(await within(panel).findByTestId("map-inspector")).toBeInTheDocument();

    // 1. External update modifies inspected Card's title & notes and adds a 3rd located Card ->
    //    Inspector stays open with updated data, marker count updates, and fitNativeMap is NOT re-called.
    vi.mocked(adapter.maps!.fitNativeMap!).mockClear();
    hotel = {
      ...hotel,
      title: "Park Hyatt Kyoto (Updated)",
      notes: "Confirmed via MCP",
    };
    const shrine = makeCard({
      id: "c-shrine",
      title: "Yasaka Shrine",
      categoryId: categories[0].id,
      location: { name: "Yasaka Shrine", address: "Gion", latitude: 35.0036, longitude: 135.7785 },
    });
    cards = [hotel, ramen, shrine];
    emitVaultChanged!();

    await waitFor(() => {
      const inspector = within(panel).getByTestId("map-inspector");
      expect(within(inspector).getByRole("heading", { name: "Park Hyatt Kyoto (Updated)" })).toBeInTheDocument();
      expect(within(inspector).getByTestId("map-inspector-notes")).toHaveTextContent("Confirmed via MCP");
      expect(within(inspector).getByRole("button", { name: /Back to All \(3\)/i })).toBeInTheDocument();
    });
    expect(adapter.maps?.fitNativeMap).not.toHaveBeenCalled();

    // 2. External update clears the inspected Card's Location -> cleanly exits Inspector back to List mode without auto-fit
    hotel = { ...hotel, location: null };
    cards = [hotel, ramen, shrine];
    emitVaultChanged!();

    await waitFor(() => {
      expect(within(panel).queryByTestId("map-inspector")).not.toBeInTheDocument();
      expect(within(panel).getByTestId("map-panel-summary")).toHaveTextContent("2 locations");
    });
    expect(adapter.maps?.fitNativeMap).not.toHaveBeenCalled();

    // 3. Inspect Gion Ramen, then delete it externally -> cleanly exits Inspector back to List mode
    await fireEvent.click(within(panel).getByRole("option", { name: /Gion Ramen/i }));
    expect(await within(panel).findByTestId("map-inspector")).toBeInTheDocument();

    cards = [hotel, shrine];
    days[0].sections[0].entries = days[0].sections[0].entries.filter((e) => e.cardId !== ramen.id);
    emitVaultChanged!();

    await waitFor(() => {
      expect(within(panel).queryByTestId("map-inspector")).not.toBeInTheDocument();
      expect(within(panel).getByTestId("map-panel-summary")).toHaveTextContent("1 location");
    });
    expect(adapter.maps?.fitNativeMap).not.toHaveBeenCalled();
  });

  it("cleans up native listeners on rapid tab switches and ignores native events while a modal is open", async () => {
    const activeNativeListeners = new Set<(event: NativeMapEvent) => void>();
    const adapter = makeRichMapScenario();
    adapter.maps!.onNativeMapEvent = vi.fn((listener: (event: NativeMapEvent) => void) => {
      activeNativeListeners.add(listener);
      return () => {
        activeNativeListeners.delete(listener);
      };
    });

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    // Rapid tab switching: Map -> Schedule -> Map -> Canvas -> Map
    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    expect(activeNativeListeners.size).toBe(1);
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    expect(activeNativeListeners.size).toBe(0);
    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    expect(activeNativeListeners.size).toBe(1);
    await fireEvent.click(screen.getByRole("tab", { name: /^Canvas$/i }));
    expect(activeNativeListeners.size).toBe(0);
    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    expect(activeNativeListeners.size).toBe(1);

    // Open Edit Trip modal -> native map hides and stale native marker_selected events are ignored
    vi.mocked(adapter.maps!.hideNativeMap!).mockClear();
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    await waitFor(() => {
      expect(adapter.maps?.hideNativeMap).toHaveBeenCalled();
    });

    for (const listener of activeNativeListeners) {
      listener({ kind: "marker_selected", markerId: "card:c-hotel" });
    }
    expect(screen.queryByTestId("map-inspector")).not.toBeInTheDocument();

    // Close modal -> native map restores cleanly with zero stale Inspector selection
    await fireEvent.click(screen.getByRole("button", { name: /^Cancel$/i }));
    expect(await screen.findByTestId("map-stub-surface")).toBeInTheDocument();
    expect(screen.queryByTestId("map-inspector")).not.toBeInTheDocument();
  });

  it("re-measures and syncs MKMapView rect on Trips sidebar collapse, Map panel collapse, and window resize", async () => {
    const adapter = makeRichMapScenario();
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Kyoto Spring" });

    await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
    const host = await screen.findByTestId("map-surface-host");

    let currentRect = { left: 556, top: 100, width: 404, height: 540 };
    vi.spyOn(host, "getBoundingClientRect").mockImplementation(
      () =>
        ({
          x: currentRect.left,
          y: currentRect.top,
          left: currentRect.left,
          top: currentRect.top,
          width: currentRect.width,
          height: currentRect.height,
          right: currentRect.left + currentRect.width,
          bottom: currentRect.top + currentRect.height,
          toJSON: () => ({}),
        }) as DOMRect,
    );

    // Trigger window resize at 960px min-width layout (both sidebars open -> 404px map width)
    await fireEvent(window, new Event("resize"));
    await waitFor(() => {
      expect(adapter.maps?.syncNativeMap).toHaveBeenLastCalledWith(
        expect.objectContaining({
          visible: true,
          rect: { x: 556, y: 100, width: 404, height: 540 },
        }),
      );
    });

    // Collapse Trips sidebar via Cmd+\ -> map rect expands to x=300, width=660
    currentRect = { left: 300, top: 100, width: 660, height: 540 };
    await fireEvent.keyDown(window, { key: "\\", metaKey: true });
    await waitFor(() => {
      expect(adapter.maps?.syncNativeMap).toHaveBeenLastCalledWith(
        expect.objectContaining({
          visible: true,
          rect: { x: 300, y: 100, width: 660, height: 540 },
        }),
      );
    });

    // Collapse Map left panel -> map rect expands to x=0, width=960
    currentRect = { left: 0, top: 100, width: 960, height: 540 };
    await fireEvent.click(screen.getByRole("button", { name: /Collapse locations panel/i }));
    await waitFor(() => {
      expect(adapter.maps?.syncNativeMap).toHaveBeenLastCalledWith(
        expect.objectContaining({
          visible: true,
          rect: { x: 0, y: 100, width: 960, height: 540 },
        }),
      );
    });
  });

  it("supports ArrowUp/ArrowDown/Enter keyboard navigation in All and Day lists and respects prefers-reduced-motion", async () => {
    const originalMatchMedia = window.matchMedia;
    window.matchMedia = vi.fn().mockImplementation((query: string) => ({
      matches: query === "(prefers-reduced-motion: reduce)",
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    }));

    try {
      const adapter = makeRichMapScenario();
      render(App, { props: { adapter } });
      await screen.findByRole("heading", { name: "Kyoto Spring" });

      await fireEvent.click(screen.getByRole("tab", { name: /^Map$/i }));
      const panel = await screen.findByRole("complementary", { name: /Map locations panel/i });

      // Reduced motion -> initial fitNativeMap uses animated: false
      await waitFor(() => {
        expect(adapter.maps?.fitNativeMap).toHaveBeenCalledWith(expect.any(Object), false);
      });

      // All list: ArrowDown moves focus from row 0 -> row 1, Enter opens Inspector with animated: false
      const allOptions = within(panel).getAllByRole("option");
      expect(allOptions).toHaveLength(3);
      allOptions[0].focus();
      expect(document.activeElement).toBe(allOptions[0]);

      await fireEvent.keyDown(allOptions[0], { key: "ArrowDown" });
      expect(document.activeElement).toBe(allOptions[1]);

      await fireEvent.keyDown(allOptions[1], { key: "Enter" });
      const inspector = await within(panel).findByTestId("map-inspector");
      expect(within(inspector).getByRole("heading", { name: "Gion Ramen" })).toBeInTheDocument();
      expect(adapter.maps?.focusNativeMapMarker).toHaveBeenLastCalledWith(
        "card:c-ramen",
        35.0037,
        135.7756,
        false,
      );

      // Escape exits Inspector cleanly
      await fireEvent.keyDown(window, { key: "Escape" });
      await waitFor(() => {
        expect(within(panel).queryByTestId("map-inspector")).not.toBeInTheDocument();
      });

      // Switch to Day 1 -> Day stop list ArrowDown/ArrowUp + Enter navigation
      const scopeGroup = screen.getByRole("group", { name: /Filter by scope or day/i });
      await fireEvent.click(within(scopeGroup).getByRole("button", { name: /^Day 1$/i }));

      const stopRows = within(panel).getAllByTestId("map-day-stop-row");
      expect(stopRows).toHaveLength(2);
      stopRows[0].focus();
      await fireEvent.keyDown(stopRows[0], { key: "ArrowDown" });
      expect(document.activeElement).toBe(stopRows[1]);
      await fireEvent.keyDown(stopRows[1], { key: "Enter" });

      const dayInspector = await within(panel).findByTestId("map-inspector");
      expect(within(dayInspector).getByRole("heading", { name: "Kyoto Station" })).toBeInTheDocument();

      // Escape exits Day Inspector; focusing a Travel Leg and pressing Escape clears leg focus too
      await fireEvent.keyDown(window, { key: "Escape" });
      await waitFor(() => {
        expect(within(panel).queryByTestId("map-inspector")).not.toBeInTheDocument();
      });

      const legBtn = within(panel).getByTestId("map-travel-leg");
      await fireEvent.click(legBtn);
      expect(legBtn).toHaveAttribute("aria-pressed", "true");

      await fireEvent.keyDown(window, { key: "Escape" });
      await waitFor(() => {
        expect(within(panel).getByTestId("map-travel-leg")).toHaveAttribute("aria-pressed", "false");
      });
    } finally {
      window.matchMedia = originalMatchMedia;
    }
  });
});
