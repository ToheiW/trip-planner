import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { Card, ScheduleDay, Trip } from "./lib/domain/types";
import type { ScenarioSeed } from "./test/scenarioData";
import { scheduleFixture } from "./test/scenarioData";
import { createWorkflowScenario } from "./test/workflowScenario";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "t1", title: "Siquijor Island", startDate: "2026-06-12",
    currency: "CNY", budgetMinor: null, cameraX: 0, cameraY: 0, cameraZoom: 1, cameraInitialized: false,
    dayCount: 3, createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z", ...overrides,
  };
}

function makeCard(overrides: Partial<Card> = {}): Card {
  return {
    id: "c1", tripId: "t1", groupId: null, categoryId: null, sortOrder: 0,
    title: "Coco Grove", notes: "Beachfront cottages", sourceUrl: null,
    imagePath: null, imageFit: "fill", posX: 80, posY: 100,
    width: 240, imageHeight: 160, createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z", ...overrides,
  };
}

function appScenario(
  seed: ScenarioSeed = {},
  vault: Parameters<typeof createWorkflowScenario>[1] = {},
  desktop: Parameters<typeof createWorkflowScenario>[2] = {},
) {
  const scenario = createWorkflowScenario(seed, vault, desktop);
  return Object.assign(scenario.services, { test: scenario });
}

function linkedDays(trip: Trip, card: Card, dayIndex = 0): ScheduleDay[] {
  const days = scheduleFixture(trip);
  days[dayIndex].sections[0].entries = [{
    id: "entry-1", sectionId: days[dayIndex].sections[0].id, cardId: card.id,
    title: null, notes: "Check-in 2pm", sortOrder: 0, linkedCard: card,
  }];
  return days;
}

describe("Trip Planner App Shell", () => {
  it("loads existing Trips and the active Trip from fixed responses", async () => {
    const adapter = appScenario({
      vaultPath: "/Users/alice/TripVault",
      initialTrips: [makeTrip(), makeTrip({ id: "t2", title: "Kyoto Autumn", startDate: null })],
    });
    render(App, { props: { adapter } });
    expect(await screen.findByRole("heading", { name: "Siquijor Island" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Kyoto Autumn/i })).toBeInTheDocument();
    expect(screen.getByText(/\/Users\/alice\/TripVault/)).toBeInTheDocument();
  });

  it("shows the empty Vault state", async () => {
    render(App, { props: { adapter: appScenario() } });
    expect(await screen.findByText(/No Trips yet/i)).toBeInTheDocument();
  });

  it("creates a three-day Trip from one focused response and can switch back", async () => {
    const created = makeTrip({ id: "created", title: "Palawan Adventure", startDate: "2026-08-10" });
    const adapter = appScenario({ initialTrips: [makeTrip({ title: "Existing Trip" })] }, {
      createTrip: async () => created,
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Existing Trip" });
    await fireEvent.click(screen.getByRole("button", { name: /\+ New Trip/i }));
    expect((screen.getByLabelText(/Days/i) as HTMLInputElement).value).toBe("3");
    await fireEvent.input(screen.getByLabelText(/Trip Title/i), { target: { value: created.title } });
    await fireEvent.input(screen.getByLabelText(/Start Date/i), { target: { value: created.startDate } });
    await fireEvent.click(screen.getByRole("button", { name: /^Create Trip$/i }));
    expect(await screen.findByRole("heading", { name: created.title })).toBeInTheDocument();
    expect(adapter.vault.createTrip).toHaveBeenCalledWith({
      title: created.title, startDate: created.startDate, dayCount: 3, currency: "CNY", budgetMinor: null,
      defaultTravelMode: "driving", distanceUnit: "km",
    });
    await fireEvent.click(screen.getByRole("button", { name: /Existing Trip/i }));
    expect(screen.getByRole("heading", { name: "Existing Trip" })).toBeInTheDocument();
  });

  it("edits Trip metadata using the returned Trip and Schedule response", async () => {
    const original = makeTrip({ title: "Draft Trip", startDate: null });
    const updated = makeTrip({ title: "Confirmed Bohol", startDate: "2026-09-01", dayCount: 5 });
    const adapter = appScenario({ initialTrips: [original] }, {
      updateTrip: async () => updated,
      getTripScheduleDays: async () => scheduleFixture(updated),
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: original.title });
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    await fireEvent.input(screen.getByLabelText(/Trip Title/i), { target: { value: updated.title } });
    await fireEvent.input(screen.getByLabelText(/Start Date/i), { target: { value: updated.startDate } });
    await fireEvent.input(screen.getByLabelText(/Days/i), { target: { value: "5" } });
    await fireEvent.click(screen.getByRole("button", { name: /Save Changes/i }));
    expect(await screen.findByRole("heading", { name: updated.title })).toBeInTheDocument();
    expect(adapter.vault.updateTrip).toHaveBeenCalledWith(expect.objectContaining({ dayCount: 5 }));
  });

  it("requires confirmation before deleting the active Trip", async () => {
    const adapter = appScenario({
      initialTrips: [makeTrip({ title: "Trip One" }), makeTrip({ id: "t2", title: "Trip Two" })],
    }, { deleteTrip: async () => undefined });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Trip One" });
    await fireEvent.click(screen.getByRole("button", { name: /Delete Trip/i }));
    expect(screen.getByRole("dialog")).toHaveTextContent(/permanently remove/i);
    await fireEvent.click(screen.getByRole("button", { name: /Confirm Delete/i }));
    expect(await screen.findByRole("heading", { name: "Trip Two" })).toBeInTheDocument();
    expect(adapter.vault.deleteTrip).toHaveBeenCalledWith("t1");
  });

  it("renders peer Canvas and Schedule tabs in the Trip header, removes the legacy drawer, and supports keyboard switching", async () => {
    const trip = makeTrip({ title: "Dated Trip" });
    const card = makeCard({ title: "Cambugahay Falls" });
    const days = linkedDays(trip, card, 0);
    const adapter = appScenario({
      initialTrips: [
        trip,
        makeTrip({ id: "t2", title: "Flexible Trip", startDate: null, dayCount: 2 }),
      ],
      initialCards: [card],
      scheduleDays: { t1: days },
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Dated Trip" });

    const tablist = screen.getByRole("tablist", { name: /Trip workspace views/i });
    const canvasTab = within(tablist).getByRole("tab", { name: /^Canvas$/i });
    const scheduleTab = within(tablist).getByRole("tab", { name: /Schedule/i });
    const mapTab = within(tablist).getByRole("tab", { name: /^Map$/i });

    expect(canvasTab).toHaveAttribute("aria-selected", "true");
    expect(scheduleTab).toHaveAttribute("aria-selected", "false");
    expect(mapTab).toHaveAttribute("aria-selected", "false");
    expect(scheduleTab).toHaveTextContent("1");
    expect(screen.queryByRole("complementary", { name: "Schedule" })).not.toBeInTheDocument();

    // Switch via ArrowRight on tablist
    canvasTab.focus();
    await fireEvent.keyDown(canvasTab, { key: "ArrowRight" });
    expect(scheduleTab).toHaveAttribute("aria-selected", "true");
    expect(await screen.findByRole("region", { name: /Day 1 · Fri Jun 12/i })).toBeInTheDocument();
    expect(screen.queryByTestId("canvas-surface")).not.toBeInTheDocument();
    expect(screen.queryByRole("complementary", { name: "Schedule" })).not.toBeInTheDocument();

    // Switching to flexible trip formats Day 1 without date suffix
    await fireEvent.click(screen.getByRole("button", { name: /Flexible Trip/i }));
    expect(await screen.findByRole("region", { name: /^Day 1$/i })).toBeInTheDocument();

    // Cmd+. cycles Schedule -> Map -> Canvas -> Schedule
    await fireEvent.keyDown(window, { key: ".", metaKey: true });
    expect(mapTab).toHaveAttribute("aria-selected", "true");

    await fireEvent.keyDown(window, { key: ".", metaKey: true });
    expect(canvasTab).toHaveAttribute("aria-selected", "true");
    expect(await screen.findByTestId("canvas-surface")).toBeInTheDocument();

    await fireEvent.keyDown(window, { key: ".", ctrlKey: true });
    expect(scheduleTab).toHaveAttribute("aria-selected", "true");
  });

  it("sends an Add Section command and displays the scripted refreshed Schedule", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const initial = scheduleFixture(trip);
    const refreshed = structuredClone(initial);
    refreshed[0].sections.push({
      id: "afternoon", dayId: refreshed[0].id, name: "Afternoon",
      isDefaultAllDay: false, sortOrder: 1, entries: [],
    });
    const adapter = appScenario({ initialTrips: [trip], scheduleDays: { t1: initial } }, {
      createSection: async () => refreshed[0].sections[1],
      getTripScheduleDays: async () => refreshed,
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: trip.title });
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    await fireEvent.click(screen.getByRole("button", { name: /Add section to Day 1/i }));
    await fireEvent.click(screen.getByRole("button", { name: /^Afternoon$/i }));
    expect(await screen.findByRole("region", { name: "Afternoon" })).toBeInTheDocument();
    expect(adapter.vault.createSection).toHaveBeenCalledWith(initial[0].id, "Afternoon");
  });

  it("adds a standalone Schedule Entry from a scripted refreshed Schedule", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const initial = scheduleFixture(trip);
    const refreshed = structuredClone(initial);
    refreshed[0].sections[0].entries.push({
      id: "entry", sectionId: refreshed[0].sections[0].id, cardId: null,
      title: "Flight arrives 10:30am", notes: "Terminal 3", sortOrder: 0, linkedCard: null,
    });
    const adapter = appScenario({ initialTrips: [trip], scheduleDays: { t1: initial } }, {
      createStandaloneEntry: async () => refreshed[0].sections[0].entries[0],
      getTripScheduleDays: async () => refreshed,
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: trip.title });
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    await fireEvent.click(screen.getByRole("button", { name: /Add note to Day 1/i }));
    await fireEvent.input(screen.getByLabelText(/Entry title/i), { target: { value: "Flight arrives 10:30am" } });
    await fireEvent.input(screen.getByLabelText(/Entry notes/i), { target: { value: "Terminal 3" } });
    await fireEvent.click(screen.getByRole("button", { name: /^Add Entry$/i }));
    expect(await screen.findByText("Flight arrives 10:30am")).toBeInTheDocument();
  });

  it("schedules a Card from Canvas using its Add to Schedule popover", async () => {
    const trip = makeTrip();
    const card = makeCard();
    const initial = scheduleFixture(trip);
    const refreshed = linkedDays(trip, card);
    const adapter = appScenario({
      initialTrips: [trip], initialCards: [card], scheduleDays: { t1: initial },
    }, {
      createLinkedEntry: async () => refreshed[0].sections[0].entries[0],
      getTripScheduleDays: async () => refreshed,
    });
    render(App, { props: { adapter } });
    await screen.findByText(card.title!);
    await fireEvent.click(screen.getByRole("button", { name: /Add to Schedule/i }));
    await fireEvent.click(screen.getByRole("button", { name: /^Add$/i }));
    expect(await screen.findByRole("button", { name: /Scheduled: Day 1/i })).toBeInTheDocument();
    expect(adapter.vault.createLinkedEntry).toHaveBeenCalledWith(expect.objectContaining({ cardId: card.id }));
  });

  it("switches to Schedule and highlights the entry when clicking a Canvas Card's day badge", async () => {
    const trip = makeTrip();
    const card = makeCard({ title: "Cambugahay Falls" });
    const days = linkedDays(trip, card, 1);
    const adapter = appScenario({
      initialTrips: [trip], initialCards: [card], scheduleDays: { t1: days },
    });
    render(App, { props: { adapter } });
    const badge = await screen.findByRole("button", { name: /Scheduled: Day 2/i });
    await fireEvent.click(badge);
    expect(screen.getByRole("tab", { name: /Schedule/i })).toHaveAttribute("aria-selected", "true");
    await waitFor(() => {
      expect(document.querySelector('[data-highlighted="true"]')).toHaveTextContent(card.title!);
    });
  });

  it("requires a deletion mode for a linked Card and sends the selected mode", async () => {
    const trip = makeTrip({ dayCount: 1 });
    const card = makeCard({ title: "Ferry Ticket" });
    const days = linkedDays(trip, card);
    const adapter = appScenario({
      initialTrips: [trip], initialCards: [card], scheduleDays: { t1: days },
    }, {
      deleteCard: async () => undefined,
      getTripScheduleDays: async () => scheduleFixture(trip),
    });
    render(App, { props: { adapter } });
    const canvas = await screen.findByTestId("canvas-surface");
    await fireEvent.pointerDown(within(canvas).getByText(card.title!), { button: 0 });
    await fireEvent.pointerUp(window);
    await fireEvent.click(screen.getByRole("button", { name: /^Delete$/i }));
    expect(await screen.findByRole("dialog", { name: /Delete Scheduled Card/i })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: /Delete Schedule Entries/i }));
    expect(adapter.vault.deleteCard).toHaveBeenCalledWith(card.id, "delete_entries");
  });

  it("reorders days using the exact returned ordering", async () => {
    const trip = makeTrip();
    const initial = scheduleFixture(trip);
    const reordered = [initial[2], initial[0], initial[1]].map((day, sortOrder) => ({ ...day, sortOrder }));
    const adapter = appScenario({ initialTrips: [trip], scheduleDays: { t1: initial } }, {
      reorderDays: async () => undefined,
      getTripScheduleDays: async () => reordered,
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: trip.title });
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const day1 = await screen.findByRole("region", { name: /Day 1/i });
    const day3 = screen.getByRole("region", { name: /Day 3/i });
    const day3Header = within(day3).getByTestId("day-header");
    await fireEvent.dragStart(day3Header);
    await fireEvent.dragOver(day1);
    await fireEvent.drop(day1);
    expect(adapter.vault.reorderDays).toHaveBeenCalledWith("t1", [initial[2].id, initial[0].id, initial[1].id]);
  });

  it("prompts before trimming a non-empty day and sends the chosen rescue mode", async () => {
    const trip = makeTrip({ dayCount: 2 });
    const days = scheduleFixture(trip);
    days[1].sections[0].entries.push({
      id: "dive", sectionId: days[1].sections[0].id, cardId: null,
      title: "Day 2 Dive", notes: null, sortOrder: 0, linkedCard: null,
    });
    const trimmed = makeTrip({ dayCount: 1 });
    const adapter = appScenario({ initialTrips: [trip], scheduleDays: { t1: days } }, {
      updateTrip: async () => trimmed,
      getTripScheduleDays: async () => scheduleFixture(trimmed),
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: trip.title });
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    await fireEvent.input(screen.getByLabelText(/Days/i), { target: { value: "1" } });
    await fireEvent.click(screen.getByRole("button", { name: /Save Changes/i }));
    expect(await screen.findByRole("dialog", { name: /Trim Trip Days/i })).toHaveTextContent(/1 Schedule Entry/i);
    expect(adapter.vault.updateTrip).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: /Move to Last Day's All-Day/i }));
    await waitFor(() => expect(adapter.vault.updateTrip).toHaveBeenCalledWith(expect.objectContaining({
      dayCount: 1, trimMode: "move_to_last_day_all_day",
    })));
  });

  it("exports HTML and PDF with the chosen backup-ideas option", async () => {
    const adapter = appScenario({ initialTrips: [makeTrip()] });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Siquijor Island" });
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const board = await screen.findByRole("tabpanel", { name: /Schedule/i });
    await fireEvent.click(within(board).getByRole("button", { name: /Export Itinerary/i }));
    let dialog = await screen.findByRole("dialog", { name: /Export Itinerary/i });
    await fireEvent.click(within(dialog).getByRole("button", { name: /Offline HTML/i }));
    expect(adapter.test.log.exportedHtmlCalls[0]).toMatchObject({ tripId: "t1", includeBackupIdeas: false });
    await fireEvent.click(within(board).getByRole("button", { name: /Export Itinerary/i }));
    dialog = await screen.findByRole("dialog", { name: /Export Itinerary/i });
    await fireEvent.click(within(dialog).getByLabelText(/Include unscheduled backup ideas/i));
    await fireEvent.click(within(dialog).getByRole("button", { name: /Print-Ready PDF/i }));
    expect(adapter.test.log.printedPdfCalls[0]).toMatchObject({ tripId: "t1", includeBackupIdeas: true });
  });

  it("keeps external Vault reloads deferred across ScheduleBoard edit-state transitions until all edits finish", async () => {
    const trip = makeTrip();
    const days = scheduleFixture(trip);
    const listeners: Array<() => void> = [];
    let currentCards = [makeCard({ id: "c1", tripId: trip.id, title: "Initial Card" })];

    const adapter = appScenario(
      { initialTrips: [trip], initialCards: currentCards, scheduleDays: { [trip.id]: days } },
      {
        listTrips: async () => [trip],
        getTripSnapshot: async () => ({
          cards: structuredClone(currentCards),
          groups: [],
          categories: [],
          scheduleDays: structuredClone(days),
        }),
      },
      {
        onVaultChanged: (handler) => {
          listeners.push(handler);
          return () => {
            const idx = listeners.indexOf(handler);
            if (idx >= 0) listeners.splice(idx, 1);
          };
        },
      },
    );

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: trip.title });
    await fireEvent.click(screen.getByRole("tab", { name: /Schedule/i }));
    const board = await screen.findByRole("tabpanel", { name: /Schedule/i });

    vi.mocked(adapter.vault.listTrips).mockClear();

    // Enter first edit state: open "+ Section" on Day 1
    await fireEvent.click(within(board).getByRole("button", { name: /Add section to Day 1/i }));
    expect(within(board).getByPlaceholderText(/Section name/i)).toBeInTheDocument();

    // External Vault change arrives while editing -> must be deferred
    currentCards = [
      ...currentCards,
      makeCard({ id: "c2", tripId: trip.id, title: "External During Edit" }),
    ];
    for (const emit of listeners) emit();
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();

    // Transition to a second edit state ("Add note to Day 1") -> still deferred without leaking a flush
    await fireEvent.click(within(board).getByRole("button", { name: /Add note to Day 1/i }));
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();

    // Close inline form -> deferred external reload now flushes
    const cancelButtons = within(board).getAllByRole("button", { name: /^Cancel$/i });
    for (const btn of cancelButtons) {
      await fireEvent.click(btn);
    }

    await waitFor(() => {
      expect(adapter.vault.listTrips).toHaveBeenCalled();
    });
  });

  it("supports curated and custom ISO currencies, optional budget validation, and clearing budget in Trip modal", async () => {
    const created = makeTrip({
      id: "t-nz",
      title: "South Island",
      startDate: null,
      currency: "NZD",
      budgetMinor: 125050,
    });
    const adapter = appScenario({ initialTrips: [makeTrip({ title: "Existing Trip" })] }, {
      createTrip: async () => created,
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Existing Trip" });

    await fireEvent.click(screen.getByRole("button", { name: /\+ New Trip/i }));
    const dialog = screen.getByRole("dialog", { name: /New Trip/i });
    const currencySelect = within(dialog).getByLabelText(/^Currency$/i) as HTMLSelectElement;
    expect(currencySelect.value).toBe("CNY");
    expect(currencySelect.options[0].value).toBe("CNY");

    await fireEvent.input(within(dialog).getByLabelText(/Trip Title/i), { target: { value: "South Island" } });

    // Select Custom ISO and test invalid 3-letter validation
    await fireEvent.change(currencySelect, { target: { value: "__custom__" } });
    const customInput = within(dialog).getByLabelText(/Custom ISO currency code/i) as HTMLInputElement;
    await fireEvent.input(customInput, { target: { value: "12" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Create Trip$/i }));
    expect(within(dialog).getByRole("alert")).toHaveTextContent(/3-letter ISO/i);
    expect(adapter.vault.createTrip).not.toHaveBeenCalled();

    // Enter valid lowercase custom ISO -> uppercased, then test invalid budget (>2 decimals and negative)
    await fireEvent.input(customInput, { target: { value: "nzd" } });
    expect(customInput.value).toBe("NZD");

    const budgetInput = within(dialog).getByLabelText(/Budget \(optional\)/i) as HTMLInputElement;
    await fireEvent.input(budgetInput, { target: { value: "-50" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Create Trip$/i }));
    expect(within(dialog).getByRole("alert")).toHaveTextContent(/negative/i);
    expect(adapter.vault.createTrip).not.toHaveBeenCalled();

    await fireEvent.input(budgetInput, { target: { value: "12.345" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Create Trip$/i }));
    expect(within(dialog).getByRole("alert")).toHaveTextContent(/2 decimal/i);
    expect(adapter.vault.createTrip).not.toHaveBeenCalled();

    // Valid budget submits cleanly
    await fireEvent.input(budgetInput, { target: { value: "1250.50" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Create Trip$/i }));
    expect(await screen.findByRole("heading", { name: "South Island" })).toBeInTheDocument();
    expect(adapter.vault.createTrip).toHaveBeenCalledWith({
      title: "South Island",
      startDate: null,
      dayCount: 3,
      currency: "NZD",
      budgetMinor: 125050,
      defaultTravelMode: "driving",
      distanceUnit: "km",
    });
  });

  it("shows a relabel-only warning when changing currency on a Trip with existing prices or budget and preserves amounts", async () => {
    const original = makeTrip({ id: "t1", title: "Chengdu", currency: "CNY", budgetMinor: 500000 });
    const pricedCard = makeCard({
      id: "c1",
      tripId: "t1",
      title: "Teahouse",
      priceMinMinor: 48000,
      priceMaxMinor: 65000,
    });
    const relabeled = makeTrip({ id: "t1", title: "Chengdu", currency: "USD", budgetMinor: null });
    const adapter = appScenario(
      { initialTrips: [original], initialCards: [pricedCard] },
      {
        updateTrip: async () => relabeled,
        getTripScheduleDays: async () => scheduleFixture(relabeled),
      },
    );
    render(App, { props: { adapter } });
    expect(await screen.findByRole("button", { name: /Price: ¥480 to ¥650/i })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    const dialog = screen.getByRole("dialog", { name: /Edit Trip/i });
    const currencySelect = within(dialog).getByLabelText(/^Currency$/i) as HTMLSelectElement;
    const budgetInput = within(dialog).getByLabelText(/Budget \(optional\)/i) as HTMLInputElement;
    expect(currencySelect.value).toBe("CNY");
    expect(budgetInput.value).toBe("5000");

    // No warning until currency actually changes
    expect(within(dialog).queryByText(/existing numbers are not converted/i)).not.toBeInTheDocument();

    await fireEvent.change(currencySelect, { target: { value: "USD" } });
    expect(
      within(dialog).getByText(
        /Changing currency updates display labels only — existing numbers are not converted\./i
      )
    ).toBeInTheDocument();

    // Clear budget to unset
    await fireEvent.input(budgetInput, { target: { value: "" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: /Save Changes/i }));

    await waitFor(() => {
      expect(adapter.vault.updateTrip).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "t1",
          currency: "USD",
          budgetMinor: null,
        })
      );
    });

    // Displayed card price relabels from ¥ to $ without changing numbers
    expect(await screen.findByRole("button", { name: /Price: \$480 to \$650/i })).toBeInTheDocument();
  });

  it("pre-populates custom ISO currency when editing a Trip and hides relabel warning when no amounts exist", async () => {
    const original = makeTrip({ id: "t1", title: "Auckland", currency: "NZD", budgetMinor: null });
    const adapter = appScenario({
      initialTrips: [original],
      initialCards: [makeCard({ id: "c1", tripId: "t1", title: "Harbour Walk" })],
    });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Auckland" });

    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    const dialog = screen.getByRole("dialog", { name: /Edit Trip/i });
    const currencySelect = within(dialog).getByLabelText(/^Currency$/i) as HTMLSelectElement;
    expect(currencySelect.value).toBe("__custom__");
    expect((within(dialog).getByLabelText(/Custom ISO currency code/i) as HTMLInputElement).value).toBe("NZD");

    await fireEvent.change(currencySelect, { target: { value: "JPY" } });
    expect(within(dialog).queryByText(/existing numbers are not converted/i)).not.toBeInTheDocument();
  });

  it("persists Trip default travel mode and distance unit in create/edit modals and reformats Canvas distances immediately", async () => {
    const createdTrip = makeTrip({
      id: "t-tokyo",
      title: "Tokyo Walk",
      defaultTravelMode: "walking",
      distanceUnit: "mi",
    });
    const editedTrip = makeTrip({
      id: "t-tokyo",
      title: "Tokyo Walk",
      defaultTravelMode: "transit",
      distanceUnit: "km",
    });
    const hotel = makeCard({
      id: "c-hotel",
      tripId: "t-tokyo",
      title: "Shinjuku Hotel",
      posX: 40,
      posY: 40,
      location: {
        name: "Shinjuku Granbell",
        address: "Shinjuku, Tokyo",
        latitude: 35.6938,
        longitude: 139.7034,
      },
    });
    const temple = makeCard({
      id: "c-temple",
      tripId: "t-tokyo",
      title: "Senso-ji",
      posX: 340,
      posY: 40,
      location: {
        name: "Senso-ji Temple",
        address: "Asakusa, Tokyo",
        latitude: 35.7148,
        longitude: 139.7967,
      },
    });

    const adapter = appScenario(
      {
        initialTrips: [makeTrip({ id: "t1", title: "Existing" })],
        initialCards: [],
      },
      {
        createTrip: async () => createdTrip,
        getTripSnapshot: async (tripId) =>
          tripId === "t-tokyo"
            ? {
                cards: [hotel, temple],
                groups: [],
                categories: [],
                scheduleDays: scheduleFixture(createdTrip),
              }
            : {
                cards: [],
                groups: [],
                categories: [],
                scheduleDays: [],
              },
        updateTrip: async () => editedTrip,
        getTripScheduleDays: async () => scheduleFixture(editedTrip),
      },
    );

    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Existing" });

    // Create Trip modal defaults to Driving + Kilometers (km), switch to Walking + Miles (mi)
    await fireEvent.click(screen.getByRole("button", { name: /\+ New Trip/i }));
    const createDialog = screen.getByRole("dialog", { name: /New Trip/i });
    const modeSelect = within(createDialog).getByLabelText(/Default Travel Mode/i) as HTMLSelectElement;
    const kmBtn = within(createDialog).getByRole("button", { name: /Kilometers \(km\)/i });
    const miBtn = within(createDialog).getByRole("button", { name: /Miles \(mi\)/i });

    expect(modeSelect.value).toBe("driving");
    expect(kmBtn).toHaveAttribute("aria-pressed", "true");
    expect(miBtn).toHaveAttribute("aria-pressed", "false");

    await fireEvent.input(within(createDialog).getByLabelText(/Trip Title/i), {
      target: { value: "Tokyo Walk" },
    });
    await fireEvent.change(modeSelect, { target: { value: "walking" } });
    await fireEvent.click(miBtn);
    expect(miBtn).toHaveAttribute("aria-pressed", "true");
    await fireEvent.click(within(createDialog).getByRole("button", { name: /^Create Trip$/i }));

    expect(await screen.findByRole("heading", { name: "Tokyo Walk" })).toBeInTheDocument();
    expect(adapter.vault.createTrip).toHaveBeenCalledWith(
      expect.objectContaining({
        title: "Tokyo Walk",
        defaultTravelMode: "walking",
        distanceUnit: "mi",
      }),
    );

    // Select hotel card -> temple distance badge formats in miles
    const hotelCard = (await screen.findByText("Shinjuku Hotel")).closest("article")!;
    await fireEvent.pointerDown(hotelCard, { button: 0, clientX: 60, clientY: 60 });
    await fireEvent.pointerUp(window, { button: 0, clientX: 60, clientY: 60 });

    const badgeInMiles = await screen.findByTestId("card-distance-badge");
    expect(badgeInMiles.textContent).toMatch(/mi/);

    // Edit Trip modal pre-populates Walking + Miles (mi); switch to Transit + Kilometers (km)
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    const editDialog = screen.getByRole("dialog", { name: /Edit Trip/i });
    const editModeSelect = within(editDialog).getByLabelText(/Default Travel Mode/i) as HTMLSelectElement;
    expect(editModeSelect.value).toBe("walking");
    expect(within(editDialog).getByRole("button", { name: /Miles \(mi\)/i })).toHaveAttribute("aria-pressed", "true");

    await fireEvent.change(editModeSelect, { target: { value: "transit" } });
    await fireEvent.click(within(editDialog).getByRole("button", { name: /Kilometers \(km\)/i }));
    await fireEvent.click(within(editDialog).getByRole("button", { name: /Save Changes/i }));

    await waitFor(() => {
      expect(adapter.vault.updateTrip).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "t-tokyo",
          defaultTravelMode: "transit",
          distanceUnit: "km",
        }),
      );
    });

    // Badge immediately reformats to km
    await waitFor(() => {
      expect(screen.getByTestId("card-distance-badge").textContent).toMatch(/km/);
    });
  });
});
