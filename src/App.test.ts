import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import App from "./App.svelte";
import { createWorkflowScenario } from "./test/workflowScenario";
import type { ScenarioSeed } from "./test/scenarioData";
import type { Card, Trip } from "./lib/domain/types";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "trip-1",
    title: "Siquijor Island",
    startDate: "2026-06-12",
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

function appScenario(seed: ScenarioSeed = {}) {
  const test = createWorkflowScenario(seed, [
    "trips", "schedule", "canvas", "groups", "desktop", "itinerary",
  ]);
  return Object.assign(test.services, { test });
}

describe("Trip Planner App Shell", () => {
  it("loads existing trips into the sidebar and shows the active trip", async () => {
    const adapter = appScenario({
      vaultPath: "/Users/alice/TripVault",
      initialTrips: [
        makeTrip({ id: "t1", title: "Siquijor Island", dayCount: 4 }),
        makeTrip({ id: "t2", title: "Kyoto Autumn", startDate: null, dayCount: 3 }),
      ],
    });

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Siquijor Island/i })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /Kyoto Autumn/i })).toBeInTheDocument();
    });

    expect(screen.getByRole("heading", { name: "Siquijor Island" })).toBeInTheDocument();
    expect(screen.getByText(/\/Users\/alice\/TripVault/)).toBeInTheDocument();
  });

  it("shows empty state when no trips exist in the Vault", async () => {
    const adapter = appScenario();

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByText(/No Trips yet/i)).toBeInTheDocument();
    });
  });

  it("creates a new trip defaulting to 3 days and switches between trips in the sidebar", async () => {
    const adapter = appScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Existing Trip", dayCount: 2 })],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Existing Trip" })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /\+ New Trip/i }));

    const titleInput = screen.getByLabelText(/Trip Title/i) as HTMLInputElement;
    const daysInput = screen.getByLabelText(/Days/i) as HTMLInputElement;
    expect(daysInput.value).toBe("3");

    await fireEvent.input(titleInput, { target: { value: "Palawan Adventure" } });
    await fireEvent.input(screen.getByLabelText(/Start Date/i), {
      target: { value: "2026-08-10" },
    });
    await fireEvent.click(screen.getByRole("button", { name: /^Create Trip$/i }));

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Palawan Adventure" })).toBeInTheDocument();
    });
    expect(screen.getByText(/3 days · Starts 2026-08-10/i)).toBeInTheDocument();

    // Switch back to Existing Trip via sidebar
    await fireEvent.click(screen.getByRole("button", { name: /Existing Trip/i }));
    expect(screen.getByRole("heading", { name: "Existing Trip" })).toBeInTheDocument();
  });

  it("edits the active trip title, start date, and duration", async () => {
    const adapter = appScenario({
      initialTrips: [
        makeTrip({ id: "t1", title: "Draft Trip", startDate: null, dayCount: 3 }),
      ],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Draft Trip" })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));

    const titleInput = screen.getByLabelText(/Trip Title/i) as HTMLInputElement;
    const startInput = screen.getByLabelText(/Start Date/i) as HTMLInputElement;
    const daysInput = screen.getByLabelText(/Days/i) as HTMLInputElement;

    expect(titleInput.value).toBe("Draft Trip");
    expect(daysInput.value).toBe("3");

    await fireEvent.input(titleInput, { target: { value: "Confirmed Bohol" } });
    await fireEvent.input(startInput, { target: { value: "2026-09-01" } });
    await fireEvent.input(daysInput, { target: { value: "5" } });
    await fireEvent.click(screen.getByRole("button", { name: /Save Changes/i }));

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Confirmed Bohol" })).toBeInTheDocument();
    });
    expect(screen.getByText(/5 days · Starts 2026-09-01/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Confirmed Bohol/i })).toBeInTheDocument();
  });

  it("requires confirmation before deleting a trip and switches to remaining trip", async () => {
    const adapter = appScenario({
      initialTrips: [
        makeTrip({ id: "t1", title: "Trip One" }),
        makeTrip({ id: "t2", title: "Trip Two" }),
      ],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Trip One" })).toBeInTheDocument();
    });

    // Click Delete Trip -> opens confirmation modal, Trip One still exists
    await fireEvent.click(screen.getByRole("button", { name: /Delete Trip/i }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByText(/permanently remove/i)).toBeInTheDocument();

    // Cancel keeps Trip One
    await fireEvent.click(screen.getByRole("button", { name: /Cancel/i }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Trip One" })).toBeInTheDocument();

    // Confirm deletion removes Trip One and activates Trip Two
    await fireEvent.click(screen.getByRole("button", { name: /Delete Trip/i }));
    await fireEvent.click(screen.getByRole("button", { name: /Confirm Delete/i }));

    await waitFor(() => {
      expect(screen.queryByRole("button", { name: /Trip One/i })).not.toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Trip Two" })).toBeInTheDocument();
    });
  });

  it("toggles the Schedule drawer and formats Day tabs with optional start date", async () => {
    const adapter = appScenario({
      initialTrips: [
        makeTrip({ id: "t1", title: "Dated Trip", startDate: "2026-06-12", dayCount: 3 }),
        makeTrip({ id: "t2", title: "Flexible Trip", startDate: null, dayCount: 2 }),
      ],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Dated Trip" })).toBeInTheDocument();
    });

    // Toggle Schedule drawer open from top toolbar
    const toggleBtn = screen.getByRole("button", { name: /Schedule/i });
    await fireEvent.click(toggleBtn);

    const drawer = await screen.findByRole("complementary", { name: /Schedule/i });
    expect(drawer).toBeInTheDocument();

    // Dated Trip formats Day tabs with weekday and calendar date
    expect(screen.getByRole("tab", { name: /Day 1 · Fri Jun 12/i })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /Day 2 · Sat Jun 13/i })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /Day 3 · Sun Jun 14/i })).toBeInTheDocument();

    // Permanent All-Day Section is shown without a delete button
    expect(screen.getByText("All-Day")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Delete section All-Day/i })).not.toBeInTheDocument();

    // Switching to Flexible Trip formats Day tabs without dates
    await fireEvent.click(screen.getByRole("button", { name: /Flexible Trip/i }));
    await waitFor(() => {
      expect(screen.getByRole("tab", { name: /^Day 1$/i })).toBeInTheDocument();
      expect(screen.getByRole("tab", { name: /^Day 2$/i })).toBeInTheDocument();
    });

    // Collapse from drawer header
    await fireEvent.click(screen.getByRole("button", { name: /Close Schedule/i }));
    expect(screen.queryByRole("complementary", { name: /Schedule/i })).not.toBeInTheDocument();
  });

  it("adds custom sections via quick-pick chips and free-text, renames, reorders, and safe-deletes into All-Day", async () => {
    const adapter = appScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", dayCount: 2 })],
    });
    // Seed an entry in a custom section later or create via UI? Let's test via adapter + UI!
    const days = await adapter.vault.getTripScheduleDays("t1");
    const day1Morning = await adapter.vault.createSection(days[0].id, "Morning");
    await adapter.vault.createStandaloneEntry({
      sectionId: day1Morning.id,
      title: "Cambugahay Falls",
      notes: "Arrive early",
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Siquijor" })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /Schedule/i }));
    await screen.findByRole("complementary", { name: /Schedule/i });

    // Open + Add Section
    await fireEvent.click(screen.getByRole("button", { name: /\+ Add Section/i }));

    // Morning is already on Day 1, so only Afternoon and Evening quick-pick chips appear
    expect(screen.queryByRole("button", { name: /^Morning$/i })).not.toBeInTheDocument();
    const afternoonChip = screen.getByRole("button", { name: /^Afternoon$/i });
    const eveningChip = screen.getByRole("button", { name: /^Evening$/i });
    expect(afternoonChip).toBeInTheDocument();
    expect(eveningChip).toBeInTheDocument();

    // One-click quick-pick chip creates Afternoon and hides its chip
    await fireEvent.click(afternoonChip);
    await waitFor(() => {
      expect(screen.getByRole("region", { name: "Afternoon" })).toBeInTheDocument();
    });

    // Free-text input creates a custom section
    await fireEvent.click(screen.getByRole("button", { name: /\+ Add Section/i }));
    const sectionNameInput = screen.getByLabelText(/New section name/i);
    await fireEvent.input(sectionNameInput, { target: { value: "Sunset Drinks" } });
    await fireEvent.click(screen.getByRole("button", { name: /^Add Section$/i }));
    await waitFor(() => {
      expect(screen.getByRole("region", { name: "Sunset Drinks" })).toBeInTheDocument();
    });

    // Rename Afternoon -> Late Afternoon
    await fireEvent.click(screen.getByRole("button", { name: /Rename section Afternoon/i }));
    const renameInput = screen.getByRole("textbox", { name: /Rename section/i });
    await fireEvent.input(renameInput, { target: { value: "Late Afternoon" } });
    await fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));
    await waitFor(() => {
      expect(screen.getByRole("region", { name: "Late Afternoon" })).toBeInTheDocument();
    });

    // Reorder: move Sunset Drinks up before Late Afternoon
    await fireEvent.click(screen.getByRole("button", { name: /Move section Sunset Drinks up/i }));
    await waitFor(() => {
      const headings = screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent);
      expect(headings).toEqual(["All-Day", "Morning", "Sunset Drinks", "Late Afternoon"]);
    });

    // Safe-delete Morning: moves "Cambugahay Falls" into All-Day
    await fireEvent.click(screen.getByRole("button", { name: /Delete section Morning/i }));
    await waitFor(() => {
      expect(screen.queryByRole("region", { name: "Morning" })).not.toBeInTheDocument();
    });
    const allDayRegion = screen.getByRole("region", { name: "All-Day" });
    expect(allDayRegion).toHaveTextContent("Cambugahay Falls");
  });

  it("creates, edits, deletes, and drags standalone Schedule Entries within a Section, across Sections, and onto Day tabs", async () => {
    const adapter = appScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", dayCount: 2 })],
    });
    const days = await adapter.vault.getTripScheduleDays("t1");
    await adapter.vault.createSection(days[0].id, "Morning");

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Siquijor" })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /Schedule/i }));
    await screen.findByRole("complementary", { name: /Schedule/i });

    // Add standalone entry to All-Day
    await fireEvent.click(screen.getByRole("button", { name: /Add entry to All-Day/i }));
    await fireEvent.input(screen.getByLabelText(/Entry title/i), {
      target: { value: "Flight arrives 10:30am" },
    });
    await fireEvent.input(screen.getByLabelText(/Entry notes/i), {
      target: { value: "Terminal 3" },
    });
    await fireEvent.click(screen.getByRole("button", { name: /^Add Entry$/i }));

    await waitFor(() => {
      expect(screen.getByText("Flight arrives 10:30am")).toBeInTheDocument();
      expect(screen.getByText("Terminal 3")).toBeInTheDocument();
    });

    // Add second entry to All-Day
    await fireEvent.click(screen.getByRole("button", { name: /Add entry to All-Day/i }));
    await fireEvent.input(screen.getByLabelText(/Entry title/i), {
      target: { value: "Scooter rental" },
    });
    await fireEvent.click(screen.getByRole("button", { name: /^Add Entry$/i }));
    await waitFor(() => {
      expect(screen.getByText("Scooter rental")).toBeInTheDocument();
    });

    // Edit first entry
    await fireEvent.click(
      screen.getByRole("button", { name: /Edit entry Flight arrives 10:30am/i })
    );
    await fireEvent.input(screen.getByRole("textbox", { name: /Edit entry title/i }), {
      target: { value: "Flight arrives 11:15am" },
    });
    await fireEvent.input(screen.getByRole("textbox", { name: /Edit entry notes/i }), {
      target: { value: "Gate 4" },
    });
    await fireEvent.click(screen.getByRole("button", { name: /^Save Entry$/i }));
    await waitFor(() => {
      expect(screen.getByText("Flight arrives 11:15am")).toBeInTheDocument();
      expect(screen.getByText("Gate 4")).toBeInTheDocument();
    });

    // Drag "Scooter rental" onto "Flight arrives 11:15am" to reorder within All-Day
    const scooterItem = screen.getByRole("listitem", { name: /Scooter rental/i });
    const flightItem = screen.getByRole("listitem", { name: /Flight arrives 11:15am/i });
    await fireEvent.dragStart(scooterItem);
    await fireEvent.dragOver(flightItem);
    await fireEvent.drop(flightItem);

    await waitFor(() => {
      const allDay = screen.getByRole("region", { name: "All-Day" });
      const items = allDay.querySelectorAll("li");
      expect(items[0]).toHaveTextContent("Scooter rental");
      expect(items[1]).toHaveTextContent("Flight arrives 11:15am");
    });

    // Drag "Flight arrives 11:15am" onto Morning Section
    const morningRegion = screen.getByRole("region", { name: "Morning" });
    await fireEvent.dragStart(
      screen.getByRole("listitem", { name: /Flight arrives 11:15am/i })
    );
    await fireEvent.dragOver(morningRegion);
    await fireEvent.drop(morningRegion);

    await waitFor(() => {
      expect(screen.getByRole("region", { name: "Morning" })).toHaveTextContent(
        "Flight arrives 11:15am"
      );
      expect(screen.getByRole("region", { name: "All-Day" })).not.toHaveTextContent(
        "Flight arrives 11:15am"
      );
    });

    // Drag "Scooter rental" onto Day 2 tab -> moves to Day 2 All-Day
    const day2Tab = screen.getByRole("tab", { name: /Day 2/i });
    await fireEvent.dragStart(screen.getByRole("listitem", { name: /Scooter rental/i }));
    await fireEvent.dragOver(day2Tab);
    await fireEvent.drop(day2Tab);

    await waitFor(() => {
      expect(screen.getByRole("region", { name: "All-Day" })).not.toHaveTextContent(
        "Scooter rental"
      );
    });

    // Switch to Day 2 tab and verify Scooter rental is in Day 2 All-Day
    await fireEvent.click(day2Tab);
    await waitFor(() => {
      expect(screen.getByRole("region", { name: "All-Day" })).toHaveTextContent(
        "Scooter rental"
      );
    });

    // Switch back to Day 1 and delete "Flight arrives 11:15am"
    await fireEvent.click(screen.getByRole("tab", { name: /Day 1/i }));
    await fireEvent.click(
      await screen.findByRole("button", { name: /Delete entry Flight arrives 11:15am/i })
    );
    await waitFor(() => {
      expect(screen.queryByText("Flight arrives 11:15am")).not.toBeInTheDocument();
    });
  });

  it("schedules a Card via Add to Schedule popover when drawer is collapsed, updates live on Card edit, and supports independent per-entry notes", async () => {
    const card: Card = {
      id: "c1",
      tripId: "t1",
      groupId: null,
      sortOrder: 0,
      title: "Coco Grove Resort",
      notes: "Beachfront cottages",
      sourceUrl: "https://cocogrove.ph",
      imagePath: null,
      imageFit: "fill",
      posX: 80,
      posY: 100,
      width: 240,
      imageHeight: 160,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const adapter = appScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", dayCount: 3 })],
      initialCards: [card],
    });

    render(App, { props: { adapter } });

    await screen.findByText("Coco Grove Resort");
    // Drawer is collapsed by default
    expect(screen.queryByRole("complementary", { name: "Schedule" })).not.toBeInTheDocument();

    // Open "Add to Schedule…" popover on the Card and schedule to Day 1 All-Day
    await fireEvent.click(screen.getByRole("button", { name: /Add to Schedule/i }));
    const sectionSelect = await screen.findByLabelText(/Schedule target/i);
    const days = await adapter.vault.getTripScheduleDays("t1");
    await fireEvent.change(sectionSelect, {
      target: { value: days[0].sections[0].id },
    });
    const noteInput = screen.getByLabelText(/Entry note/i);
    await fireEvent.input(noteInput, { target: { value: "Check-in 2pm" } });
    await fireEvent.click(screen.getByRole("button", { name: /^Add$/i }));

    // Card remains on Canvas and shows "Day 1" badge
    const badge1 = await screen.findByRole("button", { name: /Scheduled: Day 1/i });
    expect(badge1).toHaveTextContent("Day 1");

    // Schedule the same Card onto Day 3 All-Day -> badge updates to "Day 1, 3"
    await fireEvent.click(screen.getByRole("button", { name: /Add to Schedule/i }));
    await fireEvent.change(await screen.findByLabelText(/Schedule target/i), {
      target: { value: days[2].sections[0].id },
    });
    await fireEvent.input(screen.getByLabelText(/Entry note/i), {
      target: { value: "Check-out 11am" },
    });
    await fireEvent.click(screen.getByRole("button", { name: /^Add$/i }));

    const badge13 = await screen.findByRole("button", { name: /Scheduled: Day 1, 3/i });
    expect(badge13).toHaveTextContent("Day 1, 3");

    // Open Schedule drawer and verify linked entries appear with live Card info + per-entry notes
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    const drawer = await screen.findByRole("complementary", { name: "Schedule" });
    expect(drawer).toHaveTextContent("Coco Grove Resort");
    expect(drawer).toHaveTextContent("Check-in 2pm");

    // Edit Card title on Canvas -> linked Schedule Entry updates live
    await fireEvent.click(screen.getByRole("button", { name: "Edit card" }));
    const titleInput = screen.getByLabelText("Card Title");
    await fireEvent.input(titleInput, { target: { value: "Coco Grove Beach Resort" } });
    await fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(drawer).toHaveTextContent("Coco Grove Beach Resort");
    });

    // Edit per-entry note on Day 1 independently of Card's own notes
    await fireEvent.click(
      screen.getByRole("button", { name: /Edit entry Coco Grove Beach Resort/i })
    );
    const editNoteInput = screen.getByLabelText("Edit entry notes");
    expect(screen.queryByLabelText("Edit entry title")).not.toBeInTheDocument();
    await fireEvent.input(editNoteInput, { target: { value: "Early check-in 1pm" } });
    await fireEvent.click(screen.getByRole("button", { name: /Save Entry/i }));

    await waitFor(() => {
      expect(drawer).toHaveTextContent("Early check-in 1pm");
    });
    // Card's own notes on Canvas remain unchanged
    expect(screen.getByTestId("canvas-card")).toHaveTextContent("Beachfront cottages");
  });

  it("drags a Card via its schedule grip across panes onto a Day tab and Section without moving the Card on the Canvas", async () => {
    const card: Card = {
      id: "c1",
      tripId: "t1",
      groupId: null,
      sortOrder: 0,
      title: "Paliton Beach",
      notes: "Sunset spot",
      sourceUrl: null,
      imagePath: null,
      imageFit: "fill",
      posX: 120,
      posY: 140,
      width: 240,
      imageHeight: 160,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const adapter = appScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", dayCount: 3 })],
      initialCards: [card],
    });
    const days = await adapter.vault.getTripScheduleDays("t1");
    await adapter.vault.createSection(days[1].id, "Afternoon");

    render(App, { props: { adapter } });

    await screen.findByText("Paliton Beach");
    // Open Schedule drawer (starts on Day 1)
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    await screen.findByRole("complementary", { name: "Schedule" });

    const grip = screen.getByRole("button", { name: /Drag Paliton Beach to schedule/i });
    const canvasCard = screen.getByTestId("canvas-card");
    expect(canvasCard).toHaveStyle({ left: "120px", top: "140px" });

    // Start dragging from the schedule grip
    await fireEvent.pointerDown(grip, { button: 0, clientX: 200, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 500, clientY: 250 });

    // Compact ghost pill appears, and Card on Canvas did NOT move
    expect(screen.getByTestId("schedule-drag-ghost")).toHaveTextContent("Paliton Beach");
    expect(canvasCard).toHaveStyle({ left: "120px", top: "140px" });

    // Hover over Day 2 tab -> switches active day to Day 2
    const day2Tab = screen.getByRole("tab", { name: /Day 2/i });
    await fireEvent.pointerEnter(day2Tab);
    const afternoonSection = await screen.findByRole("region", { name: "Afternoon" });

    // Hover and release on Afternoon section -> links Card to Day 2 Afternoon
    await fireEvent.pointerEnter(afternoonSection);
    await fireEvent.pointerUp(afternoonSection);

    await waitFor(() => {
      expect(afternoonSection).toHaveTextContent("Paliton Beach");
    });
    expect(screen.queryByTestId("schedule-drag-ghost")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Scheduled: Day 2/i })).toHaveTextContent("Day 2");
  });

  it("clicking a Card's Day badge opens the Schedule drawer, switches to that day, and highlights the entry", async () => {
    const card: Card = {
      id: "c1",
      tripId: "t1",
      groupId: null,
      sortOrder: 0,
      title: "Cambugahay Falls",
      notes: "Go early",
      sourceUrl: null,
      imagePath: null,
      imageFit: "fill",
      posX: 80,
      posY: 80,
      width: 240,
      imageHeight: 160,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const adapter = appScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", dayCount: 3 })],
      initialCards: [card],
    });
    const days = await adapter.vault.getTripScheduleDays("t1");
    await adapter.vault.createLinkedEntry({
      sectionId: days[1].sections[0].id,
      cardId: "c1",
    });

    render(App, { props: { adapter } });

    const badge = await screen.findByRole("button", { name: /Scheduled: Day 2/i });
    expect(screen.queryByRole("complementary", { name: "Schedule" })).not.toBeInTheDocument();

    await fireEvent.click(badge);

    const drawer = await screen.findByRole("complementary", { name: "Schedule" });
    expect(screen.getByRole("tab", { name: /Day 2/i })).toHaveAttribute("aria-selected", "true");
    const entryItem = drawer.querySelector('[data-highlighted="true"]');
    expect(entryItem).not.toBeNull();
    expect(entryItem).toHaveTextContent("Cambugahay Falls");
  });

  it("deleting a scheduled Card prompts for delete_entries vs detach_entries and applies the chosen mode", async () => {
    const cardA: Card = {
      id: "c-a",
      tripId: "t1",
      groupId: null,
      sortOrder: 0,
      title: "Ferry Ticket",
      notes: "OceanJet",
      sourceUrl: null,
      imagePath: null,
      imageFit: "fill",
      posX: 50,
      posY: 50,
      width: 240,
      imageHeight: 160,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const cardB: Card = {
      id: "c-b",
      tripId: "t1",
      groupId: null,
      sortOrder: 1,
      title: "Coco Grove",
      notes: "Resort notes",
      sourceUrl: null,
      imagePath: null,
      imageFit: "fill",
      posX: 350,
      posY: 50,
      width: 240,
      imageHeight: 160,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const adapter = appScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", dayCount: 2 })],
      initialCards: [cardA, cardB],
    });
    const days = await adapter.vault.getTripScheduleDays("t1");
    await adapter.vault.createLinkedEntry({
      sectionId: days[0].sections[0].id,
      cardId: "c-a",
      notes: "8am departure",
    });
    await adapter.vault.createLinkedEntry({
      sectionId: days[0].sections[0].id,
      cardId: "c-b",
      notes: "Check-in 2pm",
    });

    render(App, { props: { adapter } });
    await screen.findByText("Ferry Ticket");
    await fireEvent.click(screen.getByRole("button", { name: /^Schedule$/i }));
    const drawer = await screen.findByRole("complementary", { name: "Schedule" });

    // Select Card A and click Delete -> confirmation dialog appears
    const canvasViewport = screen.getByTestId("canvas-surface");
    await fireEvent.pointerDown(within(canvasViewport).getByText("Ferry Ticket"), { button: 0 });
    await fireEvent.pointerUp(window);
    await fireEvent.click(screen.getByRole("button", { name: /^Delete$/i }));

    const dialog = await screen.findByRole("dialog", { name: /Delete Scheduled Card/i });
    expect(dialog).toBeInTheDocument();
    await fireEvent.click(
      screen.getByRole("button", { name: /Delete Schedule Entries/i })
    );

    await waitFor(() => {
      expect(screen.queryByText("Ferry Ticket")).not.toBeInTheDocument();
      expect(drawer).not.toHaveTextContent("Ferry Ticket");
    });

    // Select Card B and delete with Keep as Standalone Entries
    await fireEvent.pointerDown(within(canvasViewport).getByText("Coco Grove"), { button: 0 });
    await fireEvent.pointerUp(window);
    await fireEvent.click(screen.getByRole("button", { name: /^Delete$/i }));

    await screen.findByRole("dialog", { name: /Delete Scheduled Card/i });
    await fireEvent.click(
      screen.getByRole("button", { name: /Keep as Standalone Entries/i })
    );

    await waitFor(() => {
      expect(screen.queryByTestId("canvas-card")).not.toBeInTheDocument();
    });
    expect(drawer).toHaveTextContent("Coco Grove");
    expect(drawer).toHaveTextContent("Resort notes");
    expect(drawer).toHaveTextContent("Check-in 2pm");
  });

  it("drags Day tabs to reorder whole days atomically and updates date labels", async () => {
    const adapter = appScenario({
      initialTrips: [
        makeTrip({ id: "t1", title: "Siquijor", startDate: "2026-06-12", dayCount: 3 }),
      ],
    });
    const days = await adapter.vault.getTripScheduleDays("t1");
    const d1Morning = await adapter.vault.createSection(days[0].id, "Morning");
    await adapter.vault.createStandaloneEntry({
      sectionId: d1Morning.id,
      title: "Ferry to Siquijor",
      notes: null,
    });
    const d2Evening = await adapter.vault.createSection(days[1].id, "Evening");
    await adapter.vault.createStandaloneEntry({
      sectionId: d2Evening.id,
      title: "Sunset at Paliton",
      notes: null,
    });
    await adapter.vault.createStandaloneEntry({
      sectionId: days[2].sections[0].id,
      title: "Cambugahay Falls",
      notes: null,
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Siquijor" })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /Schedule/i }));
    await screen.findByRole("complementary", { name: /Schedule/i });

    const day1Tab = screen.getByRole("tab", { name: "Day 1 · Fri Jun 12" });
    const day3Tab = screen.getByRole("tab", { name: "Day 3 · Sun Jun 14" });
    expect(day1Tab).toHaveAttribute("aria-selected", "true");

    // Drag Day 3 tab onto Day 1 tab -> Day 3 becomes Day 1 (Fri Jun 12), old Day 1 becomes Day 2 (Sat Jun 13)
    await fireEvent.dragStart(day3Tab);
    await fireEvent.dragOver(day1Tab);
    await fireEvent.drop(day1Tab);

    await waitFor(() => {
      const tabs = screen.getAllByRole("tab").map((t) => t.textContent?.trim());
      expect(tabs).toEqual([
        "Day 1 · Fri Jun 12",
        "Day 2 · Sat Jun 13",
        "Day 3 · Sun Jun 14",
      ]);
    });

    // Old Day 1 (now Day 2) should still be selected and still have Morning -> Ferry to Siquijor
    const newDay2Tab = screen.getByRole("tab", { name: "Day 2 · Sat Jun 13" });
    expect(newDay2Tab).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("region", { name: "Morning" })).toHaveTextContent(
      "Ferry to Siquijor"
    );

    // New Day 1 (old Day 3) should have Cambugahay Falls in All-Day
    await fireEvent.click(screen.getByRole("tab", { name: "Day 1 · Fri Jun 12" }));
    await waitFor(() => {
      expect(screen.getByRole("region", { name: "All-Day" })).toHaveTextContent(
        "Cambugahay Falls"
      );
    });

    // New Day 3 (old Day 2) should have Evening -> Sunset at Paliton
    await fireEvent.click(screen.getByRole("tab", { name: "Day 3 · Sun Jun 14" }));
    await waitFor(() => {
      expect(screen.getByRole("region", { name: "Evening" })).toHaveTextContent(
        "Sunset at Paliton"
      );
    });
  });

  it("trims empty trailing days directly and prompts with rescue or delete when trimmed days have Schedule Entries", async () => {
    const adapter = appScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", dayCount: 4 })],
    });
    const days = await adapter.vault.getTripScheduleDays("t1");
    await adapter.vault.createStandaloneEntry({
      sectionId: days[1].sections[0].id,
      title: "Day 2 Stay",
      notes: null,
    });
    const d3Morning = await adapter.vault.createSection(days[2].id, "Morning");
    await adapter.vault.createStandaloneEntry({
      sectionId: d3Morning.id,
      title: "Day 3 Dive",
      notes: null,
    });
    // Day 4 is empty

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Siquijor" })).toBeInTheDocument();
    });

    // 1. Trimming empty Day 4 (4 -> 3) saves directly without confirmation prompt
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    await fireEvent.input(screen.getByLabelText(/Days/i), { target: { value: "3" } });
    await fireEvent.click(screen.getByRole("button", { name: /Save Changes/i }));

    await waitFor(() => {
      expect(screen.getByText(/3 days · Starts/i)).toBeInTheDocument();
    });
    expect(screen.queryByRole("dialog", { name: /Trim Trip Days/i })).not.toBeInTheDocument();

    // 2. Trimming non-empty Day 3 (3 -> 2) opens confirmation prompt; choose "Move to Last Day's All-Day"
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    await fireEvent.input(screen.getByLabelText(/Days/i), { target: { value: "2" } });
    await fireEvent.click(screen.getByRole("button", { name: /Save Changes/i }));

    const trimDialog = await screen.findByRole("dialog", { name: /Trim Trip Days/i });
    expect(trimDialog).toHaveTextContent(/1 Schedule Entry/i);

    await fireEvent.click(
      screen.getByRole("button", { name: /Move to Last Day's All-Day/i })
    );

    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Trim Trip Days/i })).not.toBeInTheDocument();
      expect(screen.getByText(/2 days · Starts/i)).toBeInTheDocument();
    });

    // Open Schedule and verify Day 2 All-Day now has both Day 2 Stay and rescued Day 3 Dive
    await fireEvent.click(screen.getByRole("button", { name: /Schedule/i }));
    await fireEvent.click(await screen.findByRole("tab", { name: /Day 2/i }));
    await waitFor(() => {
      const allDay = screen.getByRole("region", { name: "All-Day" });
      expect(allDay).toHaveTextContent("Day 2 Stay");
      expect(allDay).toHaveTextContent("Day 3 Dive");
    });

    // 3. Trimming non-empty Day 2 (2 -> 1) opens confirmation prompt; choose "Delete Entries"
    await fireEvent.click(screen.getByRole("button", { name: /Edit Trip/i }));
    await fireEvent.input(screen.getByLabelText(/^Days$/i), { target: { value: "1" } });
    await fireEvent.click(screen.getByRole("button", { name: /Save Changes/i }));

    const deletePrompt = await screen.findByRole("dialog", { name: /Trim Trip Days/i });
    expect(deletePrompt).toHaveTextContent(/2 Schedule Entries/i);

    await fireEvent.click(screen.getByRole("button", { name: /Delete Entries/i }));

    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Trim Trip Days/i })).not.toBeInTheDocument();
      expect(screen.getByText(/1 day · Starts/i)).toBeInTheDocument();
    });
    expect(screen.queryByText("Day 2 Stay")).not.toBeInTheDocument();
    expect(screen.queryByText("Day 3 Dive")).not.toBeInTheDocument();
  });

  it("exports Offline HTML and Print-Ready PDF from the Schedule drawer with backup ideas toggle", async () => {
    const adapter = appScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor Island", dayCount: 2 })],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Siquijor Island" })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /Schedule/i }));
    const drawer = await screen.findByRole("complementary", { name: "Schedule" });

    await fireEvent.click(
      within(drawer).getByRole("button", { name: /Export Shareable Itinerary/i })
    );

    const dialog = await screen.findByRole("dialog", {
      name: /Export Shareable Itinerary/i,
    });
    const backupToggle = within(dialog).getByLabelText(
      /Include unscheduled backup ideas/i
    ) as HTMLInputElement;
    expect(backupToggle.checked).toBe(false);

    // Export Offline HTML with default toggle (false)
    await fireEvent.click(within(dialog).getByRole("button", { name: /Offline HTML/i }));
    await waitFor(() => {
      expect(adapter.test.log.exportedHtmlCalls).toHaveLength(1);
    });
    expect(adapter.test.log.exportedHtmlCalls[0]).toMatchObject({
      tripId: "t1",
      includeBackupIdeas: false,
    });

    // Re-open (or if still open, toggle on) and export Print-Ready PDF
    if (!screen.queryByRole("dialog", { name: /Export Shareable Itinerary/i })) {
      await fireEvent.click(
        within(drawer).getByRole("button", { name: /Export Shareable Itinerary/i })
      );
    }
    const dialog2 = await screen.findByRole("dialog", {
      name: /Export Shareable Itinerary/i,
    });
    const toggle2 = within(dialog2).getByLabelText(
      /Include unscheduled backup ideas/i
    ) as HTMLInputElement;
    await fireEvent.click(toggle2);
    expect(toggle2.checked).toBe(true);

    await fireEvent.click(within(dialog2).getByRole("button", { name: /Print-Ready PDF/i }));
    await waitFor(() => {
      expect(adapter.test.log.printedPdfCalls).toHaveLength(1);
    });
    expect(adapter.test.log.printedPdfCalls[0]).toEqual({
      tripId: "t1",
      includeBackupIdeas: true,
    });
  });
});
