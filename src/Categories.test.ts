import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, type vi } from "vitest";
import {
  CATEGORY_COLORS,
  DEFAULT_CATEGORY_SEEDS,
  getCategoryColorStyle,
} from "./lib/domain/categories";
import type { Card, Group, Trip } from "./lib/domain/types";
import { VaultState } from "./lib/state/VaultState.svelte";
import CanvasTestHost from "./test/CanvasTestHost.svelte";
import type { ScenarioSeed } from "./test/scenarioData";
import { makeDefaultCategories, makeScheduleDays } from "./test/stubServices";
import { createWorkflowScenario } from "./test/workflowScenario";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "trip-1",
    title: "Kyoto",
    startDate: "2026-05-12",
    currency: "CNY", budgetMinor: null, cameraX: 0,
    cameraY: 0,
    cameraZoom: 1,
    cameraInitialized: true,
    dayCount: 3,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function makeCard(overrides: Partial<Card> = {}): Card {
  return {
    id: "card-1",
    tripId: "trip-1",
    groupId: null,
    categoryId: null,
    sortOrder: 0,
    title: "Nishiki Market",
    notes: "Great street food",
    sourceUrl: null,
    imagePath: null,
    imageFit: "fill",
    posX: 100,
    posY: 120,
    width: 240,
    imageHeight: 160,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function makeGroup(overrides: Partial<Group> = {}): Group {
  return {
    id: "group-1",
    tripId: "trip-1",
    parentGroupId: null,
    title: "Gion",
    color: "sky",
    sortOrder: 0,
    posX: 80,
    posY: 80,
    wrapWidth: null,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

async function renderCanvasHost(
  seed: ScenarioSeed = {},
  vaultHandlers: Parameters<typeof createWorkflowScenario>[1] = {},
  desktopHandlers: Parameters<typeof createWorkflowScenario>[2] = {},
) {
  const trip = seed.initialTrips?.[0] ?? makeTrip();
  const categories = seed.initialCategories ?? makeDefaultCategories(trip.id);
  const scenario = createWorkflowScenario(
    {
      initialTrips: [trip],
      initialCategories: categories,
      ...seed,
    },
    vaultHandlers,
    desktopHandlers,
  );
  const vault = new VaultState(scenario.services);
  await vault.load();
  const view = render(CanvasTestHost, { props: { vault } });
  return { vault, services: scenario.services, categories, view };
}

describe("Category palette", () => {
  it("defines all 7 pastel keys with distinct hue-tinted pill, active chip, dot, and swatch classes", () => {
    expect(CATEGORY_COLORS.map((c) => c.key)).toEqual([
      "sky",
      "mint",
      "lavender",
      "peach",
      "rose",
      "lemon",
      "sand",
    ]);

    for (const style of CATEGORY_COLORS) {
      expect(style.label.length).toBeGreaterThan(0);
      expect(style.pillClass).toContain("bg-");
      expect(style.pillClass).toContain("border-");
      expect(style.pillClass).toContain("text-");
      expect(style.activeChipClass).toContain("bg-");
      expect(style.dotClass).toContain("bg-");
      expect(style.swatchClass).toContain("bg-");
      expect(style.swatchCheckClass).toContain("text-");
      if (style.key !== "sand") {
        expect(style.pillClass).not.toMatch(/text-(?:gray|slate|zinc|neutral|stone)-/);
      }
    }

    expect(getCategoryColorStyle("peach").key).toBe("peach");
    expect(getCategoryColorStyle("unknown-color").key).toBe("sky");
    expect(getCategoryColorStyle(null).key).toBe("sky");

    expect(DEFAULT_CATEGORY_SEEDS).toEqual([
      { name: "Places to Go", color: "sky" },
      { name: "Places to Eat", color: "peach" },
      { name: "Places to Stay", color: "lavender" },
    ]);
  });
});

describe("Canvas Card Categories", () => {
  it("renders a clickable Category pill on categorized Cards and lets users reassign or clear it inline", async () => {
    const trip = makeTrip();
    const cats = makeDefaultCategories(trip.id);
    const eatCat = cats.find((c) => c.name === "Places to Eat")!;
    const goCat = cats.find((c) => c.name === "Places to Go")!;
    const card = makeCard({ id: "c1", title: "Nishiki Market", categoryId: eatCat.id });

    const { services } = await renderCanvasHost(
      { initialTrips: [trip], initialCategories: cats, initialCards: [card] },
      {
        updateCardCategory: async ({ cardId, categoryId }) =>
          makeCard({ ...card, id: cardId, categoryId }),
      },
    );

    const cardEl = screen.getByTestId("canvas-card");
    const pillBtn = within(cardEl).getByRole("button", { name: /Category: Places to Eat/i });
    expect(pillBtn).toHaveTextContent("Places to Eat");

    // Click pill -> opens inline picker popover
    await fireEvent.click(pillBtn);
    const picker = screen.getByRole("dialog", { name: /Choose category/i });
    expect(picker).toBeInTheDocument();

    // Reassign to Places to Go
    await fireEvent.click(within(picker).getByRole("button", { name: /^Places to Go$/i }));
    await waitFor(() => {
      expect(services.vault.updateCardCategory).toHaveBeenCalledWith({
        cardId: "c1",
        categoryId: goCat.id,
      });
    });
    expect(screen.queryByRole("dialog", { name: /Choose category/i })).not.toBeInTheDocument();
    expect(
      within(cardEl).getByRole("button", { name: /Category: Places to Go/i }),
    ).toBeInTheDocument();

    // Open picker again and clear to None
    await fireEvent.click(within(cardEl).getByRole("button", { name: /Category: Places to Go/i }));
    const picker2 = screen.getByRole("dialog", { name: /Choose category/i });
    await fireEvent.click(within(picker2).getByRole("button", { name: /^None$/i }));

    await waitFor(() => {
      expect(services.vault.updateCardCategory).toHaveBeenLastCalledWith({
        cardId: "c1",
        categoryId: null,
      });
    });
    expect(within(cardEl).getByRole("button", { name: /\+ Category/i })).toBeInTheDocument();
  });

  it("assigns a Category to an uncategorized Card via + Category trigger and supports Escape dismissal", async () => {
    const trip = makeTrip();
    const cats = makeDefaultCategories(trip.id);
    const stayCat = cats.find((c) => c.name === "Places to Stay")!;
    const card = makeCard({ id: "c1", title: "Hoshinoya Kyoto", categoryId: null });

    const { services } = await renderCanvasHost(
      { initialTrips: [trip], initialCategories: cats, initialCards: [card] },
      {
        updateCardCategory: async ({ cardId, categoryId }) =>
          makeCard({ ...card, id: cardId, categoryId }),
      },
    );

    const cardEl = screen.getByTestId("canvas-card");
    const addCatBtn = within(cardEl).getByRole("button", { name: /\+ Category/i });

    // Open and dismiss via Escape
    await fireEvent.click(addCatBtn);
    expect(screen.getByRole("dialog", { name: /Choose category/i })).toBeInTheDocument();
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: /Choose category/i })).not.toBeInTheDocument();

    // Open and assign Places to Stay
    await fireEvent.click(addCatBtn);
    const picker = screen.getByRole("dialog", { name: /Choose category/i });
    await fireEvent.click(within(picker).getByRole("button", { name: /^Places to Stay$/i }));

    await waitFor(() => {
      expect(services.vault.updateCardCategory).toHaveBeenCalledWith({
        cardId: "c1",
        categoryId: stayCat.id,
      });
    });
    expect(
      within(cardEl).getByRole("button", { name: /Category: Places to Stay/i }),
    ).toBeInTheDocument();
  });

  it("renders the Card Category picker outside overflow-hidden/scaled canvas-world, restores focus on Escape and selection, and isolates Space from Canvas panning", async () => {
    const trip = makeTrip();
    const cats = makeDefaultCategories(trip.id);
    const card = makeCard({ id: "c1", title: "Kiyomizu-dera", categoryId: null });

    await renderCanvasHost(
      { initialTrips: [trip], initialCategories: cats, initialCards: [card] },
      {
        updateCardCategory: async ({ categoryId }) => makeCard({ ...card, categoryId }),
      },
    );

    const surface = screen.getByTestId("canvas-surface");
    const world = screen.getByTestId("canvas-world");
    const addCatBtn = screen.getByRole("button", { name: /\+ Category/i });

    await fireEvent.click(addCatBtn);
    const picker = screen.getByRole("dialog", { name: /Choose category/i });

    // Must escape both canvas-world (transform: scale) and canvas-surface (overflow-hidden) with fixed positioning
    expect(world.contains(picker)).toBe(false);
    expect(surface.contains(picker)).toBe(false);
    expect(picker.className).toContain("fixed");

    // Pressing Space on the dialog container itself must NOT activate Canvas space-pan mode
    picker.focus();
    await fireEvent.keyDown(picker, { key: " ", code: "Space" });
    expect(screen.queryByText(/Panning canvas/i)).not.toBeInTheDocument();
    expect(surface.className).not.toContain("cursor-grab");

    // Closing via Escape must restore focus to the trigger button
    await fireEvent.keyDown(picker, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Choose category/i })).not.toBeInTheDocument();
      expect(document.activeElement).toBe(addCatBtn);
    });

    // Selecting a Category must restore focus to the updated Category pill trigger
    await fireEvent.click(addCatBtn);
    const picker2 = screen.getByRole("dialog", { name: /Choose category/i });
    await fireEvent.click(within(picker2).getByRole("button", { name: /^Places to Go$/i }));
    await waitFor(() => {
      const pillTrigger = screen.getByRole("button", { name: /Category: Places to Go/i });
      expect(document.activeElement).toBe(pillTrigger);
    });
  });

  it("allows setting and clearing a Card's Category inside the inline Card edit form", async () => {
    const trip = makeTrip();
    const cats = makeDefaultCategories(trip.id);
    const eatCat = cats.find((c) => c.name === "Places to Eat")!;
    const card = makeCard({ id: "c1", title: "Ramen Sen-no-Kaze", categoryId: null });

    const { services } = await renderCanvasHost(
      { initialTrips: [trip], initialCategories: cats, initialCards: [card] },
      {
        updateCard: async (input) =>
          makeCard({
            ...card,
            title: input.title,
            notes: input.notes,
            sourceUrl: input.sourceUrl,
            categoryId: input.categoryId === undefined ? card.categoryId : input.categoryId,
          }),
      },
    );

    await fireEvent.click(screen.getByRole("button", { name: /Edit card/i }));
    const categorySelect = screen.getByLabelText(/^Category$/i) as HTMLSelectElement;
    expect(categorySelect.value).toBe("");

    await fireEvent.change(categorySelect, { target: { value: eatCat.id } });
    await fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(services.vault.updateCard).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "c1",
          categoryId: eatCat.id,
        }),
      );
    });
    const cardEl = screen.getByTestId("canvas-card");
    expect(
      within(cardEl).getByRole("button", { name: /Category: Places to Eat/i }),
    ).toBeInTheDocument();
  });

  it("jumps to the Schedule tab and highlights the entry when clicking a Card's scheduled day badge", async () => {
    const trip = makeTrip();
    const card = makeCard({ id: "c1", title: "Fushimi Inari" });
    const days = makeScheduleDays(trip);
    days[0].sections[0].entries = [
      {
        id: "entry-1",
        sectionId: days[0].sections[0].id,
        cardId: card.id,
        title: null,
        notes: null,
        sortOrder: 0,
        linkedCard: card,
      },
    ];

    const { vault } = await renderCanvasHost({
      initialTrips: [trip],
      initialCards: [card],
      scheduleDays: { [trip.id]: days },
    });

    expect(vault.activeTab).toBe("canvas");
    const badge = screen.getByRole("button", { name: /Scheduled: Day 1/i });
    await fireEvent.click(badge);

    expect(vault.activeTab).toBe("schedule");
    expect(vault.highlightedEntryId).toBe("entry-1");
  });
});

describe("Canvas Toolbar Category Filter & Spotlight Mode", () => {
  it("renders All, Trip Category chips with counts, and Uncategorized only when uncategorized Cards exist, spotlight-dimming non-matching Cards without removing grouped Cards", async () => {
    const trip = makeTrip();
    const cats = makeDefaultCategories(trip.id);
    const goCat = cats.find((c) => c.name === "Places to Go")!;
    const eatCat = cats.find((c) => c.name === "Places to Eat")!;
    const group = makeGroup({ id: "g1", title: "Gion" });

    const cGo = makeCard({ id: "c-go", title: "Kiyomizu-dera", categoryId: goCat.id, groupId: "g1" });
    const cEat = makeCard({ id: "c-eat", title: "Gion Kappa", categoryId: eatCat.id, groupId: "g1" });
    const cNone = makeCard({ id: "c-none", title: "Packing Note", categoryId: null });

    await renderCanvasHost({
      initialTrips: [trip],
      initialCategories: cats,
      initialGroups: [group],
      initialCards: [cGo, cEat, cNone],
    });

    const filterGroup = screen.getByRole("group", { name: /Filter by category/i });
    const allChip = within(filterGroup).getByRole("button", { name: /^All/i });
    const goChip = within(filterGroup).getByRole("button", { name: /Places to Go/i });
    const eatChip = within(filterGroup).getByRole("button", { name: /Places to Eat/i });
    const uncatChip = within(filterGroup).getByRole("button", { name: /Uncategorized/i });

    expect(allChip).toHaveAttribute("aria-pressed", "true");
    expect(goChip).toHaveTextContent("1");
    expect(eatChip).toHaveTextContent("1");
    expect(uncatChip).toHaveTextContent("1");

    // Activate "Places to Go" filter -> non-matching Cards dim in place, Group keeps all children rendered
    await fireEvent.click(goChip);
    expect(goChip).toHaveAttribute("aria-pressed", "true");
    expect(allChip).toHaveAttribute("aria-pressed", "false");

    const goCardEl = screen.getByText("Kiyomizu-dera").closest("[data-testid='canvas-card']")!;
    const eatCardEl = screen.getByText("Gion Kappa").closest("[data-testid='canvas-card']")!;
    const noneCardEl = screen.getByText("Packing Note").closest("[data-testid='canvas-card']")!;

    expect(goCardEl).not.toHaveAttribute("data-spotlight-dimmed", "true");
    expect(eatCardEl).toHaveAttribute("data-spotlight-dimmed", "true");
    expect(noneCardEl).toHaveAttribute("data-spotlight-dimmed", "true");

    // Auto-layout Group still contains both Cards (zero collapse/reflow)
    const groupChildren = screen.getByTestId("group-children-g1");
    expect(within(groupChildren).getByText("Kiyomizu-dera")).toBeInTheDocument();
    expect(within(groupChildren).getByText("Gion Kappa")).toBeInTheDocument();

    // Activate Uncategorized filter
    await fireEvent.click(uncatChip);
    expect(uncatChip).toHaveAttribute("aria-pressed", "true");
    expect(noneCardEl).not.toHaveAttribute("data-spotlight-dimmed", "true");
    expect(goCardEl).toHaveAttribute("data-spotlight-dimmed", "true");
    expect(eatCardEl).toHaveAttribute("data-spotlight-dimmed", "true");

    // Clicking the active chip again clears the filter back to All
    await fireEvent.click(uncatChip);
    expect(allChip).toHaveAttribute("aria-pressed", "true");
    expect(goCardEl).not.toHaveAttribute("data-spotlight-dimmed", "true");
    expect(eatCardEl).not.toHaveAttribute("data-spotlight-dimmed", "true");
    expect(noneCardEl).not.toHaveAttribute("data-spotlight-dimmed", "true");
  });

  it("omits the Uncategorized filter chip when every Card has a Category", async () => {
    const trip = makeTrip();
    const cats = makeDefaultCategories(trip.id);
    const goCat = cats.find((c) => c.name === "Places to Go")!;

    await renderCanvasHost({
      initialTrips: [trip],
      initialCategories: cats,
      initialCards: [makeCard({ id: "c1", title: "Arashiyama", categoryId: goCat.id })],
    });

    const filterGroup = screen.getByRole("group", { name: /Filter by category/i });
    expect(within(filterGroup).queryByRole("button", { name: /Uncategorized/i })).not.toBeInTheDocument();
  });
});

describe("CategoryManagerPopover", () => {
  it("supports inline create, rename/recolor, non-destructive delete, inline-edit deferral, and Escape/outside-click dismissal", async () => {
    const trip = makeTrip();
    const cats = makeDefaultCategories(trip.id);
    const eatCat = cats.find((c) => c.name === "Places to Eat")!;
    const card = makeCard({ id: "c1", title: "Ichiran Ramen", categoryId: eatCat.id });

    let triggerExternalChange = () => {};
    const { vault, services } = await renderCanvasHost(
      {
        initialTrips: [trip],
        initialCategories: cats,
        initialCards: [card],
      },
      {
        createCategory: async (input) => ({
          id: "cat-transit",
          tripId: input.tripId,
          name: input.name,
          color: input.color ?? "sky",
          sortOrder: 3,
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        }),
        updateCategory: async (input) => ({
          id: input.id,
          tripId: trip.id,
          name: input.name,
          color: input.color,
          sortOrder: 1,
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        }),
        deleteCategory: async () => undefined,
      },
      {
        onVaultChanged: (handler) => {
          triggerExternalChange = handler;
          return () => {
            triggerExternalChange = () => {};
          };
        },
      },
    );

    // Open Categories manager popover
    const triggerBtn = screen.getByRole("button", { name: /^Categories$/i });
    expect(vault.hasActiveInteraction).toBe(false);
    await fireEvent.click(triggerBtn);

    const dialog = screen.getByRole("dialog", { name: /Manage Categories/i });
    expect(dialog).toBeInTheDocument();
    expect(vault.hasActiveInteraction).toBe(true);

    // 1. Create custom Category "Transit" with mint color
    const newNameInput = within(dialog).getByLabelText(/New category name/i);
    await fireEvent.input(newNameInput, { target: { value: "Transit" } });
    const newColorGroup = within(dialog).getByRole("group", { name: /New category color/i });
    await fireEvent.click(within(newColorGroup).getByRole("button", { name: /Color mint/i }));
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Add$/i }));

    await waitFor(() => {
      expect(services.vault.createCategory).toHaveBeenCalledWith({
        tripId: trip.id,
        name: "Transit",
        color: "mint",
      });
    });
    const filterGroup = screen.getByRole("group", { name: /Filter by category/i });
    expect(within(filterGroup).getByRole("button", { name: /Transit/i })).toBeInTheDocument();

    // 2. Inline rename & recolor "Places to Eat" -> "Dining" (rose)
    await fireEvent.click(within(dialog).getByRole("button", { name: /Edit Places to Eat/i }));
    const editNameInput = within(dialog).getByLabelText(/^Category name$/i);
    await fireEvent.input(editNameInput, { target: { value: "Dining" } });
    const editColorGroup = within(dialog).getByRole("group", { name: /^Category color$/i });
    await fireEvent.click(within(editColorGroup).getByRole("button", { name: /Color rose/i }));
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(services.vault.updateCategory).toHaveBeenCalledWith({
        id: eatCat.id,
        name: "Dining",
        color: "rose",
      });
    });
    // Card pill reflects the renamed Category immediately
    expect(screen.getByRole("button", { name: /Category: Dining/i })).toBeInTheDocument();

    // 3. Non-destructive delete "Dining" -> Card stays on Canvas as uncategorized
    await fireEvent.click(within(dialog).getByRole("button", { name: /Delete Dining/i }));
    await waitFor(() => {
      expect(services.vault.deleteCategory).toHaveBeenCalledWith(eatCat.id);
    });
    expect(screen.getByText("Ichiran Ramen")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Category: Dining/i })).not.toBeInTheDocument();

    // External MCP vault-changed event while popover is open must defer until popover closes
    const listTripsCallsBefore = (services.vault.listTrips as ReturnType<typeof vi.fn>).mock.calls.length;
    triggerExternalChange();
    await Promise.resolve();
    expect(services.vault.listTrips).toHaveBeenCalledTimes(listTripsCallsBefore);

    // 4. Dismiss via Escape clears inline-edit deferral and flushes deferred external reload
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Manage Categories/i })).not.toBeInTheDocument();
    });
    expect(vault.hasActiveInteraction).toBe(false);
    await waitFor(() => {
      expect(services.vault.listTrips).toHaveBeenCalledTimes(listTripsCallsBefore + 1);
    });

    // 5. Re-open and dismiss via outside pointerdown
    await fireEvent.click(triggerBtn);
    expect(screen.getByRole("dialog", { name: /Manage Categories/i })).toBeInTheDocument();
    await fireEvent.pointerDown(screen.getByTestId("canvas-surface"), { button: 0 });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Manage Categories/i })).not.toBeInTheDocument();
    });
    expect(vault.hasActiveInteraction).toBe(false);
  });

  it("displays an inline error when creating a duplicate Category name fails", async () => {
    const trip = makeTrip();
    await renderCanvasHost(
      { initialTrips: [trip] },
      {
        createCategory: async () => {
          throw new Error("A category named 'Places to Go' already exists");
        },
      },
    );

    await fireEvent.click(screen.getByRole("button", { name: /^Categories$/i }));
    const dialog = screen.getByRole("dialog", { name: /Manage Categories/i });
    await fireEvent.input(within(dialog).getByLabelText(/New category name/i), {
      target: { value: "Places to Go" },
    });
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Add$/i }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      /already exists/i,
    );
  });

  it("restores focus inside CategoryManagerPopover when Escape cancels inline editing and isolates Space from Canvas panning", async () => {
    const trip = makeTrip();
    const cats = makeDefaultCategories(trip.id);

    await renderCanvasHost({ initialTrips: [trip], initialCategories: cats });

    const surface = screen.getByTestId("canvas-surface");
    await fireEvent.click(screen.getByRole("button", { name: /^Categories$/i }));
    const dialog = screen.getByRole("dialog", { name: /Manage Categories/i });

    // Pressing Space on the dialog container must NOT activate Canvas space-pan mode
    dialog.focus();
    await fireEvent.keyDown(dialog, { key: " ", code: "Space" });
    expect(surface.className).not.toContain("cursor-grab");

    // Enter inline edit on "Places to Go", then press Escape -> cancels edit and keeps focus inside dialog (not body)
    await fireEvent.click(within(dialog).getByRole("button", { name: /Edit Places to Go/i }));
    const editInput = within(dialog).getByLabelText(/^Category name$/i);
    expect(document.activeElement).toBe(editInput);

    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(within(dialog).queryByLabelText(/^Category name$/i)).not.toBeInTheDocument();
      expect(dialog.contains(document.activeElement)).toBe(true);
    });
  });
});

describe("Canvas focus jump and camera cache", () => {
  it("centers, selects, and clears pendingCanvasFocusCardId for both root and grouped Cards", async () => {
    const trip = makeTrip({ cameraX: 0, cameraY: 0, cameraZoom: 1, cameraInitialized: true });
    const group = makeGroup({ id: "g1", title: "Arashiyama", posX: 1200, posY: 800, wrapWidth: 400 });
    const rootCard = makeCard({ id: "c-root", title: "Fushimi Inari", posX: 900, posY: 600, width: 240 });
    const groupedCard = makeCard({
      id: "c-grouped",
      title: "Bamboo Grove",
      groupId: "g1",
      posX: 0,
      posY: 0,
      width: 240,
    });

    const { vault } = await renderCanvasHost(
      {
        initialTrips: [trip],
        initialGroups: [group],
        initialCards: [rootCard, groupedCard],
      },
      {
        updateTripCamera: async (input) =>
          makeTrip({
            id: input.tripId,
            cameraX: input.cameraX,
            cameraY: input.cameraY,
            cameraZoom: input.cameraZoom,
            cameraInitialized: true,
          }),
      },
    );

    const world = screen.getByTestId("canvas-world");
    expect(world.style.transform).toContain("translate3d(0px, 0px, 0)");

    // Jump to off-screen root Card
    vault.jumpToCanvasCard("c-root");
    await waitFor(() => {
      expect(vault.pendingCanvasFocusCardId).toBeNull();
    });
    expect(screen.getByText("Card selected")).toBeInTheDocument();
    // Surface defaults to 900x600 in jsdom; root card center is (1020, 670) -> pan (-570, -370)
    expect(world.style.transform).toContain("translate3d(-570px, -370px, 0)");

    // Jump to nested Card inside Group g1 (at posX 1200, posY 800, wrapWidth 400 -> fallback center 1400, 920)
    vault.jumpToCanvasCard("c-grouped");
    await waitFor(() => {
      expect(vault.pendingCanvasFocusCardId).toBeNull();
    });
    expect(world.style.transform).toContain("translate3d(-950px, -620px, 0)");

    // Simulate Show on Canvas from Schedule tab: pendingCanvasFocusCardId set BEFORE Canvas mounts
    const remountView = render(CanvasTestHost, { props: { vault } });
    remountView.unmount();
    vault.jumpToCanvasCard("c-root");
    expect(vault.pendingCanvasFocusCardId).toBe("c-root");
    render(CanvasTestHost, { props: { vault } });
    await waitFor(() => {
      expect(vault.pendingCanvasFocusCardId).toBeNull();
    });
  });

  it("preserves Canvas camera position and zoom across unmount and remount (tab switching)", async () => {
    const trip = makeTrip({ cameraX: 0, cameraY: 0, cameraZoom: 1, cameraInitialized: false });
    const card = makeCard({ id: "c1", title: "Ginkaku-ji", posX: 100, posY: 100 });

    const { vault, view } = await renderCanvasHost(
      { initialTrips: [trip], initialCards: [card] },
      {
        updateTripCamera: async (input) =>
          makeTrip({
            id: input.tripId,
            cameraX: input.cameraX,
            cameraY: input.cameraY,
            cameraZoom: input.cameraZoom,
            cameraInitialized: true,
          }),
      },
    );

    const surface = screen.getByTestId("canvas-surface");
    await fireEvent.wheel(surface, { deltaX: 120, deltaY: 80, ctrlKey: false });

    const savedTransform = screen.getByTestId("canvas-world").style.transform;
    const savedZoom = screen.getByTestId("zoom-indicator").textContent;

    // Simulate switching to Schedule tab (unmounts Canvas before debounce settles) and back to Canvas
    view.unmount();
    render(CanvasTestHost, { props: { vault } });

    expect(screen.getByTestId("canvas-world").style.transform).toBe(savedTransform);
    expect(screen.getByTestId("zoom-indicator").textContent).toBe(savedZoom);
  });
});
