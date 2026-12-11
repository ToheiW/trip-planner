import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { getCategoryColorStyle } from "./lib/domain/categories";
import { quantizeCoordE5 } from "./lib/domain/location";
import type {
  Card,
  Category,
  DeleteCardMode,
  ExportItineraryInput,
  Group,
  Location,
  RouteEstimate,
  ScheduleDay,
  ScheduleEntry,
  Section,
  Trip,
} from "./lib/domain/types";
import {
  createStubServices,
  makeDefaultCategories,
  makeScheduleDays,
  type MapHandlers,
} from "./test/stubServices";

interface StatefulVaultHarnessOptions {
  trip?: Partial<Trip>;
  categories?: Category[];
  groups?: Group[];
  cards?: Card[];
  scheduleDays?: ScheduleDay[];
  maps?: MapHandlers;
}

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "trip-e2e",
    title: "Kyoto Journey",
    startDate: "2026-05-12",
    currency: "CNY", budgetMinor: null, cameraX: 0,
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
  const exportedHtmlCalls: ExportItineraryInput[] = [];
  const printedPdfCalls: ExportItineraryInput[] = [];

  const hydrateDays = (tripId?: string): ScheduleDay[] =>
    days
      .filter((day) => (tripId ? day.tripId === tripId : true))
      .map((day) => ({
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
        createTrip: async (input) => {
          const created = makeTrip({
            id: nextId("trip"),
            title: input.title.trim(),
            startDate: input.startDate,
            dayCount: input.dayCount ?? 3,
            currency: input.currency ?? "CNY",
            budgetMinor: input.budgetMinor ?? null,
            defaultTravelMode: input.defaultTravelMode ?? "driving",
            distanceUnit: input.distanceUnit ?? "km",
          });
          trips = [...trips, created];
          categories = [...categories, ...makeDefaultCategories(created.id)];
          days = [...days, ...makeScheduleDays(created)];
          return structuredClone(created);
        },
        updateTrip: async (input) => {
          trips = trips.map((t) =>
            t.id === input.id
              ? {
                  ...t,
                  title: input.title.trim(),
                  startDate: input.startDate,
                  dayCount: input.dayCount ?? t.dayCount,
                  currency: input.currency ?? t.currency,
                  budgetMinor:
                    input.budgetMinor !== undefined ? input.budgetMinor : t.budgetMinor,
                  defaultTravelMode:
                    input.defaultTravelMode !== undefined
                      ? input.defaultTravelMode
                      : t.defaultTravelMode,
                  distanceUnit:
                    input.distanceUnit !== undefined
                      ? input.distanceUnit
                      : t.distanceUnit,
                  updatedAt: now(),
                }
              : t,
          );
          return structuredClone(trips.find((t) => t.id === input.id)!);
        },
        getTripSnapshot: async (tripId) => ({
          cards: structuredClone(cards.filter((c) => c.tripId === tripId)),
          groups: structuredClone(groups.filter((g) => g.tripId === tripId)),
          categories: structuredClone(categories.filter((c) => c.tripId === tripId)),
          scheduleDays: hydrateDays(tripId),
        }),
        getTripScheduleDays: async (tripId) => hydrateDays(tripId),
        listCards: async (tripId) => structuredClone(cards.filter((c) => c.tripId === tripId)),
        listGroups: async (tripId) => structuredClone(groups.filter((g) => g.tripId === tripId)),
        listCategories: async (tripId) => structuredClone(categories.filter((c) => c.tripId === tripId)),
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
          for (const d of days) {
            for (const sec of d.sections) {
              sec.entries = sec.entries.map((entry) =>
                entry.categoryId === categoryId ? { ...entry, categoryId: null } : entry,
              );
            }
          }
        },
        updateCardCategory: async ({ cardId, categoryId }) => {
          cards = cards.map((c) =>
            c.id === cardId ? { ...c, categoryId, updatedAt: now() } : c,
          );
          return structuredClone(cards.find((c) => c.id === cardId)!);
        },
        updateCardPrice: async ({ cardId, priceMinMinor, priceMaxMinor }) => {
          cards = cards.map((c) =>
            c.id === cardId
              ? { ...c, priceMinMinor, priceMaxMinor, updatedAt: now() }
              : c,
          );
          return structuredClone(cards.find((c) => c.id === cardId)!);
        },
        updateCardLocation: async ({ cardId, location }) => {
          cards = cards.map((c) =>
            c.id === cardId ? { ...c, location, updatedAt: now() } : c,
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
                  priceMinMinor:
                    input.priceMinMinor === undefined ? c.priceMinMinor : input.priceMinMinor,
                  priceMaxMinor:
                    input.priceMaxMinor === undefined ? c.priceMaxMinor : input.priceMaxMinor,
                  location:
                    input.location === undefined ? c.location : input.location,
                  updatedAt: now(),
                }
              : c,
          );
          return structuredClone(cards.find((c) => c.id === input.id)!);
        },
        deleteCard: async (cardId, mode?: DeleteCardMode) => {
          const target = cards.find((c) => c.id === cardId) ?? null;
          if (target) {
            for (const d of days) {
              for (const sec of d.sections) {
                if (mode === "detach_entries") {
                  sec.entries = sec.entries.map((entry) => {
                    if (entry.cardId !== cardId) return entry;
                    const hasOverride =
                      entry.priceMinMinor != null && entry.priceMaxMinor != null;
                    return {
                      ...entry,
                      cardId: null,
                      title: target.title ?? target.sourceUrl ?? "Untitled",
                      categoryId: target.categoryId,
                      priceMinMinor: hasOverride
                        ? entry.priceMinMinor
                        : (target.priceMinMinor ?? null),
                      priceMaxMinor: hasOverride
                        ? entry.priceMaxMinor
                        : (target.priceMaxMinor ?? null),
                      location: target.location ? structuredClone(target.location) : null,
                      linkedCard: null,
                    };
                  });
                } else {
                  sec.entries = sec.entries.filter((entry) => entry.cardId !== cardId);
                }
              }
            }
          }
          cards = cards.filter((c) => c.id !== cardId);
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
        createLinkedEntry: async ({ sectionId, cardId, notes, priceMinMinor, priceMaxMinor }) => {
          const entry: ScheduleEntry = {
            id: nextId("entry"),
            sectionId,
            cardId,
            title: null,
            notes: notes ?? null,
            priceMinMinor: priceMinMinor ?? null,
            priceMaxMinor: priceMaxMinor ?? null,
            categoryId: null,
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
        createStandaloneEntry: async ({
          sectionId,
          title,
          notes,
          priceMinMinor,
          priceMaxMinor,
          categoryId,
          location,
          travelModeOverride,
        }) => {
          const entry: ScheduleEntry = {
            id: nextId("entry"),
            sectionId,
            cardId: null,
            title,
            notes: notes ?? null,
            priceMinMinor: priceMinMinor ?? null,
            priceMaxMinor: priceMaxMinor ?? null,
            categoryId: categoryId ?? null,
            location: location ?? null,
            travelModeOverride: travelModeOverride ?? null,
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
        updateScheduleEntry: async ({
          id,
          title,
          notes,
          priceMinMinor,
          priceMaxMinor,
          categoryId,
          location,
          travelModeOverride,
        }) => {
          let updated: ScheduleEntry | null = null;
          for (const d of days) {
            for (const sec of d.sections) {
              sec.entries = sec.entries.map((entry) => {
                if (entry.id !== id) return entry;
                const nextEntry: ScheduleEntry = {
                  ...entry,
                  title: entry.cardId ? null : (title ?? entry.title),
                  notes: notes ?? null,
                  priceMinMinor:
                    priceMinMinor !== undefined ? priceMinMinor : (entry.priceMinMinor ?? null),
                  priceMaxMinor:
                    priceMaxMinor !== undefined ? priceMaxMinor : (entry.priceMaxMinor ?? null),
                  categoryId: entry.cardId
                    ? null
                    : categoryId !== undefined
                      ? categoryId
                      : (entry.categoryId ?? null),
                  location: entry.cardId
                    ? null
                    : location !== undefined
                      ? location
                      : (entry.location ?? null),
                  travelModeOverride:
                    travelModeOverride !== undefined
                      ? travelModeOverride
                      : (entry.travelModeOverride ?? null),
                };
                updated = nextEntry;
                return nextEntry;
              });
            }
          }
          return structuredClone(updated!);
        },
        updateScheduleEntryTravelMode: async ({ entryId, travelModeOverride }) => {
          let updated: ScheduleEntry | null = null;
          for (const d of days) {
            for (const sec of d.sections) {
              sec.entries = sec.entries.map((entry) => {
                if (entry.id !== entryId) return entry;
                const nextEntry: ScheduleEntry = {
                  ...entry,
                  travelModeOverride,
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
      maps: options.maps,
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

describe("End-to-end multi-day budgeting workflow across Trip settings, Canvas, Schedule, and Itinerary export", () => {
  it("completes the full budgeting journey: Trip creation & currency relabeling, Canvas pricing, multi-day reuse, override & reset, standalone categories, rollups & budget transitions, DetachEntries preservation, and opt-in export", async () => {
    const initialTrip = makeTrip({ id: "trip-initial", title: "Initial Placeholder", dayCount: 1 });
    const harness = createStatefulVaultHarness({
      trip: initialTrip,
    });

    render(App, { props: { adapter: harness.services } });
    await screen.findByRole("heading", { name: "Initial Placeholder" });

    // 1. Create a new 2-day Trip -> defaults to CNY currency with no initial Budget
    await fireEvent.click(screen.getByRole("button", { name: /\+ New Trip/i }));
    const createDialog = screen.getByRole("dialog", { name: /New Trip/i });
    const createCurrency = within(createDialog).getByLabelText(/^Currency$/i) as HTMLSelectElement;
    expect(createCurrency.value).toBe("CNY");

    await fireEvent.input(within(createDialog).getByLabelText(/Trip Title/i), {
      target: { value: "Osaka Food & Stays" },
    });
    await fireEvent.input(within(createDialog).getByLabelText(/Days/i), {
      target: { value: "2" },
    });
    await fireEvent.click(within(createDialog).getByRole("button", { name: /^Create Trip$/i }));
    await screen.findByRole("heading", { name: "Osaka Food & Stays" });

    // Populate 4 unpriced Cards on Canvas for the newly created Trip (one per pricing state)
    let newTripId = "";
    let goCatId = "";
    let eatCatId = "";
    let stayCatId = "";
    harness.mutateExternal((state) => {
      const osaka = state.trips.find((t) => t.title === "Osaka Food & Stays")!;
      newTripId = osaka.id;
      const tripCats = state.categories.filter((c) => c.tripId === newTripId);
      goCatId = tripCats.find((c) => c.name === "Places to Go")!.id;
      eatCatId = tripCats.find((c) => c.name === "Places to Eat")!.id;
      stayCatId = tripCats.find((c) => c.name === "Places to Stay")!.id;
      state.cards.push(
        makeCard({
          id: "card-hotel",
          tripId: newTripId,
          title: "Hotel Namba",
          categoryId: stayCatId,
          posX: 40,
          posY: 40,
        }),
        makeCard({
          id: "card-ramen",
          tripId: newTripId,
          title: "Kuromon Ramen",
          categoryId: eatCatId,
          posX: 320,
          posY: 40,
        }),
        makeCard({
          id: "card-park",
          tripId: newTripId,
          title: "Osaka Castle Park",
          categoryId: goCatId,
          posX: 40,
          posY: 260,
        }),
        makeCard({
          id: "card-stroll",
          tripId: newTripId,
          title: "Dotonbori Stroll",
          categoryId: goCatId,
          posX: 320,
          posY: 260,
        }),
      );
    });

    await screen.findByText("Hotel Namba");

    // 2. Price Cards on Canvas: range (480–650), exact (120), Free (0–0), and leave one unpriced
    const hotelCardEl = screen.getByText("Hotel Namba").closest("[data-testid='canvas-card']") as HTMLElement;
    await fireEvent.click(within(hotelCardEl).getByRole("button", { name: /^\+ Price$/i }));
    let pricePopover = screen.getByRole("dialog", { name: /Edit price/i });
    await fireEvent.input(within(pricePopover).getByLabelText(/^Min$/i), { target: { value: "480" } });
    await fireEvent.input(within(pricePopover).getByLabelText(/^Max/i), { target: { value: "650" } });
    await fireEvent.click(within(pricePopover).getByRole("button", { name: /^Save$/i }));
    expect(await within(hotelCardEl).findByRole("button", { name: /^Price: ¥480 to ¥650$/i })).toHaveTextContent("¥480–¥650");

    const ramenCardEl = screen.getByText("Kuromon Ramen").closest("[data-testid='canvas-card']") as HTMLElement;
    await fireEvent.click(within(ramenCardEl).getByRole("button", { name: /^\+ Price$/i }));
    pricePopover = screen.getByRole("dialog", { name: /Edit price/i });
    await fireEvent.input(within(pricePopover).getByLabelText(/^Min$/i), { target: { value: "120" } });
    await fireEvent.click(within(pricePopover).getByRole("button", { name: /^Save$/i }));
    expect(await within(ramenCardEl).findByRole("button", { name: /^Price: ¥120$/i })).toHaveTextContent("¥120");

    const parkCardEl = screen.getByText("Osaka Castle Park").closest("[data-testid='canvas-card']") as HTMLElement;
    await fireEvent.click(within(parkCardEl).getByRole("button", { name: /^\+ Price$/i }));
    pricePopover = screen.getByRole("dialog", { name: /Edit price/i });
    await fireEvent.click(within(pricePopover).getByRole("button", { name: /^Free$/i }));
    expect(await within(parkCardEl).findByRole("button", { name: /^Price: Free$/i })).toHaveTextContent("Free");

    const strollCardEl = screen.getByText("Dotonbori Stroll").closest("[data-testid='canvas-card']") as HTMLElement;
    expect(within(strollCardEl).queryByRole("button", { name: /^Price:/i })).not.toBeInTheDocument();
    expect(within(strollCardEl).getByRole("button", { name: /^\+ Price$/i })).toBeInTheDocument();

    // 3. Switch currency from CNY -> JPY (relabel-only preservation, zero 100x drift) & set Budget = 1500
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    const editTripDialog = screen.getByRole("dialog", { name: /Edit Trip/i });
    await fireEvent.change(within(editTripDialog).getByLabelText(/^Currency$/i), {
      target: { value: "JPY" },
    });
    expect(
      within(editTripDialog).getByText(
        /Changing currency updates display labels only — existing numbers are not converted\./i,
      ),
    ).toBeInTheDocument();
    await fireEvent.input(within(editTripDialog).getByLabelText(/Budget \(optional\)/i), {
      target: { value: "1500" },
    });
    await fireEvent.click(within(editTripDialog).getByRole("button", { name: /Save Changes/i }));

    // Existing Canvas Card prices relabel from ¥ to JP¥ with identical numbers
    expect(await within(hotelCardEl).findByRole("button", { name: /^Price: JP¥480 to JP¥650$/i })).toHaveTextContent("JP¥480–JP¥650");
    expect(within(ramenCardEl).getByRole("button", { name: /^Price: JP¥120$/i })).toHaveTextContent("JP¥120");
    expect(within(parkCardEl).getByRole("button", { name: /^Price: Free$/i })).toHaveTextContent("Free");

    // 4. Switch to Schedule tab, verify Cards tray prices, subdivide Day 1, and schedule reusable Card across Day 1 & Day 2
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const board = await screen.findByRole("tabpanel", { name: /Schedule/i });
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });
    expect(within(tray.querySelector('[data-tray-card-id="card-hotel"]') as HTMLElement).getByTestId("tray-card-price")).toHaveTextContent("JP¥480–JP¥650");
    expect(within(tray.querySelector('[data-tray-card-id="card-ramen"]') as HTMLElement).getByTestId("tray-card-price")).toHaveTextContent("JP¥120");
    expect(within(tray.querySelector('[data-tray-card-id="card-park"]') as HTMLElement).getByTestId("tray-card-price")).toHaveTextContent("Free");
    expect(within(tray.querySelector('[data-tray-card-id="card-stroll"]') as HTMLElement).queryByTestId("tray-card-price")).not.toBeInTheDocument();

    const day1 = within(board).getByRole("region", { name: /Day 1/i });
    const day2 = within(board).getByRole("region", { name: /Day 2/i });

    // Add Morning section to Day 1 so All-Day & Morning section subtotals are rendered
    await fireEvent.click(within(day1).getByRole("button", { name: /Add section to Day 1/i }));
    await fireEvent.click(within(day1).getByRole("button", { name: /^Morning$/i }));
    const day1AllDay = await within(day1).findByRole("region", { name: "All-Day" });
    const day1Morning = await within(day1).findByRole("region", { name: "Morning" });
    const day2DropZone = day2.querySelector("[data-schedule-section-id]") as HTMLElement;

    const dragCardTo = async (cardId: string, target: HTMLElement) => {
      const trayCard = tray.querySelector(`[data-tray-card-id="${cardId}"]`) as HTMLElement;
      await fireEvent.dragStart(trayCard);
      await fireEvent.dragOver(target);
      await fireEvent.drop(target);
    };

    // Schedule reusable Hotel Namba on both Day 1 (All-Day) and Day 2
    await dragCardTo("card-hotel", day1AllDay);
    await waitFor(() => expect(within(day1AllDay).getByText("Hotel Namba")).toBeInTheDocument());

    await dragCardTo("card-hotel", day2DropZone);
    await waitFor(() => expect(within(day2).getByText("Hotel Namba")).toBeInTheDocument());

    // Schedule Free park + unpriced stroll onto Day 1 Morning, and exact-price ramen onto Day 2
    await dragCardTo("card-park", day1Morning);
    await waitFor(() => expect(within(day1Morning).getByText("Osaka Castle Park")).toBeInTheDocument());

    await dragCardTo("card-stroll", day1Morning);
    await waitFor(() => expect(within(day1Morning).getByText("Dotonbori Stroll")).toBeInTheDocument());

    await dragCardTo("card-ramen", day2DropZone);
    await waitFor(() => expect(within(day2).getByText("Kuromon Ramen")).toBeInTheDocument());

    // Verify initial totals before override:
    // Day 1: All-Day JP¥480–JP¥650, Morning Free · 1 unpriced -> Day 1 JP¥480–JP¥650 · 1 unpriced
    // Day 2: JP¥480–JP¥650 + JP¥120 = JP¥600–JP¥770
    // Overall: JP¥1,080–JP¥1,420 · 1 unpriced vs Budget JP¥1,500 -> within (JP¥80–JP¥420 left)
    const summary = within(board).getByTestId("schedule-summary");
    expect(within(day1AllDay).getByTestId("section-subtotal")).toHaveTextContent("JP¥480–JP¥650");
    expect(within(day1Morning).getByTestId("section-subtotal")).toHaveTextContent("Free");
    expect(within(day1Morning).getByTestId("section-subtotal")).toHaveTextContent("· 1 unpriced");
    expect(within(day1).getByTestId("day-total")).toHaveTextContent("JP¥480–JP¥650");
    expect(within(day1).getByTestId("day-total")).toHaveTextContent("· 1 unpriced");
    expect(within(day2).getByTestId("day-total")).toHaveTextContent("JP¥600–JP¥770");
    expect(within(summary).getByTestId("schedule-total")).toHaveTextContent("JP¥1,080–JP¥1,420");
    expect(within(summary).getByTestId("budget-summary-trigger")).toHaveTextContent("· 1 unpriced");
    expect(within(summary).getByTestId("budget-status-pill")).toHaveAttribute("data-budget-status", "within");
    expect(within(summary).getByTestId("budget-status-pill")).toHaveTextContent("JP¥80–JP¥420 left");

    // 5. Override Day 2's Hotel Namba price to exact 900 -> verify override cue + totals, then reset back to inherit
    const day2HotelTile = within(day2).getByText("Hotel Namba").closest("[data-entry-id]") as HTMLElement;
    await fireEvent.click(within(day2HotelTile).getByTestId("entry-price-pill"));
    await fireEvent.input(within(day2HotelTile).getByLabelText(/Minimum price/i), { target: { value: "900" } });
    await fireEvent.input(within(day2HotelTile).getByLabelText(/Maximum price/i), { target: { value: "" } });
    await fireEvent.click(within(day2HotelTile).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      const overridePill = within(day2HotelTile).getByTestId("entry-price-pill");
      expect(overridePill).toHaveTextContent("JP¥900");
      expect(overridePill).toHaveAttribute("data-price-override", "true");
    });
    expect(within(day2).getByTestId("day-total")).toHaveTextContent("JP¥1,020");
    expect(within(summary).getByTestId("schedule-total")).toHaveTextContent("JP¥1,500–JP¥1,670");
    expect(within(summary).getByTestId("budget-status-pill")).toHaveAttribute("data-budget-status", "straddling");
    expect(within(summary).getByTestId("budget-status-pill")).toHaveTextContent("up to JP¥170 over");

    // Reset Day 2's Hotel Namba back to inherit Card price -> returns to within budget
    await fireEvent.click(within(day2HotelTile).getByTestId("entry-price-pill"));
    await fireEvent.click(within(day2HotelTile).getByRole("button", { name: /Reset to Card price/i }));
    await waitFor(() => {
      const restoredPill = within(day2HotelTile).getByTestId("entry-price-pill");
      expect(restoredPill).toHaveTextContent("JP¥480–JP¥650");
      expect(restoredPill).not.toHaveAttribute("data-price-override");
    });
    expect(within(day2).getByTestId("day-total")).toHaveTextContent("JP¥600–JP¥770");
    expect(within(summary).getByTestId("budget-status-pill")).toHaveAttribute("data-budget-status", "within");

    // 6. Add a categorized standalone Schedule Entry to Day 1 Morning (Places to Go, JP¥80–JP¥100)
    await fireEvent.click(within(day1Morning).getByRole("button", { name: /Add entry to Morning/i }));
    await fireEvent.input(within(day1Morning).getByLabelText(/Entry title/i), {
      target: { value: "Airport Express" },
    });
    await fireEvent.change(within(day1Morning).getByLabelText(/Entry category/i), {
      target: { value: goCatId },
    });
    await fireEvent.input(within(day1Morning).getByLabelText(/Minimum price/i), {
      target: { value: "80" },
    });
    await fireEvent.input(within(day1Morning).getByLabelText(/Maximum price/i), {
      target: { value: "100" },
    });
    await fireEvent.click(within(day1Morning).getByRole("button", { name: /^Add Entry$/i }));

    await waitFor(() => {
      expect(within(day1Morning).getByText("Airport Express")).toBeInTheDocument();
    });
    const standaloneTile = within(day1Morning).getByText("Airport Express").closest("[data-entry-id]") as HTMLElement;
    expect(within(standaloneTile).getByText("Places to Go")).toBeInTheDocument();
    expect(within(standaloneTile).getByTestId("entry-price-pill")).toHaveTextContent("JP¥80–JP¥100");

    // Verify updated Section subtotal, Day 1 total, overall Schedule total, and transition within -> straddling
    expect(within(day1Morning).getByTestId("section-subtotal")).toHaveTextContent("JP¥80–JP¥100");
    expect(within(day1Morning).getByTestId("section-subtotal")).toHaveTextContent("· 1 unpriced");
    expect(within(day1).getByTestId("day-total")).toHaveTextContent("JP¥560–JP¥750");
    expect(within(day1).getByTestId("day-total")).toHaveTextContent("· 1 unpriced");
    expect(within(summary).getByTestId("schedule-total")).toHaveTextContent("JP¥1,160–JP¥1,520");
    expect(within(summary).getByTestId("budget-summary-trigger")).toHaveTextContent("· 1 unpriced");
    expect(within(summary).getByTestId("budget-status-pill")).toHaveAttribute("data-budget-status", "straddling");
    expect(within(summary).getByTestId("budget-status-pill")).toHaveTextContent("up to JP¥20 over");

    // 7. Open Budget & Category Breakdown popover: verify per-Category breakdown and transition straddling -> over
    await fireEvent.click(within(summary).getByTestId("budget-status-pill"));
    const budgetDialog = await screen.findByRole("dialog", {
      name: /Trip Budget and Category Breakdown/i,
    });
    const breakdownList = within(budgetDialog).getByRole("list", {
      name: /Category budget breakdown/i,
    });
    const breakdownItems = within(breakdownList).getAllByRole("listitem");
    expect(breakdownItems).toHaveLength(3);
    expect(breakdownItems[0]).toHaveTextContent("Places to Go");
    expect(breakdownItems[0]).toHaveTextContent("JP¥80–JP¥100");
    expect(breakdownItems[0]).toHaveTextContent("1 unpriced");
    expect(breakdownItems[1]).toHaveTextContent("Places to Eat");
    expect(breakdownItems[1]).toHaveTextContent("JP¥120");
    expect(breakdownItems[2]).toHaveTextContent("Places to Stay");
    expect(breakdownItems[2]).toHaveTextContent("JP¥960–JP¥1,300");

    // Lower Budget from 1500 -> 1000 to verify over-budget state (JP¥160–JP¥520 over)
    await fireEvent.input(within(budgetDialog).getByLabelText(/Trip budget/i), {
      target: { value: "1000" },
    });
    await fireEvent.click(within(budgetDialog).getByRole("button", { name: /^Save$/i }));
    await waitFor(() => {
      const pill = within(summary).getByTestId("budget-status-pill");
      expect(pill).toHaveAttribute("data-budget-status", "over");
      expect(pill).toHaveTextContent("JP¥160–JP¥520 over");
    });
    await fireEvent.keyDown(window, { key: "Escape" });

    // 8. Delete scheduled Card (Kuromon Ramen) with DetachEntries -> verify Price & Category preserved on standalone entry
    await fireEvent.click(screen.getByRole("tab", { name: /^Canvas$/i }));
    const canvasSurface = await screen.findByTestId("canvas-surface");
    await fireEvent.pointerDown(within(canvasSurface).getByText("Kuromon Ramen"), { button: 0 });
    await fireEvent.pointerUp(window);
    await fireEvent.click(screen.getByRole("button", { name: /^Delete$/i }));

    const deleteModal = await screen.findByRole("dialog", { name: /Delete Scheduled Card/i });
    await fireEvent.click(within(deleteModal).getByRole("button", { name: /Keep as Standalone Entries/i }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Delete Scheduled Card/i })).not.toBeInTheDocument();
      expect(within(canvasSurface).queryByText("Kuromon Ramen")).not.toBeInTheDocument();
    });

    // Return to Schedule -> detached Kuromon Ramen keeps Places to Eat & JP¥120, and all totals remain accurate
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const boardAfterDetach = await screen.findByRole("tabpanel", { name: /Schedule/i });
    const day2AfterDetach = within(boardAfterDetach).getByRole("region", { name: /Day 2/i });
    const detachedTile = within(day2AfterDetach).getByText("Kuromon Ramen").closest("[data-entry-id]") as HTMLElement;
    expect(within(detachedTile).getByText("Places to Eat")).toBeInTheDocument();
    expect(within(detachedTile).getByTestId("entry-price-pill")).toHaveTextContent("JP¥120");
    expect(within(detachedTile).queryByRole("button", { name: /Show on Canvas/i })).not.toBeInTheDocument();
    expect(within(day2AfterDetach).getByTestId("day-total")).toHaveTextContent("JP¥600–JP¥770");

    const summaryAfterDetach = within(boardAfterDetach).getByTestId("schedule-summary");
    expect(within(summaryAfterDetach).getByTestId("schedule-total")).toHaveTextContent("JP¥1,160–JP¥1,520");
    expect(within(summaryAfterDetach).getByTestId("budget-status-pill")).toHaveAttribute("data-budget-status", "over");

    // 9. Export Itinerary with default includeBudget (false) and with includeBudget enabled (true)
    await fireEvent.click(within(boardAfterDetach).getByRole("button", { name: /Export Itinerary/i }));
    let exportDialog = await screen.findByRole("dialog", { name: /Export Itinerary/i });
    const defaultBudgetToggle = within(exportDialog).getByLabelText(/Include prices & budget/i) as HTMLInputElement;
    expect(defaultBudgetToggle.checked).toBe(false);
    await fireEvent.click(within(exportDialog).getByRole("button", { name: /Offline HTML/i }));

    await waitFor(() => expect(harness.exportedHtmlCalls).toHaveLength(1));
    expect(harness.exportedHtmlCalls[0]).toMatchObject({
      tripId: newTripId,
      includeBackupIdeas: false,
      includeBudget: false,
    });

    await fireEvent.click(within(boardAfterDetach).getByRole("button", { name: /Export Itinerary/i }));
    exportDialog = await screen.findByRole("dialog", { name: /Export Itinerary/i });
    await fireEvent.click(within(exportDialog).getByLabelText(/Include prices & budget/i));
    await fireEvent.click(within(exportDialog).getByRole("button", { name: /Offline HTML/i }));

    await waitFor(() => expect(harness.exportedHtmlCalls).toHaveLength(2));
    expect(harness.exportedHtmlCalls[1]).toMatchObject({
      tripId: newTripId,
      includeBackupIdeas: false,
      includeBudget: true,
    });
  });
});

describe("End-to-end Locations, Canvas relative distances, and Schedule Travel Legs workflow", () => {
  it("completes Trip travel defaults, MapKit search + auto-title, coordinate paste, Canvas anchor distances + mode/unit switches + Category spotlight, Schedule cross-section Travel Legs + per-leg override + Day reset, and DetachEntries Location preservation", async () => {
    const hotelLoc: Location = {
      name: "Kyoto Granbell Hotel",
      address: "Gion, Higashiyama Ward, Kyoto",
      latitude: 35.0021,
      longitude: 135.7722,
    };
    const ramenLoc: Location = {
      name: "35.0037, 135.7785",
      address: null,
      latitude: 35.0037,
      longitude: 135.7785,
    };
    const stationLoc: Location = {
      name: "34.9858, 135.7588",
      address: null,
      latitude: 34.9858,
      longitude: 135.7588,
    };
    const shrineLoc: Location = {
      name: "34.9671, 135.7727",
      address: null,
      latitude: 34.9671,
      longitude: 135.7727,
    };

    const routeKey = (
      oLat: number,
      oLng: number,
      dLat: number,
      dLng: number,
      mode: string,
    ) =>
      `${quantizeCoordE5(oLat)},${quantizeCoordE5(oLng)}->${quantizeCoordE5(dLat)},${quantizeCoordE5(dLng)}:${mode}`;

    const routeTable = new Map<string, { distanceMeters: number; durationSeconds: number }>([
      // Hotel -> Ramen
      [routeKey(hotelLoc.latitude, hotelLoc.longitude, ramenLoc.latitude, ramenLoc.longitude, "walking"), { distanceMeters: 800, durationSeconds: 600 }], // 10 min · 800 m / 0.5 mi
      [routeKey(hotelLoc.latitude, hotelLoc.longitude, ramenLoc.latitude, ramenLoc.longitude, "driving"), { distanceMeters: 1600, durationSeconds: 300 }], // 5 min · 1.6 km / 1.0 mi
      // Hotel -> Shrine
      [routeKey(hotelLoc.latitude, hotelLoc.longitude, shrineLoc.latitude, shrineLoc.longitude, "walking"), { distanceMeters: 4200, durationSeconds: 3120 }], // 52 min · 4.2 km / 2.6 mi
      [routeKey(hotelLoc.latitude, hotelLoc.longitude, shrineLoc.latitude, shrineLoc.longitude, "driving"), { distanceMeters: 5400, durationSeconds: 900 }], // 15 min · 5.4 km / 3.4 mi
      // Ramen -> Station
      [routeKey(ramenLoc.latitude, ramenLoc.longitude, stationLoc.latitude, stationLoc.longitude, "driving"), { distanceMeters: 3200, durationSeconds: 720 }], // 12 min · 3.2 km
      [routeKey(ramenLoc.latitude, ramenLoc.longitude, stationLoc.latitude, stationLoc.longitude, "walking"), { distanceMeters: 2900, durationSeconds: 2160 }], // 36 min · 2.9 km
    ]);

    const resolveFromTable = (query: {
      originLat: number;
      originLng: number;
      destLat: number;
      destLng: number;
      travelMode: "driving" | "transit" | "walking";
    }): RouteEstimate => {
      const hit = routeTable.get(
        routeKey(query.originLat, query.originLng, query.destLat, query.destLng, query.travelMode),
      );
      return {
        originLatE5: quantizeCoordE5(query.originLat),
        originLngE5: quantizeCoordE5(query.originLng),
        destLatE5: quantizeCoordE5(query.destLat),
        destLngE5: quantizeCoordE5(query.destLng),
        travelMode: query.travelMode,
        distanceMeters: hit?.distanceMeters ?? 2500,
        durationSeconds: hit?.durationSeconds ?? 480,
        source: "mapkit",
        fetchedAt: "2026-01-01T00:00:00Z",
      };
    };

    const harness = createStatefulVaultHarness({
      trip: makeTrip({ id: "trip-placeholder", title: "Placeholder", dayCount: 1 }),
      maps: {
        searchLocations: async (query) =>
          query.toLowerCase().includes("granbell")
            ? [
                {
                  name: hotelLoc.name,
                  address: hotelLoc.address,
                  latitude: hotelLoc.latitude,
                  longitude: hotelLoc.longitude,
                },
              ]
            : [],
        resolveRoute: async (query) => resolveFromTable(query),
        getCachedRoutes: async () => [],
      },
    });

    render(App, { props: { adapter: harness.services } });
    await screen.findByRole("heading", { name: "Placeholder" });

    // 1. Create a 2-day Trip with Walking + Miles (mi) defaults
    await fireEvent.click(screen.getByRole("button", { name: /\+ New Trip/i }));
    const createDialog = screen.getByRole("dialog", { name: /New Trip/i });
    await fireEvent.input(within(createDialog).getByLabelText(/Trip Title/i), {
      target: { value: "Kyoto On Foot" },
    });
    await fireEvent.input(within(createDialog).getByLabelText(/Days/i), {
      target: { value: "2" },
    });
    await fireEvent.change(within(createDialog).getByLabelText(/Default Travel Mode/i), {
      target: { value: "walking" },
    });
    await fireEvent.click(within(createDialog).getByRole("button", { name: /Miles \(mi\)/i }));
    await fireEvent.click(within(createDialog).getByRole("button", { name: /^Create Trip$/i }));
    await screen.findByRole("heading", { name: "Kyoto On Foot" });

    // Seed 3 Cards (one untitled hotel, one ramen, one shrine) onto Canvas
    harness.mutateExternal((state) => {
      const kyoto = state.trips.find((t) => t.title === "Kyoto On Foot")!;
      const tripCats = state.categories.filter((c) => c.tripId === kyoto.id);
      const stayCat = tripCats.find((c) => c.name === "Places to Stay")!;
      const eatCat = tripCats.find((c) => c.name === "Places to Eat")!;
      const goCat = tripCats.find((c) => c.name === "Places to Go")!;
      state.cards.push(
        makeCard({
          id: "c-hotel",
          tripId: kyoto.id,
          title: null,
          notes: "Boutique stay in Gion",
          sourceUrl: null,
          categoryId: stayCat.id,
          location: null,
          posX: 40,
          posY: 40,
        }),
        makeCard({
          id: "c-ramen",
          tripId: kyoto.id,
          title: "Gion Ramen",
          notes: "Late-night broth",
          sourceUrl: null,
          categoryId: eatCat.id,
          location: null,
          posX: 340,
          posY: 40,
        }),
        makeCard({
          id: "c-shrine",
          tripId: kyoto.id,
          title: "Fushimi Inari",
          notes: "Torii gates",
          sourceUrl: null,
          categoryId: goCat.id,
          location: null,
          posX: 640,
          posY: 40,
        }),
      );
    });

    await screen.findByText("Boutique stay in Gion");

    // 2. Attach Location to untitled hotel Card via MapKit search -> auto-fills title
    const hotelCardEl = screen.getByText("Boutique stay in Gion").closest("[data-testid='canvas-card']") as HTMLElement;
    await fireEvent.click(within(hotelCardEl).getByRole("button", { name: /^\+ Location$/i }));
    let locPopover = screen.getByRole("dialog", { name: /Edit location/i });
    await fireEvent.input(within(locPopover).getByRole("combobox"), {
      target: { value: "Granbell" },
    });
    const searchOption = await within(locPopover).findByRole("option", {
      name: /Kyoto Granbell Hotel/i,
    });
    await fireEvent.click(searchOption);
    await waitFor(() => {
      expect(within(hotelCardEl).getByRole("heading", { name: "Kyoto Granbell Hotel" })).toBeInTheDocument();
    });
    await fireEvent.keyDown(locPopover, { key: "Escape" });

    // Attach Location to Gion Ramen & Fushimi Inari via coordinate paste
    const ramenCardEl = screen.getByRole("heading", { name: "Gion Ramen" }).closest("[data-testid='canvas-card']") as HTMLElement;
    await fireEvent.click(within(ramenCardEl).getByRole("button", { name: /^\+ Location$/i }));
    locPopover = screen.getByRole("dialog", { name: /Edit location/i });
    await fireEvent.input(within(locPopover).getByRole("combobox"), {
      target: { value: "35.0037, 135.7785" },
    });
    await fireEvent.click(await within(locPopover).findByRole("option", { name: /Use coordinates \(35\.0037, 135\.7785\)/i }));
    await waitFor(() => {
      expect(within(ramenCardEl).getByRole("button", { name: /Location: 35\.0037, 135\.7785/i })).toBeInTheDocument();
    });
    await fireEvent.keyDown(locPopover, { key: "Escape" });

    const shrineCardEl = screen.getByRole("heading", { name: "Fushimi Inari" }).closest("[data-testid='canvas-card']") as HTMLElement;
    await fireEvent.click(within(shrineCardEl).getByRole("button", { name: /^\+ Location$/i }));
    locPopover = screen.getByRole("dialog", { name: /Edit location/i });
    await fireEvent.input(within(locPopover).getByRole("combobox"), {
      target: { value: "34.9671, 135.7727" },
    });
    await fireEvent.click(await within(locPopover).findByRole("option", { name: /Use coordinates \(34\.9671, 135\.7727\)/i }));
    await waitFor(() => {
      expect(within(shrineCardEl).getByRole("button", { name: /Location: 34\.9671, 135\.7727/i })).toBeInTheDocument();
    });
    await fireEvent.keyDown(locPopover, { key: "Escape" });

    // 3. Filter Canvas by Category "Places to Eat", select dimmed hotel Card as anchor
    const filterGroup = screen.getByRole("group", { name: /Filter by category/i });
    await fireEvent.click(within(filterGroup).getByRole("button", { name: /Places to Eat/i }));
    await fireEvent.pointerDown(hotelCardEl, { button: 0, clientX: 60, clientY: 60 });
    await fireEvent.pointerUp(window, { button: 0, clientX: 60, clientY: 60 });

    expect(screen.getByTestId("canvas-anchor-chip")).toHaveTextContent("From Kyoto Granbell Hotel");
    expect(within(hotelCardEl).getByTestId("card-origin-tag")).toHaveTextContent("Origin");
    await waitFor(() => {
      expect(within(ramenCardEl).getByTestId("card-distance-badge")).toHaveTextContent("10 min · 0.5 mi");
    });

    // Switch Travel Mode in CanvasToolbar to Driving -> distance updates in miles
    const canvasModeGroup = screen.getByRole("group", { name: /Travel mode/i });
    await fireEvent.click(within(canvasModeGroup).getByRole("button", { name: /^Driving$/i }));
    await waitFor(() => {
      expect(within(ramenCardEl).getByTestId("card-distance-badge")).toHaveTextContent("5 min · 1.0 mi");
    });

    // Switch Distance Unit from Miles (mi) -> Kilometers (km) via Edit Trip modal -> immediate reformat
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    const editTripDialog = screen.getByRole("dialog", { name: /Edit Trip/i });
    await fireEvent.click(within(editTripDialog).getByRole("button", { name: /Kilometers \(km\)/i }));
    await fireEvent.click(within(editTripDialog).getByRole("button", { name: /Save Changes/i }));
    await waitFor(() => {
      expect(within(ramenCardEl).getByTestId("card-distance-badge")).toHaveTextContent("5 min · 1.6 km");
    });

    // 4. Switch to Schedule tab, verify tray locations, build cross-section Day 1 + Day 2
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const board = await screen.findByRole("tabpanel", { name: /Schedule/i });
    const tray = within(board).getByRole("complementary", { name: /Cards tray/i });
    expect(within(tray.querySelector('[data-tray-card-id="c-hotel"]') as HTMLElement).getByTestId("tray-card-location")).toHaveTextContent("Kyoto Granbell Hotel");

    const day1 = within(board).getByRole("region", { name: /Day 1/i });
    const day2 = within(board).getByRole("region", { name: /Day 2/i });

    await fireEvent.click(within(day1).getByRole("button", { name: /Add section to Day 1/i }));
    await fireEvent.click(within(day1).getByRole("button", { name: /^Morning$/i }));
    const day1AllDay = await within(day1).findByRole("region", { name: "All-Day" });
    const day1Morning = await within(day1).findByRole("region", { name: "Morning" });
    const day2DropZone = day2.querySelector("[data-schedule-section-id]") as HTMLElement;

    const dragCardTo = async (cardId: string, target: HTMLElement) => {
      const trayCard = tray.querySelector(`[data-tray-card-id="${cardId}"]`) as HTMLElement;
      await fireEvent.dragStart(trayCard);
      await fireEvent.dragOver(target);
      await fireEvent.drop(target);
    };

    await dragCardTo("c-hotel", day1AllDay);
    await waitFor(() => {
      expect(within(day1AllDay).getAllByText("Kyoto Granbell Hotel").length).toBeGreaterThanOrEqual(1);
    });

    await dragCardTo("c-ramen", day1Morning);
    await waitFor(() => expect(within(day1Morning).getByText("Gion Ramen")).toBeInTheDocument());

    // Add a standalone located Schedule Entry to Day 1 Morning
    await fireEvent.click(within(day1Morning).getByRole("button", { name: /Add entry to Morning/i }));
    await fireEvent.input(within(day1Morning).getByLabelText(/^Entry title$/i), {
      target: { value: "Kyoto Station Departure" },
    });
    await fireEvent.input(within(day1Morning).getByPlaceholderText(/Search place or paste lat, lng/i), {
      target: { value: "34.9858, 135.7588" },
    });
    await fireEvent.click(await within(day1Morning).findByRole("option", { name: /Use coordinates \(34\.9858, 135\.7588\)/i }));
    await fireEvent.click(within(day1Morning).getByRole("button", { name: /^Add Entry$/i }));
    await waitFor(() => expect(within(day1Morning).getByText("Kyoto Station Departure")).toBeInTheDocument());

    // Schedule single located Card on Day 2 -> Day 2 resets (0 legs, no daily travel summary)
    await dragCardTo("c-shrine", day2DropZone);
    await waitFor(() => expect(within(day2).getByText("Fushimi Inari")).toBeInTheDocument());

    // Verify Day 1 cross-section Travel Leg + second Travel Leg + Day 1 travel summary
    const ramenEntryId = within(day1Morning).getByText("Gion Ramen").closest("[data-entry-id]")!.getAttribute("data-entry-id")!;
    const stationEntryId = within(day1Morning).getByText("Kyoto Station Departure").closest("[data-entry-id]")!.getAttribute("data-entry-id")!;

    await waitFor(() => {
      const legToRamen = day1.querySelector(`[data-leg-to-entry-id="${ramenEntryId}"]`) as HTMLElement;
      expect(legToRamen).toHaveAttribute("data-leg-cross-section", "true");
      expect(legToRamen).toHaveTextContent("5 min · 1.6 km");
      expect(day1.querySelector(`[data-leg-to-entry-id="${stationEntryId}"]`)).toHaveTextContent("12 min · 3.2 km");
      expect(within(day1).getByTestId("day-travel-summary")).toHaveTextContent("17 min · 4.8 km");
    });
    expect(within(day2).queryByTestId("day-travel-summary")).not.toBeInTheDocument();

    // 5. Override Travel Leg to Gion Ramen from Driving -> Walking
    const legToRamenBtn = day1.querySelector(`[data-leg-to-entry-id="${ramenEntryId}"]`) as HTMLElement;
    await fireEvent.click(legToRamenBtn);
    const legPopover = await screen.findByTestId("travel-leg-popover");
    await fireEvent.click(within(legPopover).getByRole("button", { name: /^Walking$/i }));

    await waitFor(() => {
      const overriddenLeg = day1.querySelector(`[data-leg-to-entry-id="${ramenEntryId}"]`) as HTMLElement;
      expect(overriddenLeg).toHaveAttribute("data-leg-override", "true");
      expect(overriddenLeg).toHaveTextContent("10 min · 800 m");
      // Day 1 total updates: 10 + 12 = 22 min, 0.8 + 3.2 = 4.0 km
      expect(within(day1).getByTestId("day-travel-summary")).toHaveTextContent("22 min · 4.0 km");
    });

    // 6. Switch to Canvas, delete Gion Ramen with DetachEntries -> Location & Travel Leg persist on detached standalone entry
    await fireEvent.click(screen.getByRole("tab", { name: /^Canvas$/i }));
    const canvasSurface = await screen.findByTestId("canvas-surface");
    const ramenHeadingOnCanvas = within(canvasSurface).getByRole("heading", { name: "Gion Ramen" });
    await fireEvent.pointerDown(ramenHeadingOnCanvas.closest("[data-testid='canvas-card']") as HTMLElement, { button: 0 });
    await fireEvent.pointerUp(window);
    await fireEvent.click(screen.getByRole("button", { name: /^Delete$/i }));

    const deleteModal = await screen.findByRole("dialog", { name: /Delete Scheduled Card/i });
    await fireEvent.click(within(deleteModal).getByRole("button", { name: /Keep as Standalone Entries/i }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Delete Scheduled Card/i })).not.toBeInTheDocument();
      expect(within(canvasSurface).queryByRole("heading", { name: "Gion Ramen" })).not.toBeInTheDocument();
    });

    // Return to Schedule -> detached Gion Ramen retains its Location, Travel Leg, and Day 1 summary
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const boardAfterDetach = await screen.findByRole("tabpanel", { name: /Schedule/i });
    const day1AfterDetach = within(boardAfterDetach).getByRole("region", { name: /Day 1/i });
    const detachedRamenTile = day1AfterDetach.querySelector(`[data-entry-id="${ramenEntryId}"]`) as HTMLElement;
    expect(within(detachedRamenTile).getByTestId("entry-location")).toHaveTextContent("35.0037, 135.7785");
    expect(within(detachedRamenTile).queryByRole("button", { name: /Show on Canvas/i })).not.toBeInTheDocument();
    await waitFor(() => {
      expect(day1AfterDetach.querySelector(`[data-leg-to-entry-id="${ramenEntryId}"]`)).toHaveTextContent("10 min · 800 m");
      expect(day1AfterDetach.querySelector(`[data-leg-to-entry-id="${stationEntryId}"]`)).toHaveTextContent("12 min · 3.2 km");
      expect(within(day1AfterDetach).getByTestId("day-travel-summary")).toHaveTextContent("22 min · 4.0 km");
    });
  });
});

describe("End-to-end Native Map Tab workflow across Canvas, Schedule, Modal Hide/Restore, and Live Vault Sync", () => {
  it("completes Canvas -> Show on Map -> inline Add to Day -> Day N numbered stops & solid/dashed routes -> focus Travel Leg -> Jump to Schedule -> Jump to Canvas -> modal hide/restore -> external vault-changed sync", async () => {
    const tripId = "trip-e2e";
    const categories = makeDefaultCategories(tripId);
    const hotel = makeCard({
      id: "c-hotel",
      title: "Park Hyatt Kyoto",
      categoryId: categories[2].id,
      notes: "Check-in at 3pm",
      posX: 80,
      posY: 100,
      location: {
        name: "Park Hyatt Kyoto",
        address: "360 Kodaiji Masuyacho, Higashiyama",
        latitude: 34.998,
        longitude: 135.781,
      },
    });
    const ramen = makeCard({
      id: "c-ramen",
      title: "Gion Ramen",
      categoryId: categories[1].id,
      notes: "Best yuzu shio broth",
      posX: 380,
      posY: 100,
      location: {
        name: "Gion Ramen",
        address: "Gion, Kyoto",
        latitude: 35.0037,
        longitude: 135.7756,
      },
    });
    const baseTrip = makeTrip({
      id: tripId,
      dayCount: 2,
      defaultTravelMode: "driving",
      distanceUnit: "km",
    });
    const initialDays = makeScheduleDays(baseTrip);
    initialDays[0].sections[0].entries = [
      {
        id: "e-hotel-1",
        sectionId: initialDays[0].sections[0].id,
        cardId: hotel.id,
        title: null,
        notes: "Drop bags",
        sortOrder: 0,
        linkedCard: hotel,
      },
      {
        id: "e-station-1",
        sectionId: initialDays[0].sections[0].id,
        cardId: null,
        title: "Kyoto Station",
        notes: "Shinkansen arrival",
        categoryId: null,
        travelModeOverride: "transit",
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

    const cachedEstimates: RouteEstimate[] = [
      {
        originLatE5: quantizeCoordE5(34.998),
        originLngE5: quantizeCoordE5(135.781),
        destLatE5: quantizeCoordE5(34.9858),
        destLngE5: quantizeCoordE5(135.7588),
        travelMode: "transit",
        distanceMeters: 2800,
        durationSeconds: 900,
        source: "cache",
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: null,
      },
      {
        originLatE5: quantizeCoordE5(34.9858),
        originLngE5: quantizeCoordE5(135.7588),
        destLatE5: quantizeCoordE5(35.0037),
        destLngE5: quantizeCoordE5(135.7756),
        travelMode: "driving",
        distanceMeters: 3100,
        durationSeconds: 600,
        source: "cache",
        fetchedAt: "2026-01-01T00:00:00Z",
        polyline: [
          [34.9858, 135.7588],
          [34.995, 135.768],
          [35.0037, 135.7756],
        ],
      },
    ];

    const harness = createStatefulVaultHarness({
      trip: baseTrip,
      categories,
      cards: [hotel, ramen],
      scheduleDays: initialDays,
      maps: {
        getCachedRoutes: async () => cachedEstimates,
      },
    });

    render(App, { props: { adapter: harness.services } });
    await screen.findByRole("heading", { name: "Kyoto Journey" });

    // 1. Canvas -> Show on Map for unscheduled Card (Gion Ramen)
    const ramenLocBtn = await screen.findByRole("button", { name: /Location: Gion Ramen/i });
    await fireEvent.click(ramenLocBtn);
    const locPopover = await screen.findByRole("dialog", { name: /Edit location/i });
    await fireEvent.click(within(locPopover).getByRole("button", { name: /Show on Map/i }));

    expect(screen.getByRole("tab", { name: /^Map$/i })).toHaveAttribute("aria-selected", "true");
    const panel = await screen.findByRole("complementary", { name: /Map locations panel/i });
    const inspector = await within(panel).findByTestId("map-inspector");
    expect(within(inspector).getByRole("heading", { name: "Gion Ramen" })).toBeInTheDocument();
    expect(within(inspector).getByTestId("map-inspector-schedule")).toHaveTextContent("Unscheduled");

    // 2. Inline Add to Day… -> schedule Gion Ramen onto Day 1 · All-Day
    await fireEvent.click(within(inspector).getByRole("button", { name: /Add to Day/i }));
    const picker = within(inspector).getByTestId("map-inspector-add-to-day-picker");
    expect(panel.contains(picker)).toBe(true);
    await fireEvent.click(within(picker).getByRole("button", { name: /Add to Day 1 · All-Day/i }));

    await waitFor(() => {
      expect(within(panel).getByTestId("map-inspector-schedule")).toHaveTextContent("Day 1 · All-Day");
      expect(within(panel).getByRole("button", { name: /^Jump to Schedule$/i })).toBeInTheDocument();
    });

    // Exit Inspector back to list, then switch to Day 1
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(within(panel).queryByTestId("map-inspector")).not.toBeInTheDocument();
    });

    const scopeGroup = screen.getByRole("group", { name: /Filter by scope or day/i });
    await fireEvent.click(within(scopeGroup).getByRole("button", { name: /^Day 1$/i }));

    // 3. Verify Day 1 numbered stops (1, 2, 3), travel summary, and dashed Transit vs solid cached Driving routes
    const stopRows = within(panel).getAllByTestId("map-day-stop-row");
    expect(stopRows.map((el) => el.getAttribute("data-stop-number"))).toEqual(["1", "2", "3"]);
    await waitFor(() => {
      expect(screen.getByTestId("map-panel-summary")).toHaveTextContent("3 stops · 25 min · 5.9 km");
    });

    const polylines = screen.getAllByTestId("stub-map-polyline");
    expect(polylines).toHaveLength(2);
    expect(polylines[0]).toHaveAttribute("data-polyline-style", "dashed");
    expect(polylines[1]).toHaveAttribute("data-polyline-style", "solid");

    // 4. Focus the Driving Travel Leg (stop 2 -> 3) and verify highlight/dim + camera fit
    vi.mocked(harness.services.maps!.fitNativeMap!).mockClear();
    const legButtons = within(panel).getAllByTestId("map-travel-leg");
    await fireEvent.click(legButtons[1]);
    expect(screen.getAllByTestId("stub-map-polyline")[0]).toHaveAttribute("data-polyline-dimmed", "true");
    expect(screen.getAllByTestId("stub-map-polyline")[1]).toHaveAttribute("data-polyline-highlighted", "true");
    expect(harness.services.maps?.fitNativeMap).toHaveBeenCalledTimes(1);

    // 5. Inspect Gion Ramen -> Jump to Schedule -> highlights scheduled entry on Schedule tab
    await fireEvent.click(within(panel).getAllByTestId("map-day-stop-row")[2]);
    const ramenDayInspector = await within(panel).findByTestId("map-inspector");
    await fireEvent.click(within(ramenDayInspector).getByRole("button", { name: /^Jump to Schedule$/i }));

    expect(screen.getByRole("tab", { name: /Schedule/i })).toHaveAttribute("aria-selected", "true");
    await waitFor(() => {
      const highlighted = document.querySelector<HTMLElement>('[data-highlighted="true"]');
      expect(highlighted).not.toBeNull();
      expect(highlighted).toHaveTextContent("Gion Ramen");
    });

    // 6. Schedule -> Show Park Hyatt Kyoto on Map -> Jump to Canvas -> selects Card on Canvas
    const showHotelOnMapBtn = await screen.findByRole("button", { name: /Show Park Hyatt Kyoto on Map/i });
    await fireEvent.click(showHotelOnMapBtn);
    expect(screen.getByRole("tab", { name: /^Map$/i })).toHaveAttribute("aria-selected", "true");
    const hotelInspector = await screen.findByTestId("map-inspector");
    expect(within(hotelInspector).getByRole("heading", { name: "Park Hyatt Kyoto" })).toBeInTheDocument();

    await fireEvent.click(within(hotelInspector).getByRole("button", { name: /^Jump to Canvas$/i }));
    expect(screen.getByRole("tab", { name: /^Canvas$/i })).toHaveAttribute("aria-selected", "true");
    await waitFor(() => {
      const cardEl = document.querySelector<HTMLElement>('[data-card-id="c-hotel"]');
      expect(cardEl).not.toBeNull();
      expect(cardEl?.className).toContain("ring-2");
    });

    // 7. Return to Map via Cmd+3 -> open/close Edit Trip modal verifying native map hide/restore
    await fireEvent.keyDown(window, { key: "3", metaKey: true });
    expect(screen.getByRole("tab", { name: /^Map$/i })).toHaveAttribute("aria-selected", "true");
    expect(await screen.findByTestId("map-inspector")).toBeInTheDocument();

    vi.mocked(harness.services.maps!.hideNativeMap!).mockClear();
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    await waitFor(() => {
      expect(harness.services.maps?.hideNativeMap).toHaveBeenCalled();
    });
    expect(screen.queryByTestId("map-stub-surface")).not.toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: /^Cancel$/i }));
    expect(await screen.findByTestId("map-stub-surface")).toBeInTheDocument();
    expect(harness.services.maps?.syncNativeMap).toHaveBeenLastCalledWith(
      expect.objectContaining({ visible: true }),
    );

    // 8. External vault-changed update while inspecting Park Hyatt Kyoto ->
    //    preserves Inspector with updated details without triggering unwanted auto-fit
    vi.mocked(harness.services.maps!.fitNativeMap!).mockClear();
    harness.mutateExternal((state) => {
      state.cards = state.cards.map((c) =>
        c.id === "c-hotel"
          ? { ...c, title: "Park Hyatt Kyoto (Suite Confirmed)", notes: "Late checkout granted" }
          : c,
      );
    });

    await waitFor(() => {
      const refreshedInspector = screen.getByTestId("map-inspector");
      expect(within(refreshedInspector).getByRole("heading", { name: "Park Hyatt Kyoto (Suite Confirmed)" })).toBeInTheDocument();
      expect(within(refreshedInspector).getByTestId("map-inspector-notes")).toHaveTextContent("Late checkout granted");
    });
    expect(harness.services.maps?.fitNativeMap).not.toHaveBeenCalled();

    // 9. External vault-changed clears Location of the inspected Card ->
    //    cleanly returns to List mode without triggering unwanted auto-fit
    harness.mutateExternal((state) => {
      state.cards = state.cards.map((c) =>
        c.id === "c-hotel" ? { ...c, location: null } : c,
      );
    });

    await waitFor(() => {
      expect(screen.queryByTestId("map-inspector")).not.toBeInTheDocument();
      const remainingStops = screen.getAllByTestId("map-day-stop-row");
      expect(remainingStops.map((el) => el.getAttribute("data-stop-number"))).toEqual(["1", "2"]);
    });
    expect(harness.services.maps?.fitNativeMap).not.toHaveBeenCalled();
  });
});
