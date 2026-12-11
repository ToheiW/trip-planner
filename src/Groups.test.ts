import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { createWorkflowScenario } from "./test/workflowScenario";
import type { ScenarioSeed } from "./test/scenarioData";
import type { Card, Group, MoveGroupInput, Trip } from "./lib/domain/types";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "trip-1",
    title: "Siquijor Island",
    startDate: "2026-06-12",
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
    categoryId: null,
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

function groupScenario(seed: ScenarioSeed = {}, vault: Parameters<typeof createWorkflowScenario>[1] = {}) {
  const test = createWorkflowScenario(seed, vault);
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

function stubDynamicTopLevelRect(el: HTMLElement, width: number, height: number) {
  Object.defineProperty(el, "getBoundingClientRect", {
    configurable: true,
    value: () => {
      const left = parseFloat(el.style.left || "0") || 0;
      const top = parseFloat(el.style.top || "0") || 0;
      return {
        left,
        top,
        right: left + width,
        bottom: top + height,
        width,
        height,
        x: left,
        y: top,
        toJSON: () => ({}),
      };
    },
  });
}

function stubDynamicChildRect(
  parentEl: HTMLElement,
  childEl: HTMLElement,
  offsetX: number,
  offsetY: number,
  width: number,
  height: number
) {
  Object.defineProperty(childEl, "getBoundingClientRect", {
    configurable: true,
    value: () => {
      const parentRect = parentEl.getBoundingClientRect();
      const left = parentRect.left + offsetX;
      const top = parentRect.top + offsetY;
      return {
        left,
        top,
        right: left + width,
        bottom: top + height,
        width,
        height,
        x: left,
        y: top,
        toJSON: () => ({}),
      };
    },
  });
}

describe("Nested Auto-Layout Groups", () => {
  it("creates a Group from the toolbar, edits its label and pastel color, and drags it on the Canvas", async () => {
    const adapter = groupScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
    }, {
      createGroup: async (input) => makeGroup({
        id: "created-group", tripId: input.tripId, title: input.title,
        color: input.color ?? "sky", posX: input.posX, posY: input.posY,
      }),
      updateGroup: async (input) => makeGroup({
        id: input.id, tripId: "t1", title: input.title, color: input.color,
      }),
      updateGroupPosition: async (input) => makeGroup({
        id: input.id, tripId: "t1", title: "Siquijor", color: "mint",
        posX: input.posX, posY: input.posY,
      }),
    });

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /\+ Add Group/i })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /\+ Add Group/i }));

    expect(await screen.findByText("New Group")).toBeInTheDocument();

    const editBtn = screen.getByRole("button", { name: /Edit group/i });
    await fireEvent.click(editBtn);

    const titleInput = screen.getByLabelText(/Group Title/i) as HTMLInputElement;
    await fireEvent.input(titleInput, { target: { value: "Siquijor" } });
    await fireEvent.click(screen.getByRole("button", { name: /Color mint/i }));
    await fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    expect(await screen.findByRole("region", { name: "Siquijor" })).toBeInTheDocument();
    expect(adapter.vault.updateGroup).toHaveBeenCalledWith({
      id: "created-group", title: "Siquijor", color: "mint",
    });

    const groupEl = screen.getByTestId("canvas-group");
    await fireEvent.pointerDown(groupEl, { button: 0, clientX: 200, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 320, clientY: 270 });
    await fireEvent.pointerUp(window, { clientX: 320, clientY: 270 });

    await waitFor(() => expect(adapter.vault.updateGroupPosition).toHaveBeenCalled());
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
        makeGroup({
          id: "g-leaf",
          tripId: "t1",
          parentGroupId: "g-sub",
          title: "Beach",
          color: "peach",
          sortOrder: 0,
        }),
      ],
      initialCards: [
        makeCard({ id: "c1", tripId: "t1", title: "Coco Grove", posX: 20, posY: 20 }),
      ],
    }, {
      moveCard: async () => makeCard({ id: "c1", tripId: "t1", groupId: "g-sub" }),
      moveGroup: async (input) => makeGroup({
        id: input.groupId,
        tripId: "t1",
        title: input.groupId === "g-root" ? "Siquijor" : input.groupId === "g-leaf" ? "Beach" : "Stay",
        parentGroupId: input.targetParentGroupId,
      }),
    });
    adapter.vault.listCards = vi.fn().mockResolvedValue([
      makeCard({ id: "c1", tripId: "t1", title: "Coco Grove", groupId: "g-sub" }),
    ]);
    adapter.vault.listGroups = vi.fn()
      .mockResolvedValueOnce([
        makeGroup({ id: "g-root", tripId: "t1", title: "Siquijor" }),
        makeGroup({ id: "g-sub", tripId: "t1", parentGroupId: "g-root", title: "Stay" }),
        makeGroup({ id: "g-leaf", tripId: "t1", parentGroupId: "g-sub", title: "Beach" }),
      ])
      .mockResolvedValue([
        makeGroup({ id: "g-root", tripId: "t1", title: "Siquijor" }),
        makeGroup({ id: "g-sub", tripId: "t1", parentGroupId: null, title: "Stay" }),
        makeGroup({ id: "g-leaf", tripId: "t1", parentGroupId: "g-sub", title: "Beach" }),
      ]);
    const moveGroupSpy = adapter.vault.moveGroup;
    const moveGroup = moveGroupSpy.bind(adapter.vault);
    adapter.vault.moveGroup = async (input: MoveGroupInput): Promise<Group> => {
      if (input.groupId === "g-sub" && input.targetParentGroupId === "g-leaf") {
        throw new Error("Cannot move a group into itself or its descendants");
      }
      return moveGroup(input);
    };

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByText("Siquijor")).toBeInTheDocument();
      expect(screen.getByText("Stay")).toBeInTheDocument();
      expect(screen.getByText("Beach")).toBeInTheDocument();
      expect(screen.getByText("Coco Grove")).toBeInTheDocument();
    });

    const rootGroupEl = document.querySelector('[data-group-id="g-root"]')!;
    const subGroupEl = document.querySelector('[data-group-id="g-sub"]')!;
    const leafGroupEl = document.querySelector('[data-group-id="g-leaf"]')!;
    const cardEl = document.querySelector('[data-card-id="c1"]')!;

    stubRect(rootGroupEl, { left: 100, top: 100, width: 500, height: 420 });
    stubRect(subGroupEl, { left: 140, top: 180, width: 320, height: 260 });
    stubRect(leafGroupEl, { left: 160, top: 260, width: 220, height: 140 });
    stubRect(cardEl, { left: 20, top: 20, width: 240, height: 120 });

    // 1. Drag loose Card into nested sub-group `Stay` (outside `Beach`)
    await fireEvent.pointerDown(cardEl, { button: 0, clientX: 50, clientY: 50 });
    await fireEvent.pointerMove(window, { clientX: 220, clientY: 210 });
    await fireEvent.pointerUp(window, { clientX: 220, clientY: 210 });

    await waitFor(() => expect(adapter.vault.moveCard).toHaveBeenCalledWith(expect.objectContaining({
      cardId: "c1", targetGroupId: "g-sub",
    })));

    // 2. Attempt to drag nested group `Stay` into its own descendant `Beach` -> rejected
    const subHeader = subGroupEl.querySelector('[data-testid="group-header-g-sub"]')!;
    await fireEvent.pointerDown(subHeader, { button: 0, clientX: 180, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 220, clientY: 310 });
    await fireEvent.pointerUp(window, { clientX: 220, clientY: 310 });

    await waitFor(() => {
      expect(
        screen.getByText(/Cannot move a group into itself or its descendants/i)
      ).toBeInTheDocument();
    });
    // 3. Drag nested sub-group `Stay` out onto empty root Canvas (outside g-root)
    await fireEvent.pointerDown(subHeader, { button: 0, clientX: 180, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 750, clientY: 150 });
    await fireEvent.pointerUp(window, { clientX: 750, clientY: 150 });

    await waitFor(() => expect(moveGroupSpy).toHaveBeenCalledWith(expect.objectContaining({
      groupId: "g-sub", targetParentGroupId: null,
    })));
  });

  it("drags top-level and nested groups without false self-nesting errors", async () => {
    const adapter = groupScenario(
      {
        initialTrips: [makeTrip({ id: "t1", title: "Shaoguan" })],
        initialGroups: [
          makeGroup({ id: "g-go", tripId: "t1", title: "Places to Go", posX: 100, posY: 100 }),
          makeGroup({
            id: "g-go-sub",
            tripId: "t1",
            parentGroupId: "g-go",
            title: "Day 1",
            color: "lemon",
            posX: 0,
            posY: 0,
          }),
          makeGroup({
            id: "g-stay",
            tripId: "t1",
            title: "Places to Stay",
            color: "mint",
            posX: 700,
            posY: 100,
          }),
        ],
      },
      {
        updateGroupPosition: async (input) =>
          makeGroup({
            id: input.id,
            tripId: "t1",
            title: input.id === "g-go" ? "Places to Go" : "Places to Stay",
            posX: input.posX,
            posY: input.posY,
          }),
        moveGroup: async (input) =>
          makeGroup({
            id: input.groupId,
            tripId: "t1",
            title: input.groupId === "g-go-sub" ? "Day 1" : "Places to Go",
            parentGroupId: input.targetParentGroupId,
          }),
      }
    );

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByText("Places to Go")).toBeInTheDocument();
      expect(screen.getByText("Day 1")).toBeInTheDocument();
      expect(screen.getByText("Places to Stay")).toBeInTheDocument();
    });

    const goEl = document.querySelector('[data-group-id="g-go"]') as HTMLElement;
    const goSubEl = document.querySelector('[data-group-id="g-go-sub"]') as HTMLElement;
    const stayEl = document.querySelector('[data-group-id="g-stay"]') as HTMLElement;

    stubDynamicTopLevelRect(goEl, 500, 420);
    stubDynamicChildRect(goEl, goSubEl, 16, 50, 280, 200);
    stubDynamicTopLevelRect(stayEl, 500, 420);

    // 1. Drag top-level group downward across where its own child was rendered -> repositions cleanly
    const goHeader = goEl.querySelector('[data-testid="group-header-g-go"]')!;
    await fireEvent.pointerDown(goHeader, { button: 0, clientX: 150, clientY: 120 });
    await fireEvent.pointerMove(window, { clientX: 150, clientY: 190 });
    expect(screen.queryByText(/Can't nest inside itself/i)).not.toBeInTheDocument();
    await fireEvent.pointerUp(window, { clientX: 150, clientY: 190 });

    await waitFor(() => {
      expect(adapter.vault.updateGroupPosition).toHaveBeenCalledWith({
        id: "g-go",
        posX: 100,
        posY: 170,
      });
    });
    expect(
      screen.queryByText(/Cannot move a group into itself or its descendants/i)
    ).not.toBeInTheDocument();

    // 2. Drag nested sub-group slightly inside its own bounds -> stays in parent without self-nesting error
    const subHeader = goSubEl.querySelector('[data-testid="group-header-g-go-sub"]')!;
    await fireEvent.pointerDown(subHeader, { button: 0, clientX: 150, clientY: 240 });
    await fireEvent.pointerMove(window, { clientX: 170, clientY: 255 });
    expect(screen.queryByText(/Can't nest inside itself/i)).not.toBeInTheDocument();
    await fireEvent.pointerUp(window, { clientX: 170, clientY: 255 });

    await waitFor(() => {
      expect(adapter.vault.moveGroup).toHaveBeenCalledWith(
        expect.objectContaining({
          groupId: "g-go-sub",
          targetParentGroupId: "g-go",
        })
      );
    });

    // 3. Drag earlier top-level group onto later top-level group across multiple pointer moves -> nests into target
    await fireEvent.pointerDown(goHeader, { button: 0, clientX: 150, clientY: 190 });
    await fireEvent.pointerMove(window, { clientX: 800, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 810, clientY: 205 });
    expect(screen.queryByText(/Can't nest inside itself/i)).not.toBeInTheDocument();
    await fireEvent.pointerUp(window, { clientX: 810, clientY: 205 });

    await waitFor(() => {
      expect(adapter.vault.moveGroup).toHaveBeenCalledWith(
        expect.objectContaining({
          groupId: "g-go",
          targetParentGroupId: "g-stay",
        })
      );
    });
    expect(
      screen.queryByText(/Cannot move a group into itself or its descendants/i)
    ).not.toBeInTheDocument();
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
    }, {
      updateGroupWrapWidth: async (input) => makeGroup({
        id: input.id, tripId: "t1", title: "Siquijor", wrapWidth: input.wrapWidth,
      }),
      deleteGroup: async () => undefined,
    });
    adapter.vault.listGroups = vi.fn().mockResolvedValue([
      makeGroup({ id: "g-root", tripId: "t1", title: "Siquijor", wrapWidth: 640 }),
    ]);
    adapter.vault.listCards = vi.fn().mockResolvedValue([
      makeCard({ id: "c1", tripId: "t1", groupId: "g-root", title: "Coco Grove" }),
    ]);

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByTestId("group-wrap-handle-g-root")).toBeInTheDocument();
    });

    // Resize wrap width via right-edge handle
    const handle = screen.getByTestId("group-wrap-handle-g-root");
    await fireEvent.pointerDown(handle, { button: 0, clientX: 620, clientY: 200 });
    await fireEvent.pointerMove(window, { clientX: 740, clientY: 200 });
    await fireEvent.pointerUp(window, { clientX: 740, clientY: 200 });

    await waitFor(() => expect(adapter.vault.updateGroupWrapWidth).toHaveBeenCalledWith({
      id: "g-root", wrapWidth: 640,
    }));

    // Select nested group `Stay` and delete it -> promotes `Coco Grove` to `Siquijor`
    const subHeader = document.querySelector('[data-testid="group-header-g-sub"]')!;
    await fireEvent.pointerDown(subHeader, { button: 0, clientX: 150, clientY: 180 });
    await fireEvent.pointerUp(window, { clientX: 150, clientY: 180 });

    await fireEvent.click(screen.getByRole("button", { name: /^Delete$/i }));

    await waitFor(() => expect(screen.queryByText("Stay")).not.toBeInTheDocument());
    expect(adapter.vault.deleteGroup).toHaveBeenCalledWith("g-sub");
    expect(screen.getByText("Coco Grove")).toBeInTheDocument();
  });
});
