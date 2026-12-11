import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import App from "./App.svelte";
import type { Card, Category, Location, RouteEstimate, ScheduleDay, Trip } from "./lib/domain/types";
import { quantizeCoordE5 } from "./lib/domain/location";
import type { ScenarioSeed } from "./test/scenarioData";
import { scheduleFixture } from "./test/scenarioData";
import { createWorkflowScenario } from "./test/workflowScenario";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "t1",
    title: "Kyoto Spring",
    startDate: "2026-04-10",
    currency: "CNY", budgetMinor: null, cameraX: 0,
    cameraY: 0,
    cameraZoom: 1,
    cameraInitialized: false,
    dayCount: 3,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function makeCategories(tripId = "t1"): Category[] {
  const now = "2026-01-01T00:00:00Z";
  return [
    { id: "cat-go", tripId, name: "Places to Go", color: "sky", sortOrder: 0, createdAt: now, updatedAt: now },
    { id: "cat-eat", tripId, name: "Places to Eat", color: "peach", sortOrder: 1, createdAt: now, updatedAt: now },
    { id: "cat-stay", tripId, name: "Places to Stay", color: "lavender", sortOrder: 2, createdAt: now, updatedAt: now },
  ];
}

function makeCard(overrides: Partial<Card> = {}): Card {
  return {
    id: "c1",
    tripId: "t1",
    groupId: null,
    categoryId: null,
    sortOrder: 0,
    title: "Fushimi Inari",
    notes: "Early morning hike through torii gates",
    sourceUrl: null,
    imagePath: null,
    imageFit: "fill",
    posX: 80,
    posY: 100,
    width: 240,
    imageHeight: 160,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function scenarioApp(
  seed: ScenarioSeed = {},
  vault: Parameters<typeof createWorkflowScenario>[1] = {},
  desktop: Parameters<typeof createWorkflowScenario>[2] = {},
  itinerary: Parameters<typeof createWorkflowScenario>[3] = {},
  maps: Parameters<typeof createWorkflowScenario>[4] = {},
) {
  const scenario = createWorkflowScenario(seed, vault, desktop, itinerary, maps);
  return Object.assign(scenario.services, { test: scenario });
}

async function openScheduleTab(adapter: ReturnType<typeof scenarioApp>, tripTitle = "Kyoto Spring") {
  render(App, { props: { adapter } });
  await screen.findByRole("heading", { name: tripTitle });
  await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
  return await screen.findByRole("tabpanel", { name: /Schedule/i });
}

describe("ScheduleBoard & ScheduleCardsTray", () => {
  it("renders side-by-side multi-day columns, sub-header summary, and appends a day via + Add Day", async () => {
    const trip = makeTrip({ dayCount: 3 });
    const initialDays = scheduleFixture(trip);
    const addedDay: ScheduleDay = {
      id: "t1-day-4",
      tripId: trip.id,
      sortOrder: 3,
      sections: [
        {
          id: "t1-day-4-all-day",
          dayId: "t1-day-4",
          name: "All-Day",
          isDefaultAllDay: true,
          sortOrder: 0,
          entries: [],
        },
      ],
    };

    const adapter = scenarioApp(
      { initialTrips: [trip], scheduleDays: { [trip.id]: initialDays } },
      { addDay: async () => addedDay },
    );
    const board = await openScheduleTab(adapter);

    expect(within(board).getByTestId("schedule-summary")).toHaveTextContent("0 entries · 3 days");
    expect(within(board).getByRole("region", { name: /Day 1 · Fri Apr 10/i })).toBeInTheDocument();
    expect(within(board).getByRole("region", { name: /Day 2 · Sat Apr 11/i })).toBeInTheDocument();
    expect(within(board).getByRole("region", { name: /Day 3 · Sun Apr 12/i })).toBeInTheDocument();

    await fireEvent.click(within(board).getByRole("button", { name: /\+ Add Day/i }));

    expect(adapter.vault.addDay).toHaveBeenCalledWith(trip.id);
    expect(await within(board).findByRole("region", { name: /Day 4 · Mon Apr 13/i })).toBeInTheDocument();
    expect(within(board).getByTestId("schedule-summary")).toHaveTextContent("0 entries · 4 days");
  });

  it("reorders days via accessible header Move buttons and Alt+Arrow keys", async () => {
    const trip = makeTrip({ dayCount: 3 });
    const initialDays = scheduleFixture(trip);
    const reordered = [initialDays[1], initialDays[0], initialDays[2]].map((d, sortOrder) => ({
      ...d,
      sortOrder,
    }));

    const adapter = scenarioApp(
      { initialTrips: [trip], scheduleDays: { [trip.id]: initialDays } },
      {
        reorderDays: async () => undefined,
        getTripScheduleDays: async () => reordered,
      },
    );
    const board = await openScheduleTab(adapter);

    const moveDay2Left = within(board).getByRole("button", { name: /Move Day 2 left/i });
    await fireEvent.click(moveDay2Left);

    await waitFor(() => {
      expect(adapter.vault.reorderDays).toHaveBeenCalledWith(trip.id, [
        initialDays[1].id,
        initialDays[0].id,
        initialDays[2].id,
      ]);
    });

    // Also test Alt+ArrowRight keyboard reorder on Day 1 handle
    const day1Handle = within(board).getByRole("button", { name: /Reorder Day 1/i });
    await fireEvent.keyDown(day1Handle, { key: "ArrowRight", altKey: true });
    await waitFor(() => {
      expect(adapter.vault.reorderDays).toHaveBeenCalledTimes(2);
    });
  });

  it("reorders days when dragging a Day header and dropping onto a target Day's section body or entry", async () => {
    const trip = makeTrip({ dayCount: 2 });
    const initialDays = scheduleFixture(trip);
    initialDays[1].sections[0].entries = [
      {
        id: "entry-day2-first",
        sectionId: initialDays[1].sections[0].id,
        cardId: null,
        title: "Morning Coffee",
        notes: null,
        sortOrder: 0,
        linkedCard: null,
      },
    ];

    const adapter = scenarioApp(
      { initialTrips: [trip], scheduleDays: { [trip.id]: initialDays } },
      {
        reorderDays: async () => undefined,
        getTripScheduleDays: async () => initialDays,
      },
    );
    const board = await openScheduleTab(adapter);

    const day1Col = board.querySelector(`[data-schedule-day-id="${initialDays[0].id}"]`) as HTMLElement;
    const day1Header = within(day1Col).getByTestId("day-header");
    const day2SectionBody = board.querySelector(
      `[data-schedule-section-id="${initialDays[1].sections[0].id}"]`,
    ) as HTMLElement;
    const day2Entry = board.querySelector('[data-entry-id="entry-day2-first"]') as HTMLElement;

    // Drop Day 1 onto Day 2's section body
    await fireEvent.dragStart(day1Header);
    await fireEvent.dragOver(day2SectionBody);
    await fireEvent.drop(day2SectionBody);
    await waitFor(() => {
      expect(adapter.vault.reorderDays).toHaveBeenNthCalledWith(1, trip.id, [
        initialDays[1].id,
        initialDays[0].id,
      ]);
    });

    // Drop Day 1 directly onto an entry inside Day 2
    await fireEvent.dragStart(day1Header);
    await fireEvent.dragOver(day2Entry);
    await fireEvent.drop(day2Entry);
    await waitFor(() => {
      expect(adapter.vault.reorderDays).toHaveBeenNthCalledWith(2, trip.id, [
        initialDays[1].id,
        initialDays[0].id,
      ]);
    });
  });

  it("hides redundant All-Day header until custom Sections exist, then supports rename, reorder, and delete with rescue confirmation", async () => {
    const trip = makeTrip({ dayCount: 1 });
    let currentDays = scheduleFixture(trip);

    const adapter = scenarioApp(
      { initialTrips: [trip], scheduleDays: { [trip.id]: currentDays } },
      {
        createSection: async (dayId, name) => {
          const sec = {
            id: `sec-${name.toLowerCase()}`,
            dayId,
            name,
            isDefaultAllDay: false,
            sortOrder: currentDays[0].sections.length,
            entries: [],
          };
          currentDays = structuredClone(currentDays);
          currentDays[0].sections.push(sec);
          return sec;
        },
        renameSection: async (sectionId, name) => {
          currentDays = structuredClone(currentDays);
          const sec = currentDays[0].sections.find((s) => s.id === sectionId)!;
          sec.name = name;
          return sec;
        },
        reorderSections: async (_dayId, sectionIds) => {
          currentDays = structuredClone(currentDays);
          currentDays[0].sections = sectionIds.map((id, idx) => ({
            ...currentDays[0].sections.find((s) => s.id === id)!,
            sortOrder: idx,
          }));
        },
        deleteSection: async (sectionId) => {
          currentDays = structuredClone(currentDays);
          const target = currentDays[0].sections.find((s) => s.id === sectionId)!;
          currentDays[0].sections[0].entries.push(...target.entries);
          currentDays[0].sections = currentDays[0].sections.filter((s) => s.id !== sectionId);
        },
        getTripScheduleDays: async () => structuredClone(currentDays),
      },
    );

    const board = await openScheduleTab(adapter);
    const day1 = within(board).getByRole("region", { name: /Day 1/i });

    // Progressive mode: All-Day subheader is omitted while no custom sections exist
    expect(within(day1).queryByRole("heading", { name: "All-Day" })).not.toBeInTheDocument();

    // Add Morning quick-pick -> reveals All-Day and Morning section headers
    await fireEvent.click(within(day1).getByRole("button", { name: /Add section to Day 1/i }));
    await fireEvent.click(within(day1).getByRole("button", { name: /^Morning$/i }));
    expect(await within(day1).findByRole("region", { name: "All-Day" })).toBeInTheDocument();
    expect(within(day1).getByRole("region", { name: "Morning" })).toBeInTheDocument();

    // Add custom section "Late Night"
    await fireEvent.click(within(day1).getByRole("button", { name: /Add section to Day 1/i }));
    await fireEvent.input(within(day1).getByLabelText(/New section name/i), {
      target: { value: "Late Night" },
    });
    await fireEvent.click(within(day1).getByRole("button", { name: /^Add Section$/i }));
    expect(await within(day1).findByRole("region", { name: "Late Night" })).toBeInTheDocument();

    // Rename "Late Night" -> empty submit shows validation alert & aria-invalid, then typing clears it
    await fireEvent.click(within(day1).getByRole("button", { name: /Rename Late Night/i }));
    const renameInput = within(day1).getByLabelText(/Rename section/i);
    await fireEvent.input(renameInput, { target: { value: "   " } });
    await fireEvent.click(within(day1).getByRole("button", { name: /^Save$/i }));
    expect(renameInput).toHaveAttribute("aria-invalid", "true");
    expect(within(day1).getByRole("alert")).toHaveTextContent(/Section name cannot be empty/i);
    expect(adapter.vault.renameSection).not.toHaveBeenCalled();

    await fireEvent.input(renameInput, {
      target: { value: "Evening Drinks" },
    });
    expect(renameInput).not.toHaveAttribute("aria-invalid", "true");
    expect(within(day1).queryByRole("alert")).not.toBeInTheDocument();
    await fireEvent.click(within(day1).getByRole("button", { name: /^Save$/i }));
    expect(await within(day1).findByRole("region", { name: "Evening Drinks" })).toBeInTheDocument();

    // Move "Evening Drinks" up above "Morning"
    await fireEvent.click(within(day1).getByRole("button", { name: /Move Evening Drinks up/i }));
    await waitFor(() => {
      expect(adapter.vault.reorderSections).toHaveBeenCalledWith(currentDays[0].id, [
        currentDays[0].sections[0].id,
        "sec-late night",
        "sec-morning",
      ]);
    });
    const deleteEveningBtn = within(day1).getByRole("button", { name: /Delete Evening Drinks/i });
    await waitFor(() => expect(deleteEveningBtn).not.toBeDisabled());

    // Put an entry inside Morning, then attempt to delete Morning -> requires rescue confirmation
    currentDays[0].sections.find((s) => s.id === "sec-morning")!.entries.push({
      id: "e-rescue",
      sectionId: "sec-morning",
      cardId: null,
      title: "Matcha Tasting",
      notes: null,
      sortOrder: 0,
      linkedCard: null,
    });
    // Trigger refresh by deleting empty Evening Drinks first
    await fireEvent.click(deleteEveningBtn);
    await waitFor(() => {
      expect(adapter.vault.deleteSection).toHaveBeenCalledWith("sec-late night");
    });
    expect(await within(day1).findByText("Matcha Tasting")).toBeInTheDocument();

    await fireEvent.click(within(day1).getByRole("button", { name: /Delete Morning/i }));
    expect(within(day1).getByRole("alert")).toHaveTextContent(/move to All-Day/i);
    await fireEvent.click(within(day1).getByRole("button", { name: /Move & Delete/i }));

    await waitFor(() => {
      expect(adapter.vault.deleteSection).toHaveBeenCalledWith("sec-morning");
    });
    // Back to default-only section -> All-Day header hides again, rescued entry stays visible
    expect(within(day1).queryByRole("heading", { name: "All-Day" })).not.toBeInTheDocument();
    expect(within(day1).getByText("Matcha Tasting")).toBeInTheDocument();
  });

  it("renders rich visual linked Card tiles and compact standalone cards, supports Show on Canvas, external links, editing, moving, and removing", async () => {
    const trip = makeTrip({ dayCount: 2 });
    const categories = makeCategories(trip.id);
    const longNotes =
      "Arrive before 7am to walk the lower torii tunnel before tour buses arrive. Bring comfortable shoes and stop at the midway tea house overlooking southern Kyoto.";
    const linkedCard = makeCard({
      id: "card-inari",
      title: "Fushimi Inari Taisha",
      categoryId: "cat-go",
      imagePath: "/vault/inari.jpg",
      imageFit: "fit",
      notes: longNotes,
      sourceUrl: "https://www.inari.jp/en/",
    });
    const days = scheduleFixture(trip);
    days[0].sections[0].entries = [
      {
        id: "entry-linked",
        sectionId: days[0].sections[0].id,
        cardId: linkedCard.id,
        title: null,
        notes: "Take JR Nara Line from Kyoto Station",
        sortOrder: 0,
        linkedCard,
      },
      {
        id: "entry-standalone",
        sectionId: days[0].sections[0].id,
        cardId: null,
        title: "Drop bags at hotel",
        notes: "Lobby storage opens at 8am",
        sortOrder: 1,
        linkedCard: null,
      },
    ];

    const adapter = scenarioApp(
      {
        initialTrips: [trip],
        initialCards: [linkedCard],
        initialCategories: categories,
        scheduleDays: { [trip.id]: days },
      },
      {
        updateScheduleEntry: async () => days[0].sections[0].entries[1],
        moveScheduleEntry: async () => undefined,
        deleteScheduleEntry: async () => undefined,
        getTripScheduleDays: async () => days,
      },
    );

    const board = await openScheduleTab(adapter);
    const day1 = within(board).getByRole("region", { name: /Day 1/i });

    // Linked card renders thumbnail honoring imageFit="fit", Category pill, source domain, expandable card notes, and entry notes
    const linkedTile = day1.querySelector('[data-entry-id="entry-linked"]') as HTMLElement;
    expect(linkedTile).toHaveAttribute("data-entry-kind", "linked");
    const img = within(linkedTile).getByRole("img", { name: "Fushimi Inari Taisha" });
    expect(img).toHaveAttribute("src", "/vault/inari.jpg");
    expect(img.className).toContain("object-contain");
    expect(within(linkedTile).getByText("Places to Go")).toBeInTheDocument();
    expect(within(linkedTile).getByText("Take JR Nara Line from Kyoto Station")).toBeInTheDocument();

    // Expandable linked card note toggle
    await fireEvent.click(within(linkedTile).getByRole("button", { name: /Show more/i }));
    expect(within(linkedTile).getByRole("button", { name: /Show less/i })).toBeInTheDocument();

    // External URL button opens source URL
    await fireEvent.click(within(linkedTile).getByRole("button", { name: /inari\.jp/i }));
    expect(adapter.test.log.openedUrls).toEqual(["https://www.inari.jp/en/"]);

    // Standalone card renders compactly with zero <img> elements
    const standaloneTile = day1.querySelector('[data-entry-id="entry-standalone"]') as HTMLElement;
    expect(standaloneTile).toHaveAttribute("data-entry-kind", "standalone");
    expect(within(standaloneTile).queryByRole("img")).not.toBeInTheDocument();
    expect(within(standaloneTile).getByText("Drop bags at hotel")).toBeInTheDocument();

    // Inline edit standalone entry
    await fireEvent.click(within(standaloneTile).getByRole("button", { name: /Edit Drop bags at hotel/i }));
    await fireEvent.input(within(standaloneTile).getByLabelText(/Edit entry title/i), {
      target: { value: "Drop luggage at concierge" },
    });
    await fireEvent.click(within(standaloneTile).getByRole("button", { name: /^Save$/i }));
    await waitFor(() => {
      expect(adapter.vault.updateScheduleEntry).toHaveBeenCalledWith({
        id: "entry-standalone",
        title: "Drop luggage at concierge",
        notes: "Lobby storage opens at 8am",
      });
    });

    // Click-move standalone entry to Day 2
    const moveSelect = await within(standaloneTile).findByLabelText(/Move entry Drop bags at hotel to/i);
    await waitFor(() => expect(moveSelect).not.toBeDisabled());
    await fireEvent.change(moveSelect, { target: { value: days[1].sections[0].id } });
    await waitFor(() => {
      expect(adapter.vault.moveScheduleEntry).toHaveBeenCalledWith({
        entryId: "entry-standalone",
        targetSectionId: days[1].sections[0].id,
        targetIndex: 0,
      });
    });

    // Drag-and-drop linked entry across days onto Day 2
    const day2DropZone = board.querySelector(`[data-schedule-section-id="${days[1].sections[0].id}"]`) as HTMLElement;
    await fireEvent.dragStart(linkedTile);
    await fireEvent.dragOver(day2DropZone);
    await fireEvent.drop(day2DropZone);
    await waitFor(() => {
      expect(adapter.vault.moveScheduleEntry).toHaveBeenCalledWith({
        entryId: "entry-linked",
        targetSectionId: days[1].sections[0].id,
        targetIndex: 0,
      });
    });

    // Remove standalone entry
    const removeBtn = within(standaloneTile).getByRole("button", { name: /Remove Drop bags at hotel/i });
    await waitFor(() => expect(removeBtn).not.toBeDisabled());
    await fireEvent.click(removeBtn);
    await waitFor(() => {
      expect(adapter.vault.deleteScheduleEntry).toHaveBeenCalledWith("entry-standalone");
    });

    // Show on Canvas switches back to Canvas tab
    await fireEvent.click(within(linkedTile).getByRole("button", { name: /Show on Canvas/i }));
    expect(screen.getByRole("tab", { name: /^Canvas$/i })).toHaveAttribute("aria-selected", "true");
    expect(await screen.findByTestId("canvas-surface")).toBeInTheDocument();
  });

  it("provides accessible Move up and Move down controls for intra-Section Schedule Entry reordering", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const card = makeCard({ id: "c-first", title: "Fushimi Inari" });
    const days = scheduleFixture(trip);
    const secId = days[0].sections[0].id;
    days[0].sections[0].entries = [
      {
        id: "entry-0",
        sectionId: secId,
        cardId: card.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard: card,
      },
      {
        id: "entry-1",
        sectionId: secId,
        cardId: null,
        title: "Drop bags at hotel",
        notes: null,
        sortOrder: 1,
        linkedCard: null,
      },
    ];

    const adapter = scenarioApp(
      {
        initialTrips: [trip],
        initialCards: [card],
        scheduleDays: { [trip.id]: days },
      },
      {
        moveScheduleEntry: async () => undefined,
        getTripScheduleDays: async () => days,
      },
    );

    const board = await openScheduleTab(adapter);
    const linkedTile = board.querySelector('[data-entry-id="entry-0"]') as HTMLElement;
    const standaloneTile = board.querySelector('[data-entry-id="entry-1"]') as HTMLElement;

    const firstMoveUp = within(linkedTile).getByRole("button", { name: /Move entry Fushimi Inari up/i });
    const firstMoveDown = within(linkedTile).getByRole("button", { name: /Move entry Fushimi Inari down/i });
    const secondMoveUp = within(standaloneTile).getByRole("button", { name: /Move entry Drop bags at hotel up/i });
    const secondMoveDown = within(standaloneTile).getByRole("button", { name: /Move entry Drop bags at hotel down/i });

    expect(firstMoveUp).toBeDisabled();
    expect(firstMoveDown).not.toBeDisabled();
    expect(secondMoveUp).not.toBeDisabled();
    expect(secondMoveDown).toBeDisabled();

    await fireEvent.click(firstMoveDown);
    await waitFor(() => {
      expect(adapter.vault.moveScheduleEntry).toHaveBeenNthCalledWith(1, {
        entryId: "entry-0",
        targetSectionId: secId,
        targetIndex: 1,
      });
    });

    await waitFor(() => expect(secondMoveUp).not.toBeDisabled());
    await fireEvent.click(secondMoveUp);
    await waitFor(() => {
      expect(adapter.vault.moveScheduleEntry).toHaveBeenNthCalledWith(2, {
        entryId: "entry-1",
        targetSectionId: secId,
        targetIndex: 0,
      });
    });
  });

  it("supports collapsible Cards tray with All default, day badges, Category/Unscheduled/search filters, drag-to-day, and + quick-schedule picker", async () => {
    const trip = makeTrip({ dayCount: 2 });
    const categories = makeCategories(trip.id);
    const hotel = makeCard({ id: "c-hotel", title: "Ace Hotel Kyoto", categoryId: "cat-stay" });
    const ramen = makeCard({ id: "c-ramen", title: "Ichiran Ramen", categoryId: "cat-eat" });
    const loose = makeCard({ id: "c-loose", title: "Nishiki Market Walk", categoryId: null });

    let currentDays = scheduleFixture(trip);
    currentDays[0].sections[0].entries = [
      {
        id: "e-hotel-d1",
        sectionId: currentDays[0].sections[0].id,
        cardId: hotel.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard: hotel,
      },
    ];

    const adapter = scenarioApp(
      {
        initialTrips: [trip],
        initialCards: [hotel, ramen, loose],
        initialCategories: categories,
        scheduleDays: { [trip.id]: currentDays },
      },
      {
        createLinkedEntry: async ({ sectionId, cardId }) => {
          currentDays = structuredClone(currentDays);
          const card = [hotel, ramen, loose].find((c) => c.id === cardId)!;
          const entry = {
            id: `e-${cardId}-${sectionId}`,
            sectionId,
            cardId,
            title: null,
            notes: null,
            sortOrder: 0,
            linkedCard: card,
          };
          for (const d of currentDays) {
            const sec = d.sections.find((s) => s.id === sectionId);
            if (sec) sec.entries.push(entry);
          }
          return entry;
        },
        getTripScheduleDays: async () => structuredClone(currentDays),
      },
    );

    const board = await openScheduleTab(adapter);

    // Tray toggle shows unscheduled count (2: ramen + loose) and can collapse/expand
    const trayToggle = within(board).getByRole("button", { name: /Cards/i });
    expect(trayToggle).toHaveAttribute("aria-expanded", "true");
    expect(trayToggle).toHaveTextContent("2");

    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });
    // Shows ALL cards by default, including already-scheduled hotel with its Day 1 badge
    expect(within(tray).getByText("Ace Hotel Kyoto")).toBeInTheDocument();
    expect(within(tray).getByText("Day 1")).toBeInTheDocument();
    expect(within(tray).getByText("Ichiran Ramen")).toBeInTheDocument();
    expect(within(tray).getByText("Nishiki Market Walk")).toBeInTheDocument();

    // Filter by Unscheduled toggle -> hides hotel, keeps ramen and loose
    await fireEvent.click(within(tray).getByRole("button", { name: /Unscheduled/i }));
    expect(within(tray).queryByText("Ace Hotel Kyoto")).not.toBeInTheDocument();
    expect(within(tray).getByText("Ichiran Ramen")).toBeInTheDocument();
    expect(within(tray).getByText("Nishiki Market Walk")).toBeInTheDocument();

    // Filter by Category chip "Places to Eat" -> only ramen
    await fireEvent.click(within(tray).getByRole("button", { name: /Places to Eat/i }));
    expect(within(tray).getByText("Ichiran Ramen")).toBeInTheDocument();
    expect(within(tray).queryByText("Nishiki Market Walk")).not.toBeInTheDocument();

    // Search that matches nothing -> actionable empty state with Reset filters
    await fireEvent.input(within(tray).getByLabelText(/Filter cards/i), {
      target: { value: "Nonexistent Temple" },
    });
    expect(within(tray).getByText(/No matching Cards/i)).toBeInTheDocument();
    await fireEvent.click(within(tray).getByRole("button", { name: /Reset filters/i }));
    expect(within(tray).getByText("Ace Hotel Kyoto")).toBeInTheDocument();
    expect(within(tray).getByText("Ichiran Ramen")).toBeInTheDocument();
    expect(within(tray).getByText("Nishiki Market Walk")).toBeInTheDocument();

    // Filter by Uncategorized -> only loose
    await fireEvent.click(within(tray).getByRole("button", { name: /^Uncategorized$/i }));
    expect(within(tray).getByText("Nishiki Market Walk")).toBeInTheDocument();
    expect(within(tray).queryByText("Ace Hotel Kyoto")).not.toBeInTheDocument();
    await fireEvent.click(within(tray).getByRole("button", { name: /^All$/i }));

    // Drag Ace Hotel Kyoto (reusable!) from tray onto Day 2
    const hotelTrayCard = tray.querySelector('[data-tray-card-id="c-hotel"]') as HTMLElement;
    const day2DropZone = board.querySelector(`[data-schedule-section-id="${currentDays[1].sections[0].id}"]`) as HTMLElement;
    await fireEvent.dragStart(hotelTrayCard);
    await fireEvent.dragOver(day2DropZone);
    await fireEvent.drop(day2DropZone);

    await waitFor(() => {
      expect(adapter.vault.createLinkedEntry).toHaveBeenCalledWith({
        sectionId: currentDays[1].sections[0].id,
        cardId: "c-hotel",
      });
    });

    // Quick-schedule Ichiran Ramen via + button popover onto Day 2
    await fireEvent.click(within(tray).getByRole("button", { name: /Schedule Ichiran Ramen/i }));
    const picker = await screen.findByRole("dialog", { name: /Add Ichiran Ramen to Schedule/i });
    await fireEvent.click(within(picker).getByRole("button", { name: /Day 2/i }));

    await waitFor(() => {
      expect(adapter.vault.createLinkedEntry).toHaveBeenCalledWith({
        sectionId: currentDays[1].sections[0].id,
        cardId: "c-ramen",
      });
    });

    // Collapse tray
    await fireEvent.click(trayToggle);
    expect(trayToggle).toHaveAttribute("aria-expanded", "false");
    expect(within(board).queryByRole("complementary", { name: /Cards tray/i })).not.toBeInTheDocument();
  });

  it("honors targetIndex when dropping a tray Card onto a specific Schedule Entry", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const cardA = makeCard({ id: "c-a", title: "Kiyomizu-dera" });
    const cardB = makeCard({ id: "c-b", title: "Gion Tea House" });
    const days = scheduleFixture(trip);
    const secId = days[0].sections[0].id;
    days[0].sections[0].entries = [
      {
        id: "e-existing-0",
        sectionId: secId,
        cardId: cardA.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard: cardA,
      },
      {
        id: "e-existing-1",
        sectionId: secId,
        cardId: null,
        title: "Lunch break",
        notes: null,
        sortOrder: 1,
        linkedCard: null,
      },
    ];

    const adapter = scenarioApp(
      {
        initialTrips: [trip],
        initialCards: [cardA, cardB],
        scheduleDays: { [trip.id]: days },
      },
      {
        createLinkedEntry: async ({ sectionId, cardId }) => ({
          id: "e-new-from-tray",
          sectionId,
          cardId,
          title: null,
          notes: null,
          sortOrder: 2,
          linkedCard: cardB,
        }),
        moveScheduleEntry: async () => undefined,
        getTripScheduleDays: async () => days,
      },
    );

    const board = await openScheduleTab(adapter);
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });
    const trayCardB = tray.querySelector('[data-tray-card-id="c-b"]') as HTMLElement;
    const firstEntry = board.querySelector('[data-entry-id="e-existing-0"]') as HTMLElement;

    await fireEvent.dragStart(trayCardB);
    await fireEvent.dragOver(firstEntry);
    await fireEvent.drop(firstEntry);

    await waitFor(() => {
      expect(adapter.vault.createLinkedEntry).toHaveBeenCalledWith({
        sectionId: secId,
        cardId: "c-b",
      });
      expect(adapter.vault.moveScheduleEntry).toHaveBeenCalledWith({
        entryId: "e-new-from-tray",
        targetSectionId: secId,
        targetIndex: 0,
      });
    });
  });

  it("shows an actionable empty-trip tray state linking directly back to Canvas", async () => {
    const trip = makeTrip({ dayCount: 2 });
    const adapter = scenarioApp({ initialTrips: [trip], initialCards: [] });
    const board = await openScheduleTab(adapter);

    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });
    expect(within(tray).getByText(/No Cards in this Trip yet/i)).toBeInTheDocument();
    await fireEvent.click(within(tray).getByRole("button", { name: /Go to Canvas/i }));

    expect(screen.getByRole("tab", { name: /^Canvas$/i })).toHaveAttribute("aria-selected", "true");
    expect(await screen.findByTestId("canvas-surface")).toBeInTheDocument();
  });

  it("preserves Canvas camera position across Canvas <-> Schedule tab switches", async () => {
    const trip = makeTrip({ cameraX: 0, cameraY: 0, cameraZoom: 1, cameraInitialized: true });
    let savedTrip = { ...trip };
    const adapter = scenarioApp(
      { initialTrips: [trip] },
      {
        updateTripCamera: async (input) => {
          savedTrip = {
            ...savedTrip,
            cameraX: input.cameraX,
            cameraY: input.cameraY,
            cameraZoom: input.cameraZoom,
            cameraInitialized: true,
          };
          return savedTrip;
        },
      },
    );

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: trip.title });

    const surface = await screen.findByTestId("canvas-surface");
    await fireEvent.pointerDown(surface, { button: 0, clientX: 100, clientY: 100 });
    await fireEvent.pointerMove(window, { clientX: 250, clientY: 180 });
    await fireEvent.pointerUp(window, { clientX: 250, clientY: 180 });

    await waitFor(() => {
      expect(adapter.vault.updateTripCamera).toHaveBeenCalledWith({
        tripId: trip.id,
        cameraX: 150,
        cameraY: 80,
        cameraZoom: 1,
      });
    });

    // Switch to Schedule and back to Canvas
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    expect(screen.queryByTestId("canvas-surface")).not.toBeInTheDocument();

    await fireEvent.click(screen.getByRole("tab", { name: /^Canvas$/i }));
    const world = await screen.findByTestId("canvas-world");
    expect(world).toHaveStyle({ transform: "translate3d(150px, 80px, 0) scale(1)" });
  });

  it("releases WAL live-refresh deferral when collapsing Cards tray with quick-schedule open", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const card = makeCard({ id: "c1", title: "Fushimi Inari" });
    let currentDays = scheduleFixture(trip);
    let onVaultChangedCb: (() => void) | null = null;
    const triggerVaultChanged = () => {
      onVaultChangedCb?.();
    };

    const adapter = scenarioApp(
      {
        initialTrips: [trip],
        initialCards: [card],
        scheduleDays: { [trip.id]: currentDays },
      },
      {
        getTripSnapshot: async () => ({
          cards: [card],
          groups: [],
          categories: [],
          scheduleDays: structuredClone(currentDays),
        }),
      },
      {
        onVaultChanged: (handler) => {
          onVaultChangedCb = handler;
          return () => {
            onVaultChangedCb = null;
          };
        },
      },
    );

    const board = await openScheduleTab(adapter);
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });

    // Open quick-schedule popover (sets inline editing = true)
    await fireEvent.click(within(tray).getByRole("button", { name: /Schedule Fushimi Inari/i }));
    expect(await screen.findByRole("dialog", { name: /Add Fushimi Inari to Schedule/i })).toBeInTheDocument();

    // Collapse the tray while popover is open (e.g. keyboard activation of Cards toggle)
    const trayToggle = within(board).getByRole("button", { name: /Cards/i });
    await fireEvent.click(trayToggle);
    expect(within(board).queryByRole("complementary", { name: /Cards tray/i })).not.toBeInTheDocument();

    // External MCP commit adds a standalone entry -> must NOT be wedged
    currentDays = structuredClone(currentDays);
    currentDays[0].sections[0].entries.push({
      id: "e-external",
      sectionId: currentDays[0].sections[0].id,
      cardId: null,
      title: "External MCP Entry",
      notes: null,
      sortOrder: 0,
      linkedCard: null,
    });
    triggerVaultChanged();

    expect(await within(board).findByText("External MCP Entry")).toBeInTheDocument();
  });

  it("resets ScheduleBoard and ScheduleCardsTray transient state on Trip switch so WAL live-refresh is never wedged", async () => {
    const tripA = makeTrip({ id: "t-a", title: "Kyoto Spring", dayCount: 1 });
    const tripB = makeTrip({ id: "t-b", title: "Osaka Autumn", dayCount: 1 });
    const cardA = makeCard({ id: "c-a", tripId: "t-a", title: "Kiyomizu-dera" });
    const cardB = makeCard({ id: "c-b", tripId: "t-b", title: "Dotonbori" });
    let daysA = scheduleFixture(tripA);
    let daysB = scheduleFixture(tripB);
    let onVaultChangedCb: (() => void) | null = null;
    const triggerVaultChanged = () => {
      onVaultChangedCb?.();
    };

    const adapter = scenarioApp(
      {
        initialTrips: [tripA, tripB],
        initialCards: [cardA, cardB],
        scheduleDays: { "t-a": daysA, "t-b": daysB },
      },
      {
        getTripSnapshot: async (tripId) => ({
          cards: tripId === "t-a" ? [cardA] : [cardB],
          groups: [],
          categories: [],
          scheduleDays: structuredClone(tripId === "t-a" ? daysA : daysB),
        }),
      },
      {
        onVaultChanged: (handler) => {
          onVaultChangedCb = handler;
          return () => {
            onVaultChangedCb = null;
          };
        },
      },
    );

    const board = await openScheduleTab(adapter, "Kyoto Spring");
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });

    // Open an inline note editor on Trip A AND type a tray filter
    await fireEvent.click(within(board).getByRole("button", { name: /Add note to Day 1/i }));
    expect(within(board).getByLabelText(/Entry title/i)).toBeInTheDocument();
    await fireEvent.input(within(tray).getByLabelText(/Filter cards/i), {
      target: { value: "Kiyomizu" },
    });

    // Switch to Trip B in the sidebar while inline editor is open
    await fireEvent.click(screen.getByRole("button", { name: /Osaka Autumn/i }));
    await screen.findByRole("heading", { name: "Osaka Autumn" });

    // Inline editor and tray search filter from Trip A must be reset
    expect(within(board).queryByLabelText(/Entry title/i)).not.toBeInTheDocument();
    expect((within(tray).getByLabelText(/Filter cards/i) as HTMLInputElement).value).toBe("");
    expect(await within(tray).findByText("Dotonbori")).toBeInTheDocument();

    // External MCP commit on Trip B must live-refresh immediately (inline editing not wedged)
    daysB = structuredClone(daysB);
    daysB[0].sections[0].entries.push({
      id: "e-osaka-mcp",
      sectionId: daysB[0].sections[0].id,
      cardId: null,
      title: "Kuromon Market Walk",
      notes: null,
      sortOrder: 0,
      linkedCard: null,
    });
    triggerVaultChanged();

    expect(await within(board).findByText("Kuromon Market Walk")).toBeInTheDocument();
  });

  it("restores tray thumbnail when a broken Card's imagePath changes and repositions quick-schedule popover on scroll/resize", async () => {
    const trip = makeTrip({ dayCount: 1 });
    let currentCard = makeCard({ id: "c1", title: "Arashiyama", imagePath: "/vault/broken.jpg" });
    const days = scheduleFixture(trip);
    let onVaultChangedCb: (() => void) | null = null;
    const triggerVaultChanged = () => {
      onVaultChangedCb?.();
    };

    const adapter = scenarioApp(
      {
        initialTrips: [trip],
        initialCards: [currentCard],
        scheduleDays: { [trip.id]: days },
      },
      {
        getTripSnapshot: async () => ({
          cards: [currentCard],
          groups: [],
          categories: [],
          scheduleDays: structuredClone(days),
        }),
      },
      {
        onVaultChanged: (handler) => {
          onVaultChangedCb = handler;
          return () => {
            onVaultChangedCb = null;
          };
        },
      },
    );

    const board = await openScheduleTab(adapter);
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });

    // Fail the broken thumbnail image
    const img = within(tray).getByRole("img", { name: "Arashiyama" });
    await fireEvent.error(img);
    expect(within(tray).queryByRole("img", { name: "Arashiyama" })).not.toBeInTheDocument();

    // External refresh updates card.imagePath to a valid file -> thumbnail must reappear
    currentCard = { ...currentCard, imagePath: "/vault/fixed.jpg" };
    triggerVaultChanged();

    const restoredImg = await within(tray).findByRole("img", { name: "Arashiyama" });
    expect(restoredImg).toHaveAttribute("src", "/vault/fixed.jpg");

    // Open quick-schedule popover and verify resize repositions it from trigger rect
    const scheduleBtn = within(tray).getByRole("button", { name: /Schedule Arashiyama/i });
    let triggerTop = 100;
    scheduleBtn.getBoundingClientRect = () =>
      ({
        top: triggerTop,
        bottom: triggerTop + 24,
        left: 240,
        right: 264,
        width: 24,
        height: 24,
        x: 240,
        y: triggerTop,
        toJSON: () => ({}),
      }) as DOMRect;

    await fireEvent.click(scheduleBtn);
    const dialog = await screen.findByRole("dialog", { name: /Add Arashiyama to Schedule/i });
    expect(dialog.style.top).toBe("130px");

    triggerTop = 200;
    await fireEvent(window, new Event("resize"));
    expect(dialog.style.top).toBe("230px");
  });

  it("displays formatted Price pills in the Schedule Cards tray alongside Category pills and omits them when unpriced", async () => {
    const trip = makeTrip({ dayCount: 1, currency: "JPY" });
    const categories = makeCategories(trip.id);
    const hotel = makeCard({
      id: "c-hotel",
      title: "Hoshinoya Kyoto",
      categoryId: "cat-stay",
      priceMinMinor: 48000,
      priceMaxMinor: 65000,
    });
    const park = makeCard({
      id: "c-park",
      title: "Maruyama Park",
      categoryId: "cat-go",
      priceMinMinor: 0,
      priceMaxMinor: 0,
    });
    const unpriced = makeCard({
      id: "c-walk",
      title: "Philosopher's Path",
      categoryId: null,
      priceMinMinor: null,
      priceMaxMinor: null,
    });

    const adapter = scenarioApp({
      initialTrips: [trip],
      initialCards: [hotel, park, unpriced],
      initialCategories: categories,
      scheduleDays: { [trip.id]: scheduleFixture(trip) },
    });

    const board = await openScheduleTab(adapter);
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });

    const hotelTile = tray.querySelector('[data-tray-card-id="c-hotel"]') as HTMLElement;
    expect(within(hotelTile).getByText("Places to Stay")).toBeInTheDocument();
    const hotelPrice = within(hotelTile).getByTestId("tray-card-price");
    expect(hotelPrice).toHaveTextContent("JP¥480–JP¥650");
    expect(hotelPrice).toHaveAttribute("aria-label", "Price: JP¥480 to JP¥650");
    expect(hotelPrice.className).toContain("tabular-nums");

    const parkTile = tray.querySelector('[data-tray-card-id="c-park"]') as HTMLElement;
    expect(within(parkTile).getByTestId("tray-card-price")).toHaveTextContent("Free");

    const unpricedTile = tray.querySelector('[data-tray-card-id="c-walk"]') as HTMLElement;
    expect(within(unpricedTile).queryByTestId("tray-card-price")).not.toBeInTheDocument();
  });

  it("supports linked entry price inheritance, override cue, one-click Reset to Card price, validation, and standalone entry Category + Price forms", async () => {
    const trip = makeTrip({ dayCount: 1, currency: "CNY" });
    const categories = makeCategories(trip.id);
    const hotel = makeCard({
      id: "c-hotel",
      title: "Ace Hotel Kyoto",
      categoryId: "cat-stay",
      priceMinMinor: 48000,
      priceMaxMinor: 65000,
    });

    let currentDays = scheduleFixture(trip);
    const secId = currentDays[0].sections[0].id;
    currentDays[0].sections[0].entries = [
      {
        id: "e-hotel",
        sectionId: secId,
        cardId: hotel.id,
        title: null,
        notes: null,
        priceMinMinor: null,
        priceMaxMinor: null,
        categoryId: null,
        sortOrder: 0,
        linkedCard: hotel,
      },
    ];

    const adapter = scenarioApp(
      {
        initialTrips: [trip],
        initialCards: [hotel],
        initialCategories: categories,
        scheduleDays: { [trip.id]: currentDays },
      },
      {
        createStandaloneEntry: async (input) => {
          currentDays = structuredClone(currentDays);
          const created = {
            id: "e-standalone-new",
            sectionId: input.sectionId,
            cardId: null,
            title: input.title,
            notes: input.notes,
            priceMinMinor: input.priceMinMinor ?? null,
            priceMaxMinor: input.priceMaxMinor ?? null,
            categoryId: input.categoryId ?? null,
            sortOrder: currentDays[0].sections[0].entries.length,
            linkedCard: null,
          };
          currentDays[0].sections[0].entries.push(created);
          return created;
        },
        updateScheduleEntry: async (input) => {
          currentDays = structuredClone(currentDays);
          const entry = currentDays[0].sections[0].entries.find((e) => e.id === input.id)!;
          if (input.title !== undefined) entry.title = input.title;
          entry.notes = input.notes;
          if (input.priceMinMinor !== undefined) entry.priceMinMinor = input.priceMinMinor;
          if (input.priceMaxMinor !== undefined) entry.priceMaxMinor = input.priceMaxMinor;
          if (input.categoryId !== undefined) entry.categoryId = input.categoryId;
          return entry;
        },
        getTripScheduleDays: async () => structuredClone(currentDays),
      },
    );

    const board = await openScheduleTab(adapter);
    const linkedTile = board.querySelector('[data-entry-id="e-hotel"]') as HTMLElement;

    // Inherits Card price by default (no override attribute)
    const inheritedPill = within(linkedTile).getByTestId("entry-price-pill");
    expect(inheritedPill).toHaveTextContent("¥480–¥650");
    expect(inheritedPill).not.toHaveAttribute("data-price-override");

    // Click price pill -> opens inline editor with inherited hint; test invalid max < min first
    await fireEvent.click(inheritedPill);
    expect(within(linkedTile).getByText(/Inherits Card price \(¥480–¥650\)/i)).toBeInTheDocument();

    await fireEvent.input(within(linkedTile).getByLabelText(/Minimum price/i), {
      target: { value: "950" },
    });
    await fireEvent.input(within(linkedTile).getByLabelText(/Maximum price/i), {
      target: { value: "800" },
    });
    await fireEvent.click(within(linkedTile).getByRole("button", { name: /^Save$/i }));
    expect(within(linkedTile).getByRole("alert")).toHaveTextContent(/Maximum price cannot be less/i);
    expect(adapter.vault.updateScheduleEntry).not.toHaveBeenCalled();

    // Clear max so single Min saves exact override ¥950
    await fireEvent.input(within(linkedTile).getByLabelText(/Maximum price/i), {
      target: { value: "" },
    });
    await fireEvent.click(within(linkedTile).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(adapter.vault.updateScheduleEntry).toHaveBeenCalledWith({
        id: "e-hotel",
        title: null,
        notes: null,
        priceMinMinor: 95000,
        priceMaxMinor: 95000,
      });
    });

    // Overridden pill shows override cue + tooltip with Card's price
    const overridePill = await within(linkedTile).findByTestId("entry-price-pill");
    expect(overridePill).toHaveTextContent("¥950");
    expect(overridePill).toHaveAttribute("data-price-override", "true");
    expect(overridePill).toHaveAttribute("title", "Entry price override (Card price: ¥480–¥650)");

    // One-click Reset to Card price restores inherited Card price
    await fireEvent.click(overridePill);
    await fireEvent.click(within(linkedTile).getByRole("button", { name: /Reset to Card price/i }));

    await waitFor(() => {
      expect(adapter.vault.updateScheduleEntry).toHaveBeenLastCalledWith({
        id: "e-hotel",
        title: null,
        notes: null,
        priceMinMinor: null,
        priceMaxMinor: null,
      });
    });
    await waitFor(() => {
      const restored = within(linkedTile).getByTestId("entry-price-pill");
      expect(restored).toHaveTextContent("¥480–¥650");
      expect(restored).not.toHaveAttribute("data-price-override");
    });

    // Add standalone entry with Category and Price range
    await fireEvent.click(within(board).getByRole("button", { name: /Add note to Day 1/i }));
    await fireEvent.input(within(board).getByLabelText(/Entry title/i), {
      target: { value: "Ramen Dinner" },
    });
    await fireEvent.change(within(board).getByLabelText(/Entry category/i), {
      target: { value: "cat-eat" },
    });
    await fireEvent.input(within(board).getByLabelText(/Minimum price/i), {
      target: { value: "45" },
    });
    await fireEvent.input(within(board).getByLabelText(/Maximum price/i), {
      target: { value: "80" },
    });
    await fireEvent.click(within(board).getByRole("button", { name: /^Add Entry$/i }));

    await waitFor(() => {
      expect(adapter.vault.createStandaloneEntry).toHaveBeenCalledWith({
        sectionId: secId,
        title: "Ramen Dinner",
        notes: null,
        priceMinMinor: 4500,
        priceMaxMinor: 8000,
        categoryId: "cat-eat",
      });
    });

    const standaloneTile = (await within(board).findByText("Ramen Dinner")).closest(
      "[data-entry-id]",
    ) as HTMLElement;
    expect(within(standaloneTile).getByText("Places to Eat")).toBeInTheDocument();
    expect(within(standaloneTile).getByTestId("entry-price-pill")).toHaveTextContent("¥45–¥80");

    // Edit standalone entry using Free preset
    await fireEvent.click(within(standaloneTile).getByTestId("entry-price-pill"));
    await fireEvent.click(within(standaloneTile).getByRole("button", { name: /^Free$/i }));
    await fireEvent.click(within(standaloneTile).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(within(standaloneTile).getByTestId("entry-price-pill")).toHaveTextContent("Free");
    });
  });

  it("renders Section subtotals and Day totals with unpriced counts and omits them when no entries are priced", async () => {
    const trip = makeTrip({ dayCount: 2, currency: "CNY" });
    const days = scheduleFixture(trip);
    // Day 1 subdivided into All-Day (1 priced + 1 unpriced), Morning (1 Free), Afternoon (1 unpriced only)
    days[0].sections = [
      {
        id: "d1-all",
        dayId: days[0].id,
        name: "All-Day",
        isDefaultAllDay: true,
        sortOrder: 0,
        entries: [
          {
            id: "e1",
            sectionId: "d1-all",
            cardId: null,
            title: "Train pass",
            notes: null,
            priceMinMinor: 20000,
            priceMaxMinor: 25000,
            categoryId: null,
            sortOrder: 0,
            linkedCard: null,
          },
          {
            id: "e2",
            sectionId: "d1-all",
            cardId: null,
            title: "Walk around Gion",
            notes: null,
            priceMinMinor: null,
            priceMaxMinor: null,
            categoryId: null,
            sortOrder: 1,
            linkedCard: null,
          },
        ],
      },
      {
        id: "d1-morning",
        dayId: days[0].id,
        name: "Morning",
        isDefaultAllDay: false,
        sortOrder: 1,
        entries: [
          {
            id: "e3",
            sectionId: "d1-morning",
            cardId: null,
            title: "Shrine grounds",
            notes: null,
            priceMinMinor: 0,
            priceMaxMinor: 0,
            categoryId: null,
            sortOrder: 0,
            linkedCard: null,
          },
        ],
      },
      {
        id: "d1-afternoon",
        dayId: days[0].id,
        name: "Afternoon",
        isDefaultAllDay: false,
        sortOrder: 2,
        entries: [
          {
            id: "e4",
            sectionId: "d1-afternoon",
            cardId: null,
            title: "Window shopping",
            notes: null,
            priceMinMinor: null,
            priceMaxMinor: null,
            categoryId: null,
            sortOrder: 0,
            linkedCard: null,
          },
        ],
      },
    ];
    // Day 2 has only an unpriced entry -> day total must be omitted
    days[1].sections[0].entries = [
      {
        id: "e5",
        sectionId: days[1].sections[0].id,
        cardId: null,
        title: "Explore neighborhood",
        notes: null,
        priceMinMinor: null,
        priceMaxMinor: null,
        categoryId: null,
        sortOrder: 0,
        linkedCard: null,
      },
    ];

    const adapter = scenarioApp({
      initialTrips: [trip],
      scheduleDays: { [trip.id]: days },
    });

    const board = await openScheduleTab(adapter);
    const day1 = within(board).getByRole("region", { name: /Day 1/i });
    const day2 = within(board).getByRole("region", { name: /Day 2/i });

    // Day 1 header total shows ¥200–¥250 · 2 unpriced
    const day1Total = within(day1).getByTestId("day-total");
    expect(day1Total).toHaveTextContent("¥200–¥250");
    expect(day1Total).toHaveTextContent("· 2 unpriced");

    // Day 2 header omits day-total completely
    expect(within(day2).queryByTestId("day-total")).not.toBeInTheDocument();

    // Section subtotals
    const allDaySec = within(day1).getByRole("region", { name: "All-Day" });
    expect(within(allDaySec).getByTestId("section-subtotal")).toHaveTextContent("¥200–¥250");
    expect(within(allDaySec).getByTestId("section-subtotal")).toHaveTextContent("· 1 unpriced");

    const morningSec = within(day1).getByRole("region", { name: "Morning" });
    expect(within(morningSec).getByTestId("section-subtotal")).toHaveTextContent("Free");

    const afternoonSec = within(day1).getByRole("region", { name: "Afternoon" });
    expect(within(afternoonSec).queryByTestId("section-subtotal")).not.toBeInTheDocument();
  });

  it("shows overall total, Budget status transitions (within/straddling/over), per-Category breakdown popover, and defers live refresh while open", async () => {
    let currentTrip = makeTrip({ dayCount: 1, currency: "CNY", budgetMinor: null });
    const categories = makeCategories(currentTrip.id);
    const hotel = makeCard({
      id: "c-hotel",
      title: "Kyoto Hotel",
      categoryId: "cat-stay",
      priceMinMinor: 100000,
      priceMaxMinor: 150000,
    });
    let currentDays = scheduleFixture(currentTrip);
    const secId = currentDays[0].sections[0].id;
    currentDays[0].sections[0].entries = [
      {
        id: "e-hotel",
        sectionId: secId,
        cardId: hotel.id,
        title: null,
        notes: null,
        priceMinMinor: null,
        priceMaxMinor: null,
        categoryId: null,
        sortOrder: 0,
        linkedCard: hotel,
      },
      {
        id: "e-taxi",
        sectionId: secId,
        cardId: null,
        title: "Airport taxi",
        notes: null,
        priceMinMinor: null,
        priceMaxMinor: null,
        categoryId: null,
        sortOrder: 1,
        linkedCard: null,
      },
    ];

    let onVaultChangedCb: (() => void) | null = null;
    const triggerVaultChanged = () => {
      onVaultChangedCb?.();
    };
    const adapter = scenarioApp(
      {
        initialTrips: [currentTrip],
        initialCards: [hotel],
        initialCategories: categories,
        scheduleDays: { [currentTrip.id]: currentDays },
      },
      {
        listTrips: async () => [structuredClone(currentTrip)],
        getTripSnapshot: async () => ({
          cards: [hotel],
          groups: [],
          categories,
          scheduleDays: structuredClone(currentDays),
        }),
        getTripScheduleDays: async () => structuredClone(currentDays),
        updateTrip: async (input) => {
          currentTrip = {
            ...currentTrip,
            title: input.title,
            startDate: input.startDate,
            dayCount: input.dayCount ?? currentTrip.dayCount,
            currency: input.currency ?? currentTrip.currency,
            budgetMinor: input.budgetMinor !== undefined ? input.budgetMinor : currentTrip.budgetMinor,
          };
          return structuredClone(currentTrip);
        },
      },
      {
        onVaultChanged: (handler) => {
          onVaultChangedCb = handler;
          return () => {
            onVaultChangedCb = null;
          };
        },
      },
    );

    const board = await openScheduleTab(adapter);
    const summary = within(board).getByTestId("schedule-summary");

    // Unset budget shows overall total + · 1 unpriced + quiet Set budget button
    expect(within(summary).getByTestId("schedule-total")).toHaveTextContent("¥1,000–¥1,500");
    expect(within(summary).getByTestId("schedule-total")).toHaveTextContent("· 1 unpriced");
    const setBudgetBtn = within(summary).getByRole("button", { name: /Set budget/i });

    // Open Budget & Category Breakdown popover
    await fireEvent.click(setBudgetBtn);
    const dialog = await screen.findByRole("dialog", {
      name: /Trip Budget and Category Breakdown/i,
    });

    // Category breakdown includes Places to Stay and Uncategorized, omits empty Places to Go / Eat
    const breakdownList = within(dialog).getByRole("list", {
      name: /Category budget breakdown/i,
    });
    expect(within(breakdownList).getByText("Places to Stay")).toBeInTheDocument();
    expect(within(breakdownList).getByText("¥1,000–¥1,500")).toBeInTheDocument();
    expect(within(breakdownList).getByText("Uncategorized")).toBeInTheDocument();
    expect(within(breakdownList).getByText("1 unpriced")).toBeInTheDocument();
    expect(within(breakdownList).queryByText("Places to Go")).not.toBeInTheDocument();

    // External vault-changed while popover is open must be deferred
    currentDays = structuredClone(currentDays);
    currentDays[0].sections[0].entries.push({
      id: "e-deferred",
      sectionId: secId,
      cardId: null,
      title: "Deferred External Entry",
      notes: null,
      priceMinMinor: null,
      priceMaxMinor: null,
      categoryId: null,
      sortOrder: 2,
      linkedCard: null,
    });
    triggerVaultChanged();
    await new Promise((r) => setTimeout(r, 20));
    expect(within(board).queryByText("Deferred External Entry")).not.toBeInTheDocument();

    // Set Budget = 2000 -> within (¥500–¥1,000 left)
    const budgetInput = within(dialog).getByLabelText(/Trip budget/i);
    await fireEvent.input(budgetInput, { target: { value: "2000" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      const pill = within(summary).getByTestId("budget-status-pill");
      expect(pill).toHaveAttribute("data-budget-status", "within");
      expect(pill).toHaveTextContent("¥500–¥1,000 left");
    });

    // Set Budget = 1200 -> straddling (up to ¥300 over)
    await fireEvent.input(budgetInput, { target: { value: "1200" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      const pill = within(summary).getByTestId("budget-status-pill");
      expect(pill).toHaveAttribute("data-budget-status", "straddling");
      expect(pill).toHaveTextContent("up to ¥300 over");
    });

    // Set Budget = 800 -> over (¥200–¥700 over)
    await fireEvent.input(budgetInput, { target: { value: "800" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      const pill = within(summary).getByTestId("budget-status-pill");
      expect(pill).toHaveAttribute("data-budget-status", "over");
      expect(pill).toHaveTextContent("¥200–¥700 over");
    });

    // Clear budget -> returns to Set budget
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Clear$/i }));
    await waitFor(() => {
      expect(within(summary).queryByTestId("budget-status-pill")).not.toBeInTheDocument();
      expect(within(summary).getByRole("button", { name: /Set budget/i })).toBeInTheDocument();
    });

    // Escape dismisses dialog, restores focus to a live toolbar trigger, and flushes deferred external reload
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(
        screen.queryByRole("dialog", { name: /Trip Budget and Category Breakdown/i }),
      ).not.toBeInTheDocument();
      expect(summary.contains(document.activeElement)).toBe(true);
    });
    expect(await within(board).findByText("Deferred External Entry")).toBeInTheDocument();
  });

  it("wires the opt-in Include prices & budget export checkbox (default unchecked) to HTML and PDF export", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const adapter = scenarioApp({
      initialTrips: [trip],
      scheduleDays: { [trip.id]: scheduleFixture(trip) },
    });

    const board = await openScheduleTab(adapter);
    await fireEvent.click(within(board).getByRole("button", { name: /Export Itinerary/i }));

    const exportDialog = await screen.findByRole("dialog", { name: /Export Itinerary/i });
    const budgetCheckbox = within(exportDialog).getByLabelText(
      /Include prices & budget/i,
    ) as HTMLInputElement;
    expect(budgetCheckbox.checked).toBe(false);

    // Export HTML with default unchecked -> includeBudget: false
    await fireEvent.click(within(exportDialog).getByRole("button", { name: /Offline HTML/i }));
    await waitFor(() => {
      expect(adapter.itinerary.saveItineraryHtml).toHaveBeenCalledWith({
        tripId: trip.id,
        includeBackupIdeas: false,
        includeBudget: false,
        defaultFilename: "kyoto-spring.html",
      });
    });

    // Re-open, check Include prices & budget, export PDF -> includeBudget: true
    await fireEvent.click(within(board).getByRole("button", { name: /Export Itinerary/i }));
    const exportDialog2 = await screen.findByRole("dialog", { name: /Export Itinerary/i });
    const budgetCheckbox2 = within(exportDialog2).getByLabelText(
      /Include prices & budget/i,
    ) as HTMLInputElement;
    await fireEvent.click(budgetCheckbox2);
    expect(budgetCheckbox2.checked).toBe(true);

    await fireEvent.click(within(exportDialog2).getByRole("button", { name: /Print-Ready PDF/i }));
    await waitFor(() => {
      expect(adapter.itinerary.printItineraryPdf).toHaveBeenCalledWith({
        tripId: trip.id,
        includeBackupIdeas: false,
        includeBudget: true,
      });
    });
  });

  it("displays compact Location pills on located Cards in the Schedule Cards tray alongside Category and Price pills", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const categories = makeCategories(trip.id);
    const locatedCard = makeCard({
      id: "card-loc",
      title: "Kiyomizu-dera",
      categoryId: "cat-go",
      priceMinMinor: 40000,
      priceMaxMinor: 40000,
      location: {
        name: "Kiyomizu-dera Temple",
        address: "1-294 Kiyomizu, Higashiyama Ward, Kyoto",
        latitude: 34.9949,
        longitude: 135.785,
      },
    });
    const unlocatedCard = makeCard({
      id: "card-unloc",
      title: "Packing List",
      location: null,
    });

    const adapter = scenarioApp({
      initialTrips: [trip],
      initialCards: [locatedCard, unlocatedCard],
      initialCategories: categories,
      scheduleDays: { [trip.id]: scheduleFixture(trip) },
    });

    const board = await openScheduleTab(adapter);
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });

    const locatedTile = tray.querySelector('[data-tray-card-id="card-loc"]') as HTMLElement;
    expect(within(locatedTile).getByText("Places to Go")).toBeInTheDocument();
    expect(within(locatedTile).getByTestId("tray-card-price")).toHaveTextContent("¥400");
    expect(within(locatedTile).getByTestId("tray-card-location")).toHaveTextContent(
      "Kiyomizu-dera Temple",
    );

    const unlocatedTile = tray.querySelector('[data-tray-card-id="card-unloc"]') as HTMLElement;
    expect(within(unlocatedTile).queryByTestId("tray-card-location")).not.toBeInTheDocument();

    // Filtering the tray by location name finds the located card
    await fireEvent.input(within(tray).getByLabelText(/Filter cards/i), {
      target: { value: "Higashiyama" },
    });
    expect(tray.querySelector('[data-tray-card-id="card-loc"]')).toBeInTheDocument();
    expect(tray.querySelector('[data-tray-card-id="card-unloc"]')).not.toBeInTheDocument();
  });

  it("displays inherited Location read-only on linked entries with Open in Maps, and supports attaching, editing, and clearing Location on standalone entries", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const kiyomizuLoc: Location = {
      name: "Kiyomizu-dera",
      address: "Kyoto, Japan",
      latitude: 34.9949,
      longitude: 135.785,
    };
    const linkedCard = makeCard({
      id: "c-kiyomizu",
      title: "Kiyomizu-dera",
      location: kiyomizuLoc,
    });
    let currentDays = scheduleFixture(trip);
    currentDays[0].sections[0].entries = [
      {
        id: "e-linked",
        sectionId: currentDays[0].sections[0].id,
        cardId: linkedCard.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard,
      },
    ];

    const adapter = scenarioApp(
      {
        initialTrips: [trip],
        initialCards: [linkedCard],
        scheduleDays: { [trip.id]: currentDays },
      },
      {
        createStandaloneEntry: async (input) => {
          const created = {
            id: "e-standalone-loc",
            sectionId: input.sectionId,
            cardId: null,
            title: input.title,
            notes: input.notes,
            location: input.location ?? null,
            sortOrder: currentDays[0].sections[0].entries.length,
            linkedCard: null,
          };
          currentDays = structuredClone(currentDays);
          currentDays[0].sections[0].entries.push(created);
          return created;
        },
        updateScheduleEntry: async (input) => {
          currentDays = structuredClone(currentDays);
          const entry = currentDays[0].sections[0].entries.find((e) => e.id === input.id)!;
          if (input.title !== undefined) entry.title = input.title;
          entry.notes = input.notes;
          if ("location" in input) {
            entry.location = input.location ?? null;
          }
          return entry;
        },
        getTripScheduleDays: async () => structuredClone(currentDays),
      },
    );

    const board = await openScheduleTab(adapter);
    const day1 = within(board).getByRole("region", { name: /Day 1/i });

    // Linked entry shows inherited Card location + Open in Maps button
    const linkedTile = day1.querySelector('[data-entry-id="e-linked"]') as HTMLElement;
    expect(within(linkedTile).getByTestId("entry-location")).toHaveTextContent("Kiyomizu-dera");
    await fireEvent.click(within(linkedTile).getByRole("button", { name: /Open Kiyomizu-dera in Maps/i }));
    expect(adapter.test.log.openedUrls).toEqual([
      "https://maps.apple.com/?ll=34.994900,135.785000&q=Kiyomizu-dera",
    ]);

    // Linked edit form displays inherited Card Location read-only (no search combobox override)
    await fireEvent.click(within(linkedTile).getByRole("button", { name: /Edit Kiyomizu-dera/i }));
    expect(within(linkedTile).getByTestId("edit-linked-location")).toHaveTextContent("Kiyomizu-dera");
    expect(within(linkedTile).getByTestId("edit-linked-location")).toHaveTextContent("from Card");
    expect(within(linkedTile).queryByRole("combobox")).not.toBeInTheDocument();
    await fireEvent.click(within(linkedTile).getByRole("button", { name: /^Cancel$/i }));

    // Add standalone entry with pasted coordinates via LocationSearchInput
    await fireEvent.click(within(day1).getByRole("button", { name: /Add note to Day 1/i }));
    await fireEvent.input(within(day1).getByLabelText(/^Entry title$/i), {
      target: { value: "Arrive at Kyoto Station" },
    });
    const addCombo = within(day1).getByRole("combobox");
    await fireEvent.input(addCombo, { target: { value: "34.9858, 135.7588" } });
    const coordOption = await within(day1).findByRole("option", {
      name: /Use coordinates \(34\.9858, 135\.7588\)/i,
    });
    await fireEvent.click(coordOption);
    await fireEvent.click(within(day1).getByRole("button", { name: /^Add Entry$/i }));

    await waitFor(() => {
      expect(adapter.vault.createStandaloneEntry).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Arrive at Kyoto Station",
          location: {
            name: "34.9858, 135.7588",
            address: null,
            latitude: 34.9858,
            longitude: 135.7588,
          },
        }),
      );
    });

    const standaloneTile = (await waitFor(() => {
      const el = day1.querySelector('[data-entry-id="e-standalone-loc"]') as HTMLElement | null;
      expect(el).not.toBeNull();
      return el!;
    }));
    expect(within(standaloneTile).getByTestId("entry-location")).toHaveTextContent("34.9858, 135.7588");

    // Edit standalone entry -> clear Location and verify null is persisted
    await fireEvent.click(within(standaloneTile).getByRole("button", { name: /Edit Arrive at Kyoto Station/i }));
    await fireEvent.click(within(standaloneTile).getByRole("button", { name: /^Clear$/i }));
    await fireEvent.click(within(standaloneTile).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(adapter.vault.updateScheduleEntry).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "e-standalone-loc",
          location: null,
        }),
      );
    });
    await waitFor(() => {
      expect(within(standaloneTile).queryByTestId("entry-location")).not.toBeInTheDocument();
    });
  });

  it("chains Travel Legs across Sections, skips unlocated entries, resets per Day, shows routed/estimate/same-spot states, and displays daily travel summaries", async () => {
    const trip = makeTrip({ dayCount: 2, defaultTravelMode: "driving", distanceUnit: "km" });
    const locA: Location = { name: "Kyoto Station", address: null, latitude: 34.9858, longitude: 135.7588 };
    const locB: Location = { name: "Fushimi Inari", address: null, latitude: 34.9671, longitude: 135.7727 };
    const locBSameSpot: Location = { name: "Inari Tea House", address: null, latitude: 34.9672, longitude: 135.7727 };
    const locC: Location = { name: "Arashiyama", address: null, latitude: 35.0094, longitude: 135.6668 };
    const locDay2: Location = { name: "Kinkaku-ji", address: null, latitude: 35.0394, longitude: 135.7292 };

    const cardA = makeCard({ id: "c-a", title: "Kyoto Station", location: locA });
    const cardB = makeCard({ id: "c-b", title: "Fushimi Inari", location: locB });
    const cardC = makeCard({ id: "c-c", title: "Arashiyama", location: locC });
    const cardD2 = makeCard({ id: "c-d2", title: "Kinkaku-ji", location: locDay2 });

    const days = scheduleFixture(trip);
    days[0].sections = [
      {
        id: "sec-all-day",
        dayId: days[0].id,
        name: "All-Day",
        isDefaultAllDay: true,
        sortOrder: 0,
        entries: [
          {
            id: "e-a",
            sectionId: "sec-all-day",
            cardId: cardA.id,
            title: null,
            notes: null,
            sortOrder: 0,
            linkedCard: cardA,
          },
          {
            id: "e-unlocated",
            sectionId: "sec-all-day",
            cardId: null,
            title: "Buy ICOCA card",
            notes: null,
            location: null,
            sortOrder: 1,
            linkedCard: null,
          },
        ],
      },
      {
        id: "sec-morning",
        dayId: days[0].id,
        name: "Morning",
        isDefaultAllDay: false,
        sortOrder: 1,
        entries: [
          {
            id: "e-b",
            sectionId: "sec-morning",
            cardId: cardB.id,
            title: null,
            notes: null,
            sortOrder: 0,
            linkedCard: cardB,
          },
          {
            id: "e-same",
            sectionId: "sec-morning",
            cardId: null,
            title: "Inari Tea House",
            notes: null,
            location: locBSameSpot,
            sortOrder: 1,
            linkedCard: null,
          },
        ],
      },
      {
        id: "sec-afternoon",
        dayId: days[0].id,
        name: "Afternoon",
        isDefaultAllDay: false,
        sortOrder: 2,
        entries: [
          {
            id: "e-c",
            sectionId: "sec-afternoon",
            cardId: cardC.id,
            title: null,
            notes: null,
            sortOrder: 0,
            linkedCard: cardC,
          },
        ],
      },
    ];
    // Day 2 has only one located entry -> 0 legs -> no incoming leg from Day 1, no daily travel summary
    days[1].sections[0].entries = [
      {
        id: "e-day2-first",
        sectionId: days[1].sections[0].id,
        cardId: cardD2.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard: cardD2,
      },
    ];

    const cachedAB: RouteEstimate = {
      originLatE5: quantizeCoordE5(locA.latitude),
      originLngE5: quantizeCoordE5(locA.longitude),
      destLatE5: quantizeCoordE5(locB.latitude),
      destLngE5: quantizeCoordE5(locB.longitude),
      travelMode: "driving",
      distanceMeters: 6200,
      durationSeconds: 840, // 14 min
      source: "cache",
      fetchedAt: "2026-01-01T00:00:00Z",
    };

    const adapter = scenarioApp(
      {
        initialTrips: [trip],
        initialCards: [cardA, cardB, cardC, cardD2],
        scheduleDays: { [trip.id]: days },
      },
      {},
      {},
      {},
      {
        getCachedRoutes: async () => [cachedAB],
        resolveRoute: async (query) => ({
          originLatE5: quantizeCoordE5(query.originLat),
          originLngE5: quantizeCoordE5(query.originLng),
          destLatE5: quantizeCoordE5(query.destLat),
          destLngE5: quantizeCoordE5(query.destLng),
          travelMode: query.travelMode,
          distanceMeters: 10800,
          durationSeconds: null,
          source: "straight_line_fallback",
          fetchedAt: null,
        }),
      },
    );

    const board = await openScheduleTab(adapter);
    const day1 = within(board).getByRole("region", { name: /Day 1/i });
    const day2 = within(board).getByRole("region", { name: /Day 2/i });

    // Unlocated entry has no Travel Leg
    expect(day1.querySelector('[data-travel-leg-for="e-unlocated"]')).not.toBeInTheDocument();
    // First located entry on Day 1 has no Travel Leg
    expect(day1.querySelector('[data-travel-leg-for="e-a"]')).not.toBeInTheDocument();

    // e-b bridges from e-a across All-Day -> Morning, skipping e-unlocated, with routed MapKit time
    const legAB = day1.querySelector('[data-leg-to-entry-id="e-b"]') as HTMLElement;
    expect(legAB).toBeInTheDocument();
    expect(legAB).toHaveAttribute("data-leg-cross-section", "true");
    expect(legAB).toHaveTextContent("14 min · 6.2 km");
    expect(day1.querySelector('[data-travel-leg-for="e-b"]')).toHaveTextContent("From Kyoto Station");

    // e-same is < 50 m from e-b -> Same spot
    const legSame = day1.querySelector('[data-leg-to-entry-id="e-same"]') as HTMLElement;
    expect(legSame).toHaveTextContent("Same spot");

    // e-c has unroutable fallback -> dashed straight-line estimate (~11 km)
    const legC = day1.querySelector('[data-leg-to-entry-id="e-c"]') as HTMLElement;
    expect(legC).toHaveAttribute("data-leg-estimate", "true");
    expect(legC.textContent).toMatch(/~\d+/);

    // Day 1 header shows daily travel summary with estimate flag
    const day1Travel = within(day1).getByTestId("day-travel-summary");
    expect(day1Travel).toHaveAttribute("data-has-estimates", "true");
    expect(day1Travel).toHaveTextContent("14 min");
    expect(day1Travel).toHaveTextContent("+1 est.");

    // Day 2 resets per Day: first entry has no incoming leg and Day 2 header omits travel summary
    expect(day2.querySelector('[data-travel-leg-for="e-day2-first"]')).not.toBeInTheDocument();
    expect(within(day2).queryByTestId("day-travel-summary")).not.toBeInTheDocument();
  });

  it("supports per-leg travel mode override popover, Schedule default travel mode switcher, and reorder recomputation", async () => {
    let activeTrip = makeTrip({ dayCount: 1, defaultTravelMode: "driving", distanceUnit: "km" });
    const locA: Location = { name: "Hotel", address: null, latitude: 35.0, longitude: 135.75 };
    const locB: Location = { name: "Nishiki Market", address: null, latitude: 35.005, longitude: 135.7649 };
    const locC: Location = { name: "Gion", address: null, latitude: 35.0037, longitude: 135.7785 };

    const cardA = makeCard({ id: "c-a", title: "Hotel", location: locA });
    const cardB = makeCard({ id: "c-b", title: "Nishiki Market", location: locB });
    const cardC = makeCard({ id: "c-c", title: "Gion", location: locC });

    let currentDays = scheduleFixture(activeTrip);
    currentDays[0].sections[0].entries = [
      { id: "e-a", sectionId: currentDays[0].sections[0].id, cardId: cardA.id, title: null, notes: null, sortOrder: 0, linkedCard: cardA },
      { id: "e-b", sectionId: currentDays[0].sections[0].id, cardId: cardB.id, title: null, notes: null, sortOrder: 1, linkedCard: cardB },
      { id: "e-c", sectionId: currentDays[0].sections[0].id, cardId: cardC.id, title: null, notes: null, sortOrder: 2, linkedCard: cardC },
    ];

    const routeFor = (
      from: Location,
      to: Location,
      travelMode: "driving" | "transit" | "walking",
      distanceMeters: number,
      durationSeconds: number,
    ): RouteEstimate => ({
      originLatE5: quantizeCoordE5(from.latitude),
      originLngE5: quantizeCoordE5(from.longitude),
      destLatE5: quantizeCoordE5(to.latitude),
      destLngE5: quantizeCoordE5(to.longitude),
      travelMode,
      distanceMeters,
      durationSeconds,
      source: "cache",
      fetchedAt: "2026-01-01T00:00:00Z",
    });

    const cachedRoutes = [
      routeFor(locA, locB, "driving", 1800, 360), // 6 min · 1.8 km
      routeFor(locA, locB, "walking", 1500, 1080), // 18 min · 1.5 km
      routeFor(locA, locB, "transit", 2000, 600), // 10 min · 2.0 km
      routeFor(locB, locC, "driving", 1400, 300), // 5 min · 1.4 km
      routeFor(locB, locC, "transit", 1600, 540), // 9 min · 1.6 km
      routeFor(locA, locC, "transit", 3100, 900), // 15 min · 3.1 km
      routeFor(locC, locB, "walking", 1200, 900), // 15 min · 1.2 km
    ];

    const adapter = scenarioApp(
      {
        initialTrips: [activeTrip],
        initialCards: [cardA, cardB, cardC],
        scheduleDays: { [activeTrip.id]: currentDays },
      },
      {
        updateTrip: async (input) => {
          activeTrip = {
            ...activeTrip,
            defaultTravelMode: input.defaultTravelMode ?? activeTrip.defaultTravelMode,
            distanceUnit: input.distanceUnit ?? activeTrip.distanceUnit,
          };
          return activeTrip;
        },
        updateScheduleEntryTravelMode: async ({ entryId, travelModeOverride }) => {
          currentDays = structuredClone(currentDays);
          const entry = currentDays[0].sections[0].entries.find((e) => e.id === entryId)!;
          entry.travelModeOverride = travelModeOverride;
          return entry;
        },
        moveScheduleEntry: async ({ entryId, targetIndex }) => {
          currentDays = structuredClone(currentDays);
          const entries = currentDays[0].sections[0].entries;
          const fromIdx = entries.findIndex((e) => e.id === entryId);
          const [moved] = entries.splice(fromIdx, 1);
          entries.splice(targetIndex, 0, moved);
          entries.forEach((e, idx) => {
            e.sortOrder = idx;
          });
        },
        getTripScheduleDays: async () => structuredClone(currentDays),
      },
      {},
      {},
      {
        getCachedRoutes: async () => cachedRoutes,
      },
    );

    const board = await openScheduleTab(adapter);
    const day1 = within(board).getByRole("region", { name: /Day 1/i });

    // Initial state: driving default -> 6 min · 1.8 km + 5 min · 1.4 km = 11 min · 3.2 km
    await waitFor(() => {
      expect(day1.querySelector('[data-leg-to-entry-id="e-b"]')).toHaveTextContent("6 min · 1.8 km");
      expect(day1.querySelector('[data-leg-to-entry-id="e-c"]')).toHaveTextContent("5 min · 1.4 km");
      expect(within(day1).getByTestId("day-travel-summary")).toHaveTextContent("11 min · 3.2 km");
    });

    // Click Travel Leg to e-b -> open anchored popover and override to Walking
    const legBTrigger = day1.querySelector('[data-leg-to-entry-id="e-b"]') as HTMLElement;
    await fireEvent.click(legBTrigger);
    const popover = await screen.findByTestId("travel-leg-popover");
    expect(within(popover).queryByRole("button", { name: /Use trip default/i })).not.toBeInTheDocument();

    await fireEvent.click(within(popover).getByRole("button", { name: /^Walking$/i }));
    await waitFor(() => {
      expect(adapter.vault.updateScheduleEntryTravelMode).toHaveBeenCalledWith({
        entryId: "e-b",
        travelModeOverride: "walking",
      });
    });

    await waitFor(() => {
      const updatedLegB = day1.querySelector('[data-leg-to-entry-id="e-b"]') as HTMLElement;
      expect(updatedLegB).toHaveAttribute("data-leg-override", "true");
      expect(updatedLegB).toHaveAttribute("data-leg-mode", "walking");
      expect(updatedLegB).toHaveTextContent("18 min · 1.5 km");
      // Day total updates immediately: 18 + 5 = 23 min, 1.5 + 1.4 = 2.9 km
      expect(within(day1).getByTestId("day-travel-summary")).toHaveTextContent("23 min · 2.9 km");
    });

    // Switch Trip default travel mode in Schedule sub-header to Transit -> non-overridden leg (e-c) updates, overridden leg (e-b) stays Walking
    const modeSwitcher = within(board).getByTestId("schedule-travel-mode-switcher");
    await fireEvent.click(within(modeSwitcher).getByRole("button", { name: /^Transit$/i }));
    await waitFor(() => {
      expect(adapter.vault.updateTrip).toHaveBeenCalledWith(
        expect.objectContaining({ defaultTravelMode: "transit" }),
      );
      expect(day1.querySelector('[data-leg-to-entry-id="e-c"]')).toHaveTextContent("9 min · 1.6 km");
      expect(day1.querySelector('[data-leg-to-entry-id="e-b"]')).toHaveTextContent("18 min · 1.5 km");
      // Day total: 18 + 9 = 27 min, 1.5 + 1.6 = 3.1 km
      expect(within(day1).getByTestId("day-travel-summary")).toHaveTextContent("27 min · 3.1 km");
    });

    // Reorder: move Nishiki Market (e-b) down after Gion (e-c) -> sequence becomes A -> C (transit) -> B (walking)
    const entryBTile = day1.querySelector('[data-entry-id="e-b"]') as HTMLElement;
    await fireEvent.click(within(entryBTile).getByRole("button", { name: /Move entry Nishiki Market down/i }));
    await waitFor(() => {
      expect(day1.querySelector('[data-leg-to-entry-id="e-c"]')).toHaveTextContent("15 min · 3.1 km");
      expect(day1.querySelector('[data-leg-to-entry-id="e-b"]')).toHaveTextContent("15 min · 1.2 km");
      // Day total: 15 + 15 = 30 min, 3.1 + 1.2 = 4.3 km
      expect(within(day1).getByTestId("day-travel-summary")).toHaveTextContent("30 min · 4.3 km");
    });

    // Re-open e-b popover -> Escape dismisses & restores focus; then reopen and click Use trip default
    const legBAfterReorder = day1.querySelector('[data-leg-to-entry-id="e-b"]') as HTMLElement;
    await fireEvent.click(legBAfterReorder);
    expect(await screen.findByTestId("travel-leg-popover")).toBeInTheDocument();
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByTestId("travel-leg-popover")).not.toBeInTheDocument();
      expect(document.activeElement).toBe(legBAfterReorder);
    });

    await fireEvent.click(legBAfterReorder);
    const popover2 = await screen.findByTestId("travel-leg-popover");
    await fireEvent.click(within(popover2).getByRole("button", { name: /Use trip default \(Transit\)/i }));
    await waitFor(() => {
      expect(adapter.vault.updateScheduleEntryTravelMode).toHaveBeenCalledWith({
        entryId: "e-b",
        travelModeOverride: null,
      });
      expect(day1.querySelector('[data-leg-to-entry-id="e-b"]')).not.toHaveAttribute("data-leg-override");
    });
  });
});
