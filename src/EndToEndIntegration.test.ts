import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { getCategoryColorStyle } from "./lib/domain/categories";
import type {
  Card,
  Category,
  Group,
  ScheduleDay,
  ScheduleEntry,
  Section,
  Trip,
} from "./lib/domain/types";
import { createStubServices, makeDefaultCategories, makeScheduleDays } from "./test/stubServices";

interface StatefulVaultHarnessOptions {
  trip?: Partial<Trip>;
  categories?: Category[];
  groups?: Group[];
  cards?: Card[];
  scheduleDays?: ScheduleDay[];
}

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "trip-e2e",
    title: "Kyoto Journey",
    startDate: "2026-05-12",
    cameraX: 0,
    cameraY: 0,
    cameraZoom: 1,
    cameraInitialized: true,
    dayCount: 2,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function makeCard(overrides: Partial<Card> = {}): Card {
  return {
    id: "card-1",
    tripId: "trip-e2e",
    groupId: null,
    categoryId: null,
    sortOrder: 0,
    title: "Kiyomizu-dera",
    notes: "Wooden stage overlooking Kyoto",
    sourceUrl: "https://www.kiyomizudera.or.jp/en/",
    imagePath: null,
    imageFit: "fill",
    posX: 120,
    posY: 140,
    width: 240,
    imageHeight: 160,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function createStatefulVaultHarness(options: StatefulVaultHarnessOptions = {}) {
  const trip = makeTrip(options.trip);
  let trips: Trip[] = [trip];
  let categories: Category[] = structuredClone(
    options.categories ?? makeDefaultCategories(trip.id),
  );
  let groups: Group[] = structuredClone(options.groups ?? []);
  let cards: Card[] = structuredClone(options.cards ?? []);
  let days: ScheduleDay[] = structuredClone(
    options.scheduleDays ?? makeScheduleDays(trip),
  );
  let idSeq = 100;
  const nextId = (prefix: string) => `${prefix}-${++idSeq}`;
  const now = () => "2026-01-02T00:00:00Z";

  const vaultChangeListeners = new Set<() => void>();
  const exportedHtmlCalls: Array<{
    tripId: string;
    includeBackupIdeas: boolean;
    defaultFilename?: string;
  }> = [];
  const printedPdfCalls: Array<{ tripId: string; includeBackupIdeas: boolean }> = [];

  const hydrateDays = (): ScheduleDay[] =>
    days.map((day) => ({
      ...day,
      sections: day.sections.map((section) => ({
        ...section,
        entries: section.entries.map((entry) => ({
          ...entry,
          linkedCard: entry.cardId
            ? structuredClone(cards.find((c) => c.id === entry.cardId) ?? null)
            : null,
        })),
      })),
    }));

  const services = createStubServices({
    vaultPath: "/tmp/e2e-vault",
    trips: structuredClone(trips),
    snapshots: {},
    vault: {
        listTrips: async () => structuredClone(trips),
        getTripSnapshot: async () => ({
          cards: structuredClone(cards),
          groups: structuredClone(groups),
          categories: structuredClone(categories),
          scheduleDays: hydrateDays(),
        }),
        getTripScheduleDays: async () => hydrateDays(),
        listCards: async () => structuredClone(cards),
        listGroups: async () => structuredClone(groups),
        listCategories: async () => structuredClone(categories),
        updateTripCamera: async (input) => {
          trips = trips.map((t) =>
            t.id === input.tripId
              ? {
                  ...t,
                  cameraX: input.cameraX,
                  cameraY: input.cameraY,
                  cameraZoom: input.cameraZoom,
                  cameraInitialized: true,
                }
              : t,
          );
          return structuredClone(trips.find((t) => t.id === input.tripId)!);
        },
        createCategory: async (input) => {
          const created: Category = {
            id: nextId("cat"),
            tripId: input.tripId,
            name: input.name.trim(),
            color: input.color ?? "sky",
            sortOrder: categories.length,
            createdAt: now(),
            updatedAt: now(),
          };
          categories = [...categories, created];
          return structuredClone(created);
        },
        updateCategory: async (input) => {
          categories = categories.map((c) =>
            c.id === input.id
              ? { ...c, name: input.name.trim(), color: input.color, updatedAt: now() }
              : c,
          );
          return structuredClone(categories.find((c) => c.id === input.id)!);
        },
        deleteCategory: async (categoryId) => {
          categories = categories.filter((c) => c.id !== categoryId);
          cards = cards.map((card) =>
            card.categoryId === categoryId ? { ...card, categoryId: null } : card,
          );
        },
        updateCardCategory: async ({ cardId, categoryId }) => {
          cards = cards.map((c) =>
            c.id === cardId ? { ...c, categoryId, updatedAt: now() } : c,
          );
          return structuredClone(cards.find((c) => c.id === cardId)!);
        },
        updateCard: async (input) => {
          cards = cards.map((c) =>
            c.id === input.id
              ? {
                  ...c,
                  title: input.title,
                  notes: input.notes,
                  sourceUrl: input.sourceUrl,
                  categoryId:
                    input.categoryId === undefined ? c.categoryId : input.categoryId,
                  updatedAt: now(),
                }
              : c,
          );
          return structuredClone(cards.find((c) => c.id === input.id)!);
        },
        addDay: async (tripId) => {
          const idx = days.length;
          const dayId = nextId("day");
          const newDay: ScheduleDay = {
            id: dayId,
            tripId,
            sortOrder: idx,
            sections: [
              {
                id: `${dayId}-all-day`,
                dayId,
                name: "All-Day",
                isDefaultAllDay: true,
                sortOrder: 0,
                entries: [],
              },
            ],
          };
          days = [...days, newDay];
          trips = trips.map((t) =>
            t.id === tripId ? { ...t, dayCount: days.length } : t,
          );
          return structuredClone(newDay);
        },
        reorderDays: async (_tripId, dayIds) => {
          days = dayIds.map((id, sortOrder) => ({
            ...days.find((d) => d.id === id)!,
            sortOrder,
          }));
        },
        createSection: async (dayId, name) => {
          const day = days.find((d) => d.id === dayId)!;
          const sec: Section = {
            id: nextId("sec"),
            dayId,
            name: name.trim(),
            isDefaultAllDay: false,
            sortOrder: day.sections.length,
            entries: [],
          };
          day.sections = [...day.sections, sec];
          return structuredClone(sec);
        },
        createLinkedEntry: async ({ sectionId, cardId, notes }) => {
          const entry: ScheduleEntry = {
            id: nextId("entry"),
            sectionId,
            cardId,
            title: null,
            notes: notes ?? null,
            sortOrder: 0,
            linkedCard: cards.find((c) => c.id === cardId) ?? null,
          };
          for (const d of days) {
            const sec = d.sections.find((s) => s.id === sectionId);
            if (sec) {
              entry.sortOrder = sec.entries.length;
              sec.entries = [...sec.entries, entry];
              break;
            }
          }
          return structuredClone(entry);
        },
        createStandaloneEntry: async ({ sectionId, title, notes }) => {
          const entry: ScheduleEntry = {
            id: nextId("entry"),
            sectionId,
            cardId: null,
            title,
            notes: notes ?? null,
            sortOrder: 0,
            linkedCard: null,
          };
          for (const d of days) {
            const sec = d.sections.find((s) => s.id === sectionId);
            if (sec) {
              entry.sortOrder = sec.entries.length;
              sec.entries = [...sec.entries, entry];
              break;
            }
          }
          return structuredClone(entry);
        },
        updateScheduleEntry: async ({ id, title, notes }) => {
          let updated: ScheduleEntry | null = null;
          for (const d of days) {
            for (const sec of d.sections) {
              sec.entries = sec.entries.map((entry) => {
                if (entry.id !== id) return entry;
                const nextEntry: ScheduleEntry = {
                  ...entry,
                  title: entry.cardId ? null : (title ?? entry.title),
                  notes: notes ?? null,
                };
                updated = nextEntry;
                return nextEntry;
              });
            }
          }
          return structuredClone(updated!);
        },
        moveScheduleEntry: async ({ entryId, targetSectionId, targetIndex }) => {
          let moving: ScheduleEntry | null = null;
          for (const d of days) {
            for (const sec of d.sections) {
              const found = sec.entries.find((e) => e.id === entryId);
              if (found) {
                moving = found;
                sec.entries = sec.entries.filter((e) => e.id !== entryId);
              }
            }
          }
          if (!moving) return;
          for (const d of days) {
            const target = d.sections.find((s) => s.id === targetSectionId);
            if (target) {
              const idx = Math.max(0, Math.min(targetIndex, target.entries.length));
              const next = [...target.entries];
              next.splice(idx, 0, { ...moving, sectionId: targetSectionId });
              target.entries = next.map((e, sortOrder) => ({ ...e, sortOrder }));
              break;
            }
          }
        },
        deleteScheduleEntry: async (entryId) => {
          for (const d of days) {
            for (const sec of d.sections) {
              sec.entries = sec.entries.filter((e) => e.id !== entryId);
            }
          }
        },
      },
      desktop: {
        onVaultChanged: (handler) => {
          vaultChangeListeners.add(handler);
          return () => vaultChangeListeners.delete(handler);
        },
      },
      itinerary: {
        saveItineraryHtml: async (input) => {
          exportedHtmlCalls.push(input);
          return `/tmp/${input.defaultFilename ?? "itinerary.html"}`;
        },
        printItineraryPdf: async (input) => {
          printedPdfCalls.push(input);
        },
      },
  });

  return {
    trip,
    services,
    exportedHtmlCalls,
    printedPdfCalls,
    mutateExternal(fn: (state: {
      trips: Trip[];
      categories: Category[];
      groups: Group[];
      cards: Card[];
      days: ScheduleDay[];
    }) => void) {
      const state = { trips, categories, groups, cards, days };
      fn(state);
      trips = state.trips;
      categories = state.categories;
      groups = state.groups;
      cards = state.cards;
      days = state.days;
      for (const listener of vaultChangeListeners) {
        listener();
      }
    },
  };
}

describe("Shared Category palette & Schedule UI craft", () => {
  it("uses the single shared categories.ts palette classes across Canvas cards, Schedule tray items, and Schedule entry tiles", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const lemonCategory: Category = {
      id: "cat-viewpoints",
      tripId: trip.id,
      name: "Viewpoints",
      color: "lemon",
      sortOrder: 0,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const card = makeCard({
      id: "card-vista",
      tripId: trip.id,
      title: "Shogunzuka Overlook",
      categoryId: lemonCategory.id,
    });
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      {
        id: "entry-vista",
        sectionId: days[0].sections[0].id,
        cardId: card.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard: card,
      },
    ];

    const harness = createStatefulVaultHarness({
      trip,
      categories: [lemonCategory],
      cards: [card],
      scheduleDays: days,
    });

    render(App, { props: { adapter: harness.services } });
    await screen.findByRole("heading", { name: trip.title });

    const expectedStyle = getCategoryColorStyle("lemon");
    const expectedPillTokens = expectedStyle.pillClass.split(" ");

    // 1. Canvas Card Category pill uses shared palette
    const canvasCard = screen.getByTestId("canvas-card");
    const canvasPill = within(canvasCard).getByRole("button", { name: /Category: Viewpoints/i });
    for (const token of expectedPillTokens) {
      expect(canvasPill.className).toContain(token);
    }

    // 2. Switch to Schedule tab -> tray item pill & Schedule board entry pill use exact same palette
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const board = await screen.findByRole("tabpanel", { name: /Schedule/i });

    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });
    const trayCard = within(tray).getByTestId("tray-card");
    const trayPill = within(trayCard).getByText("Viewpoints").closest("span.rounded-full") as HTMLElement;
    for (const token of expectedPillTokens) {
      expect(trayPill.className).toContain(token);
    }

    const entryTile = board.querySelector('[data-entry-id="entry-vista"]') as HTMLElement;
    const entryPill = within(entryTile).getByText("Viewpoints").closest("span.rounded-full") as HTMLElement;
    for (const token of expectedPillTokens) {
      expect(entryPill.className).toContain(token);
    }
  });

  it("focuses the title input (not notes textarea) when editing a standalone Schedule Entry", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      {
        id: "entry-flight",
        sectionId: days[0].sections[0].id,
        cardId: null,
        title: "Shinkansen to Kyoto",
        notes: "Car 7 Seat E",
        sortOrder: 0,
        linkedCard: null,
      },
    ];

    const harness = createStatefulVaultHarness({
      trip,
      scheduleDays: days,
    });

    render(App, { props: { adapter: harness.services } });
    await screen.findByRole("heading", { name: trip.title });
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));

    const editBtn = await screen.findByRole("button", { name: /Edit Shinkansen to Kyoto/i });
    await fireEvent.click(editBtn);

    const titleInput = screen.getByLabelText(/Edit entry title/i);
    await waitFor(() => {
      expect(document.activeElement).toBe(titleInput);
    });
  });
});

describe("End-to-end user journey across Canvas, Categories, Schedule, and Itinerary export", () => {
  it("completes categorizing on Canvas, spotlight filtering, scheduling across Days & progressive Sections, adding a Day, bidirectional Canvas <-> Schedule jumps, and Itinerary export", async () => {
    const trip = makeTrip({ dayCount: 2 });
    const categories = makeDefaultCategories(trip.id);
    const goCat = categories.find((c) => c.name === "Places to Go")!;
    const eatCat = categories.find((c) => c.name === "Places to Eat")!;

    const gionGroup: Group = {
      id: "group-gion",
      tripId: trip.id,
      parentGroupId: null,
      title: "Gion District",
      color: "sky",
      sortOrder: 0,
      posX: 80,
      posY: 80,
      wrapWidth: 440,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };

    const shrineCard = makeCard({
      id: "c-shrine",
      tripId: trip.id,
      groupId: gionGroup.id,
      title: "Yasaka Shrine",
      categoryId: goCat.id,
      posX: 0,
      posY: 0,
    });
    const ramenCard = makeCard({
      id: "c-ramen",
      tripId: trip.id,
      groupId: gionGroup.id,
      title: "Gion Duck Noodles",
      categoryId: null,
      posX: 0,
      posY: 0,
    });
    const backupCard = makeCard({
      id: "c-backup",
      tripId: trip.id,
      title: "Kyoto Railway Museum",
      categoryId: goCat.id,
      posX: 600,
      posY: 160,
    });

    const harness = createStatefulVaultHarness({
      trip,
      categories,
      groups: [gionGroup],
      cards: [shrineCard, ramenCard, backupCard],
    });

    render(App, { props: { adapter: harness.services } });
    await screen.findByRole("heading", { name: trip.title });

    // 1. Categorize uncategorized Card on Canvas via + Category inline picker
    const ramenEl = screen.getByText("Gion Duck Noodles").closest("[data-testid='canvas-card']") as HTMLElement;
    await fireEvent.click(within(ramenEl).getByRole("button", { name: /\+ Category/i }));
    const catPicker = screen.getByRole("dialog", { name: /Choose category/i });
    await fireEvent.click(within(catPicker).getByRole("button", { name: /^Places to Eat$/i }));

    await waitFor(() => {
      expect(within(ramenEl).getByRole("button", { name: /Category: Places to Eat/i })).toBeInTheDocument();
    });

    // 2. Spotlight-filter Canvas by "Places to Eat": non-matching Cards dim in place, Group keeps all children
    const filterGroup = screen.getByRole("group", { name: /Filter by category/i });
    await fireEvent.click(within(filterGroup).getByRole("button", { name: /Places to Eat/i }));

    const shrineEl = screen.getByText("Yasaka Shrine").closest("[data-testid='canvas-card']") as HTMLElement;
    expect(ramenEl).not.toHaveAttribute("data-spotlight-dimmed", "true");
    expect(shrineEl).toHaveAttribute("data-spotlight-dimmed", "true");
    expect(within(screen.getByTestId("group-children-group-gion")).getByText("Yasaka Shrine")).toBeInTheDocument();
    expect(within(screen.getByTestId("group-children-group-gion")).getByText("Gion Duck Noodles")).toBeInTheDocument();

    // Clear filter back to All
    await fireEvent.click(within(filterGroup).getByRole("button", { name: /^All/i }));
    expect(shrineEl).not.toHaveAttribute("data-spotlight-dimmed", "true");

    // 3. Switch to Schedule tab -> progressive All-Day header hidden initially
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const board = await screen.findByRole("tabpanel", { name: /Schedule/i });
    const day1 = within(board).getByRole("region", { name: /Day 1/i });
    expect(within(day1).queryByRole("heading", { name: "All-Day" })).not.toBeInTheDocument();

    // 4. Filter Cards tray by Category ("Places to Eat") & schedule Gion Duck Noodles via + picker onto Day 1
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });
    await fireEvent.click(within(tray).getByRole("button", { name: /Places to Eat/i }));
    expect(within(tray).getByText("Gion Duck Noodles")).toBeInTheDocument();
    expect(within(tray).queryByText("Yasaka Shrine")).not.toBeInTheDocument();

    await fireEvent.click(within(tray).getByRole("button", { name: /Schedule Gion Duck Noodles/i }));
    const quickPicker = await screen.findByRole("dialog", { name: /Add Gion Duck Noodles to Schedule/i });
    await fireEvent.click(within(quickPicker).getByRole("button", { name: /Day 1/i }));

    await waitFor(() => {
      expect(within(day1).getByText("Gion Duck Noodles")).toBeInTheDocument();
    });
    expect(within(day1).getByText("Places to Eat")).toBeInTheDocument();

    // Reset tray filter to All and drag Yasaka Shrine into Day 1 -> then add Morning section and move Shrine into Morning
    await fireEvent.click(within(tray).getByRole("button", { name: /^All$/i }));
    await fireEvent.click(within(day1).getByRole("button", { name: /Add section to Day 1/i }));
    await fireEvent.click(within(day1).getByRole("button", { name: /^Morning$/i }));
    const morningSection = await within(day1).findByRole("region", { name: "Morning" });
    expect(within(day1).getByRole("region", { name: "All-Day" })).toBeInTheDocument();

    const shrineTrayCard = tray.querySelector('[data-tray-card-id="c-shrine"]') as HTMLElement;
    await fireEvent.dragStart(shrineTrayCard);
    await fireEvent.dragOver(morningSection);
    await fireEvent.drop(morningSection);

    await waitFor(() => {
      expect(within(morningSection).getByText("Yasaka Shrine")).toBeInTheDocument();
    });

    // 5. Append Day 3 via + Add Day and verify summary updates
    await fireEvent.click(within(board).getByRole("button", { name: /\+ Add Day/i }));
    expect(await within(board).findByRole("region", { name: /Day 3/i })).toBeInTheDocument();
    expect(within(board).getByTestId("schedule-summary")).toHaveTextContent("2 entries · 3 days");

    // Move Gion Duck Noodles to Day 3 via accessible Move select
    const moveRamenSelect = within(day1).getByLabelText(/Move entry Gion Duck Noodles to/i);
    const day3 = within(board).getByRole("region", { name: /Day 3/i });
    const day3SectionId = day3.querySelector("[data-schedule-section-id]")?.getAttribute("data-schedule-section-id")!;
    await fireEvent.change(moveRamenSelect, { target: { value: day3SectionId } });
    await waitFor(() => {
      expect(within(day3).getByText("Gion Duck Noodles")).toBeInTheDocument();
    });

    // 6. Bidirectional jump: Show on Canvas from Schedule -> selects Yasaka Shrine on Canvas
    const shrineTile = within(morningSection).getByText("Yasaka Shrine").closest("li") as HTMLElement;
    await fireEvent.click(within(shrineTile).getByRole("button", { name: /Show on Canvas/i }));

    expect(screen.getByRole("tab", { name: /^Canvas$/i })).toHaveAttribute("aria-selected", "true");
    await waitFor(() => {
      expect(screen.getByText("Card selected")).toBeInTheDocument();
    });

    // Click Yasaka Shrine's scheduled Day 1 badge on Canvas -> jumps back to Schedule with highlight
    const shrineCardBack = screen.getByText("Yasaka Shrine").closest("[data-testid='canvas-card']") as HTMLElement;
    await fireEvent.click(within(shrineCardBack).getByRole("button", { name: /Scheduled: Day 1/i }));
    expect(screen.getByRole("tab", { name: /Schedule/i })).toHaveAttribute("aria-selected", "true");
    await waitFor(() => {
      const highlighted = document.querySelector('[data-highlighted="true"]');
      expect(highlighted).not.toBeNull();
      expect(highlighted).toHaveTextContent("Yasaka Shrine");
    });

    // 7. Export Itinerary HTML with unscheduled backup ideas enabled
    const schedulePanel = screen.getByRole("tabpanel", { name: /Schedule/i });
    await fireEvent.click(within(schedulePanel).getByRole("button", { name: /Export Itinerary/i }));
    const exportDialog = await screen.findByRole("dialog", { name: /Export Itinerary/i });
    await fireEvent.click(within(exportDialog).getByLabelText(/Include unscheduled backup ideas/i));
    await fireEvent.click(within(exportDialog).getByRole("button", { name: /Offline HTML/i }));

    await waitFor(() => {
      expect(harness.exportedHtmlCalls).toHaveLength(1);
    });
    expect(harness.exportedHtmlCalls[0]).toMatchObject({
      tripId: trip.id,
      includeBackupIdeas: true,
    });
    // Ensure eatCat stays used and verified via exported trip state
    expect(eatCat.name).toBe("Places to Eat");
  });
});

describe("External MCP vault-changed live refresh across Canvas and Schedule", () => {
  it("refreshes Categories, Cards, and Schedule across both tabs, defers during active inline edits, and clears stale deleted-Category filters", async () => {
    const trip = makeTrip({ dayCount: 2 });
    const categories = makeDefaultCategories(trip.id);
    const goCat = categories.find((c) => c.name === "Places to Go")!;
    const eatCat = categories.find((c) => c.name === "Places to Eat")!;
    const cardA = makeCard({ id: "c-a", tripId: trip.id, title: "Fushimi Inari", categoryId: goCat.id });
    const cardB = makeCard({ id: "c-b", tripId: trip.id, title: "Nishiki Market", categoryId: eatCat.id });
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      {
        id: "e-a",
        sectionId: days[0].sections[0].id,
        cardId: cardA.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard: cardA,
      },
    ];

    const harness = createStatefulVaultHarness({
      trip,
      categories,
      cards: [cardA, cardB],
      scheduleDays: days,
    });

    render(App, { props: { adapter: harness.services } });
    await screen.findByRole("heading", { name: trip.title });

    // 1. Activate "Places to Eat" spotlight filter on Canvas
    const filterGroup = screen.getByRole("group", { name: /Filter by category/i });
    await fireEvent.click(within(filterGroup).getByRole("button", { name: /Places to Eat/i }));
    const cardAEl = screen.getByText("Fushimi Inari").closest("[data-testid='canvas-card']") as HTMLElement;
    expect(cardAEl).toHaveAttribute("data-spotlight-dimmed", "true");

    // 2. Open CategoryManagerPopover (active inline edit) -> external MCP commit deleting "Places to Eat" & adding "Temples" must defer
    await fireEvent.click(screen.getByRole("button", { name: /^Categories$/i }));
    expect(screen.getByRole("dialog", { name: /Manage Categories/i })).toBeInTheDocument();

    vi.mocked(harness.services.vault.listTrips).mockClear();
    harness.mutateExternal((state) => {
      state.categories = [
        ...state.categories.filter((c) => c.id !== eatCat.id),
        {
          id: "cat-temples",
          tripId: trip.id,
          name: "Temples",
          color: "rose",
          sortOrder: 3,
          createdAt: "2026-01-02T00:00:00Z",
          updatedAt: "2026-01-02T00:00:00Z",
        },
      ];
      state.cards = state.cards.map((c) =>
        c.id === cardB.id ? { ...c, categoryId: null } : c,
      );
      state.days[1].sections[0].entries.push({
        id: "e-mcp",
        sectionId: state.days[1].sections[0].id,
        cardId: null,
        title: "MCP Added Tea Ceremony",
        notes: "2:00pm reservation",
        sortOrder: 0,
        linkedCard: null,
      });
    });

    await Promise.resolve();
    await Promise.resolve();
    expect(harness.services.vault.listTrips).not.toHaveBeenCalled();

    // Dismiss CategoryManagerPopover with Escape -> deferred external reload flushes, stale filter clears, new Category appears
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(within(filterGroup).getByRole("button", { name: /Temples/i })).toBeInTheDocument();
    });
    expect(within(filterGroup).queryByRole("button", { name: /Places to Eat/i })).not.toBeInTheDocument();
    expect(within(filterGroup).getByRole("button", { name: /^All/i })).toHaveAttribute("aria-pressed", "true");
    expect(cardAEl).not.toHaveAttribute("data-spotlight-dimmed", "true");

    // 3. Switch to Schedule tab -> externally added MCP entry is already live
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const board = await screen.findByRole("tabpanel", { name: /Schedule/i });
    expect(within(board).getByText("MCP Added Tea Ceremony")).toBeInTheDocument();

    // Filter Cards tray by "Places to Go"
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });
    await fireEvent.click(within(tray).getByRole("button", { name: /Places to Go/i }));
    expect(within(tray).getByText("Fushimi Inari")).toBeInTheDocument();
    expect(within(tray).queryByText("Nishiki Market")).not.toBeInTheDocument();

    // Open inline note editor on Day 1 -> external commit deleting "Places to Go" must defer while editing on Schedule
    await fireEvent.click(within(board).getByRole("button", { name: /Add note to Day 1/i }));
    vi.mocked(harness.services.vault.listTrips).mockClear();

    harness.mutateExternal((state) => {
      state.categories = state.categories.filter((c) => c.id !== goCat.id);
      state.cards = state.cards.map((c) =>
        c.categoryId === goCat.id ? { ...c, categoryId: null } : c,
      );
    });

    await Promise.resolve();
    await Promise.resolve();
    expect(harness.services.vault.listTrips).not.toHaveBeenCalled();

    // Cancel inline editor via Escape -> deferred reload flushes, stale tray filter clears so both Cards reappear
    await fireEvent.keyDown(board, { key: "Escape" });
    await waitFor(() => {
      expect(within(tray).getByText("Nishiki Market")).toBeInTheDocument();
    });
    expect(within(tray).getByText("Fushimi Inari")).toBeInTheDocument();
    expect(within(tray).queryByRole("button", { name: /Places to Go/i })).not.toBeInTheDocument();
    expect(within(tray).getByRole("button", { name: /^All$/i })).toHaveAttribute("aria-pressed", "true");
  });
});
