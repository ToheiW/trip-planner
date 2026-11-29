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
});
