import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import App from "./App.svelte";
import { createWorkflowScenario } from "./test/workflowScenario";
import type { ScenarioSeed } from "./test/scenarioData";
import type { Card, Group, MoveGroupInput, Trip } from "./lib/domain/types";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "trip-1",
    title: "Siquijor Island",
    startDate: "2026-06-12",
    cameraX: 0,
    cameraY: 0,
    cameraZoom: 1,
    cameraInitialized: true,
    dayCount: 3,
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
    title: "Siquijor",
    color: "sky",
    sortOrder: 0,
    posX: 100,
    posY: 100,
    wrapWidth: null,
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
    sortOrder: 0,
    title: "Coco Grove",
    notes: "Beachfront cottages",
    sourceUrl: null,
    imagePath: null,
    imageFit: "fill",
    posX: 40,
    posY: 40,
    width: 240,
    imageHeight: 160,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function groupScenario(seed: ScenarioSeed = {}) {
  const test = createWorkflowScenario(seed, ["trips", "canvas", "groups", "desktop"]);
  return Object.assign(test.services, { test });
}

function stubRect(el: Element, rect: { left: number; top: number; width: number; height: number }) {
  Object.defineProperty(el, "getBoundingClientRect", {
    configurable: true,
    value: () => ({
      left: rect.left,
      top: rect.top,
      right: rect.left + rect.width,
      bottom: rect.top + rect.height,
      width: rect.width,
      height: rect.height,
      x: rect.left,
      y: rect.top,
      toJSON: () => ({}),
    }),
  });
}

describe("Nested Auto-Layout Groups", () => {
  it("creates a Group from the toolbar, edits its label and pastel color, and drags it on the Canvas", async () => {
    const adapter = groupScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
    });

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /\+ Add Group/i })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /\+ Add Group/i }));

    await waitFor(async () => {
      const groups = await adapter.vault.listGroups("t1");
      expect(groups).toHaveLength(1);
    });

    const editBtn = screen.getByRole("button", { name: /Edit group/i });
    await fireEvent.click(editBtn);

    const titleInput = screen.getByLabelText(/Group Title/i) as HTMLInputElement;
    await fireEvent.input(titleInput, { target: { value: "Siquijor" } });
    await fireEvent.click(screen.getByRole("button", { name: /Color mint/i }));
    await fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    await waitFor(async () => {
      const groups = await adapter.vault.listGroups("t1");
      expect(groups[0].title).toBe("Siquijor");
      expect(groups[0].color).toBe("mint");
    });

    const groupEl = screen.getByTestId("canvas-group");
    await fireEvent.pointerDown(groupEl, { button: 0, clientX: 200, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 320, clientY: 270 });
    await fireEvent.pointerUp(window, { clientX: 320, clientY: 270 });

    await waitFor(async () => {
      const groups = await adapter.vault.listGroups("t1");
      expect(groups[0].posX).not.toBe(groups[0].posY);
    });
  });

  it("supports drag-in/drag-out reparenting, nesting, and rejects cycles", async () => {
    const adapter = groupScenario({
      initialTrips: [makeTrip({ id: "t1" })],
      initialGroups: [
        makeGroup({ id: "g-root", tripId: "t1", title: "Siquijor", posX: 100, posY: 100 }),
        makeGroup({
          id: "g-sub",
          tripId: "t1",
          parentGroupId: "g-root",
          title: "Stay",
          color: "mint",
          sortOrder: 0,
        }),
      ],
      initialCards: [
        makeCard({ id: "c1", tripId: "t1", title: "Coco Grove", posX: 20, posY: 20 }),
      ],
    });
    const moveGroup = adapter.vault.moveGroup.bind(adapter.vault);
    adapter.vault.moveGroup = async (input: MoveGroupInput): Promise<Group> => {
      if (input.groupId === "g-root" && input.targetParentGroupId === "g-sub") {
        throw new Error("Cannot move a group into itself or its descendants");
      }
      return moveGroup(input);
    };

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByText("Siquijor")).toBeInTheDocument();
      expect(screen.getByText("Stay")).toBeInTheDocument();
      expect(screen.getByText("Coco Grove")).toBeInTheDocument();
    });

    const rootGroupEl = document.querySelector('[data-group-id="g-root"]')!;
    const subGroupEl = document.querySelector('[data-group-id="g-sub"]')!;
    const cardEl = document.querySelector('[data-card-id="c1"]')!;

    stubRect(rootGroupEl, { left: 100, top: 100, width: 500, height: 400 });
    stubRect(subGroupEl, { left: 140, top: 180, width: 280, height: 220 });
    stubRect(cardEl, { left: 20, top: 20, width: 240, height: 120 });

    // 1. Drag loose Card into nested sub-group `Stay`
    await fireEvent.pointerDown(cardEl, { button: 0, clientX: 50, clientY: 50 });
    await fireEvent.pointerMove(window, { clientX: 220, clientY: 250 });
    await fireEvent.pointerUp(window, { clientX: 220, clientY: 250 });

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards[0].groupId).toBe("g-sub");
    });

    // 2. Attempt to drag parent `Siquijor` into its own descendant `Stay` -> rejected
    const rootHeader = rootGroupEl.querySelector('[data-testid="group-header-g-root"]')!;
    await fireEvent.pointerDown(rootHeader, { button: 0, clientX: 120, clientY: 120 });
    await fireEvent.pointerMove(window, { clientX: 220, clientY: 250 });
    await fireEvent.pointerUp(window, { clientX: 220, clientY: 250 });

    await waitFor(() => {
      expect(
        screen.getByText(/Cannot move a group into itself or its descendants/i)
      ).toBeInTheDocument();
    });
    const groupsAfterCycle = await adapter.vault.listGroups("t1");
    expect(groupsAfterCycle.find((g) => g.id === "g-root")?.parentGroupId).toBeNull();

    // 3. Drag nested sub-group `Stay` out onto empty root Canvas (outside g-root)
    const subHeader = subGroupEl.querySelector('[data-testid="group-header-g-sub"]')!;
    await fireEvent.pointerDown(subHeader, { button: 0, clientX: 180, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 750, clientY: 150 });
    await fireEvent.pointerUp(window, { clientX: 750, clientY: 150 });

    await waitFor(async () => {
      const groups = await adapter.vault.listGroups("t1");
      const sub = groups.find((g) => g.id === "g-sub");
      expect(sub?.parentGroupId).toBeNull();
    });
  });

  it("adjusts top-level Group wrap width via right-edge handle and safely promotes on delete", async () => {
    const adapter = groupScenario({
      initialTrips: [makeTrip({ id: "t1" })],
      initialGroups: [
        makeGroup({
          id: "g-root",
          tripId: "t1",
          title: "Siquijor",
          posX: 100,
          posY: 100,
          wrapWidth: 520,
        }),
        makeGroup({
          id: "g-sub",
          tripId: "t1",
          parentGroupId: "g-root",
          title: "Stay",
          sortOrder: 0,
        }),
      ],
      initialCards: [
        makeCard({
          id: "c1",
          tripId: "t1",
          groupId: "g-sub",
          title: "Coco Grove",
          sortOrder: 0,
        }),
      ],
    });

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByTestId("group-wrap-handle-g-root")).toBeInTheDocument();
    });

    // Resize wrap width via right-edge handle
    const handle = screen.getByTestId("group-wrap-handle-g-root");
    await fireEvent.pointerDown(handle, { button: 0, clientX: 620, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 740, clientY: 200 });
    await fireEvent.pointerUp(window, { clientX: 740, clientY: 200 });

    await waitFor(async () => {
      const groups = await adapter.vault.listGroups("t1");
      expect(groups.find((g) => g.id === "g-root")?.wrapWidth).toBe(640);
    });

    // Select nested group `Stay` and delete it -> promotes `Coco Grove` to `Siquijor`
    const subHeader = document.querySelector('[data-testid="group-header-g-sub"]')!;
    await fireEvent.pointerDown(subHeader, { button: 0, clientX: 150, clientY: 180 });
    await fireEvent.pointerUp(window, { clientX: 150, clientY: 180 });

    await fireEvent.click(screen.getByRole("button", { name: /^Delete$/i }));

    await waitFor(async () => {
      const groups = await adapter.vault.listGroups("t1");
      expect(groups).toHaveLength(1);
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(1);
      expect(cards[0].groupId).toBe("g-root");
    });
  });
});
