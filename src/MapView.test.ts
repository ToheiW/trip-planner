import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { Card, NativeMapEvent, ScheduleDay, Trip } from "./lib/domain/types";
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
});
