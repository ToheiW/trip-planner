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
    cameraX: 0, cameraY: 0, cameraZoom: 1, cameraInitialized: false,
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
      title: created.title, startDate: created.startDate, dayCount: 3,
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

  it("toggles the Schedule and formats dated and flexible day tabs", async () => {
    const adapter = appScenario({ initialTrips: [
      makeTrip({ title: "Dated Trip" }),
      makeTrip({ id: "t2", title: "Flexible Trip", startDate: null, dayCount: 2 }),
    ] });
    render(App, { props: { adapter } });
    await screen.findByRole("heading", { name: "Dated Trip" });
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    expect(await screen.findByRole("tab", { name: /Day 1 · Fri Jun 12/i })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: /Flexible Trip/i }));
    expect(await screen.findByRole("tab", { name: /^Day 1$/i })).toBeInTheDocument();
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
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    await fireEvent.click(screen.getByRole("button", { name: /\+ Add Section/i }));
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
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    await fireEvent.click(screen.getByRole("button", { name: /Add entry to All-Day/i }));
    await fireEvent.input(screen.getByLabelText(/Entry title/i), { target: { value: "Flight arrives 10:30am" } });
    await fireEvent.input(screen.getByLabelText(/Entry notes/i), { target: { value: "Terminal 3" } });
    await fireEvent.click(screen.getByRole("button", { name: /^Add Entry$/i }));
    expect(await screen.findByText("Flight arrives 10:30am")).toBeInTheDocument();
  });

  it("schedules a Card using a scenario-specific linked-entry response", async () => {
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

  it("drags a Card across panes into a scripted Schedule Section without moving it on the Canvas", async () => {
    const trip = makeTrip();
    const card = makeCard({ title: "Paliton Beach", posX: 120, posY: 140 });
    const initial = scheduleFixture(trip);
    initial[1].sections.push({
      id: "day-2-afternoon", dayId: initial[1].id, name: "Afternoon",
      isDefaultAllDay: false, sortOrder: 1, entries: [],
    });
    const refreshed = structuredClone(initial);
    refreshed[1].sections[1].entries.push({
      id: "paliton-entry", sectionId: "day-2-afternoon", cardId: card.id,
      title: null, notes: null, sortOrder: 0, linkedCard: card,
    });
    const adapter = appScenario({
      initialTrips: [trip], initialCards: [card], scheduleDays: { t1: initial },
    }, {
      createLinkedEntry: async () => refreshed[1].sections[1].entries[0],
      getTripScheduleDays: async () => refreshed,
    });
    render(App, { props: { adapter } });
    await screen.findByText(card.title!);
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    await screen.findByRole("complementary", { name: "Schedule" });
    const canvasCard = screen.getByTestId("canvas-card");
    const grip = screen.getByRole("button", { name: /Drag Paliton Beach to schedule/i });
    await fireEvent.pointerDown(grip, { button: 0, clientX: 200, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 500, clientY: 250 });
    expect(screen.getByTestId("schedule-drag-ghost")).toHaveTextContent(card.title!);
    expect(canvasCard).toHaveStyle({ left: "120px", top: "140px" });
    await fireEvent.pointerEnter(screen.getByRole("tab", { name: /Day 2/i }));
    const afternoon = await screen.findByRole("region", { name: "Afternoon" });
    await fireEvent.pointerEnter(afternoon);
    await fireEvent.pointerUp(afternoon);
    await waitFor(() => expect(adapter.vault.createLinkedEntry).toHaveBeenCalledWith({
      sectionId: "day-2-afternoon", cardId: card.id,
    }));
    expect(await screen.findByRole("button", { name: /Scheduled: Day 2/i })).toBeInTheDocument();
  });

  it("opens a linked Card's Schedule day from its badge", async () => {
    const trip = makeTrip();
    const card = makeCard({ title: "Cambugahay Falls" });
    const days = linkedDays(trip, card, 1);
    const adapter = appScenario({
      initialTrips: [trip], initialCards: [card], scheduleDays: { t1: days },
    });
    render(App, { props: { adapter } });
    const badge = await screen.findByRole("button", { name: /Scheduled: Day 2/i });
    await fireEvent.click(badge);
    expect(await screen.findByRole("tab", { name: /Day 2/i })).toHaveAttribute("aria-selected", "true");
    expect(document.querySelector('[data-highlighted="true"]')).toHaveTextContent(card.title!);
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
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    const day1 = await screen.findByRole("tab", { name: /Day 1/i });
    const day3 = screen.getByRole("tab", { name: /Day 3/i });
    await fireEvent.dragStart(day3);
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
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    const drawer = await screen.findByRole("complementary", { name: "Schedule" });
    await fireEvent.click(within(drawer).getByRole("button", { name: /Export Shareable Itinerary/i }));
    let dialog = await screen.findByRole("dialog", { name: /Export Shareable Itinerary/i });
    await fireEvent.click(within(dialog).getByRole("button", { name: /Offline HTML/i }));
    expect(adapter.test.log.exportedHtmlCalls[0]).toMatchObject({ tripId: "t1", includeBackupIdeas: false });
    await fireEvent.click(within(drawer).getByRole("button", { name: /Export Shareable Itinerary/i }));
    dialog = await screen.findByRole("dialog", { name: /Export Shareable Itinerary/i });
    await fireEvent.click(within(dialog).getByLabelText(/Include unscheduled backup ideas/i));
    await fireEvent.click(within(dialog).getByRole("button", { name: /Print-Ready PDF/i }));
    expect(adapter.test.log.printedPdfCalls[0]).toMatchObject({ tripId: "t1", includeBackupIdeas: true });
  });

  it("keeps external Vault reloads deferred across SchedulePanel edit-state transitions until all edits finish", async () => {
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
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    const drawer = await screen.findByRole("complementary", { name: "Schedule" });

    vi.mocked(adapter.vault.listTrips).mockClear();

    // Enter first edit state: open "+ Add Section"
    await fireEvent.click(within(drawer).getByRole("button", { name: /\+ Add Section/i }));
    expect(within(drawer).getByPlaceholderText(/Section name/i)).toBeInTheDocument();

    // External Vault change arrives while editing -> must be deferred
    currentCards = [
      ...currentCards,
      makeCard({ id: "c2", tripId: trip.id, title: "External During Edit" }),
    ];
    for (const emit of listeners) emit();
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();

    // Transition to a second concurrent edit state ("Add entry to All-Day") while "+ Add Section" is still open.
    // Previously, Svelte 5's $effect cleanup synchronously cleared inline editing before re-running,
    // flushing the deferred external reload mid-edit!
    await fireEvent.click(within(drawer).getByRole("button", { name: /Add entry to All-Day/i }));
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();

    // Close both inline forms -> deferred external reload now flushes
    const cancelButtons = within(drawer).getAllByRole("button", { name: /^Cancel$/i });
    for (const btn of cancelButtons) {
      await fireEvent.click(btn);
    }

    await waitFor(() => {
      expect(adapter.vault.listTrips).toHaveBeenCalled();
    });
  });
});
