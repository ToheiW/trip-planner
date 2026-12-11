import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import App from "./App.svelte";
import type { Card, Category, ScheduleDay, Trip } from "./lib/domain/types";
import type { ScenarioSeed } from "./test/scenarioData";
import { scheduleFixture } from "./test/scenarioData";
import { createWorkflowScenario } from "./test/workflowScenario";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "t1",
    title: "Kyoto Spring",
    startDate: "2026-04-10",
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
) {
  const scenario = createWorkflowScenario(seed, vault, desktop);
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
});
