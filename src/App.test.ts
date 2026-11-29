import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import App from "./App.svelte";
import { InMemoryPlatformAdapter } from "./lib/platform/inMemoryAdapter";
import type { Trip } from "./lib/domain/types";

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

describe("Trip Planner App Shell", () => {
  it("loads existing trips into the sidebar and shows the active trip", async () => {
    const adapter = new InMemoryPlatformAdapter({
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
    const adapter = new InMemoryPlatformAdapter();

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByText(/No Trips yet/i)).toBeInTheDocument();
    });
  });

  it("creates a new trip defaulting to 3 days and switches between trips in the sidebar", async () => {
    const adapter = new InMemoryPlatformAdapter({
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
    const adapter = new InMemoryPlatformAdapter({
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
    const adapter = new InMemoryPlatformAdapter({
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
    const adapter = new InMemoryPlatformAdapter({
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
    const adapter = new InMemoryPlatformAdapter({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", dayCount: 2 })],
    });
    // Seed an entry in a custom section later or create via UI? Let's test via adapter + UI!
    const days = await adapter.getTripScheduleDays("t1");
    const day1Morning = await adapter.createSection(days[0].id, "Morning");
    await adapter.createStandaloneEntry({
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
    const adapter = new InMemoryPlatformAdapter({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", dayCount: 2 })],
    });
    const days = await adapter.getTripScheduleDays("t1");
    await adapter.createSection(days[0].id, "Morning");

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
});
