import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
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

function makeCard(overrides: Partial<Card> = {}): Card {
  return {
    id: "card-1",
    tripId: "trip-1",
    groupId: null,
    sortOrder: 0,
    title: "Coco Grove Beach Resort",
    notes: "Beachfront cottages",
    sourceUrl: "https://www.cocogrovebeachresort.com",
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

function canvasScenario(seed: ScenarioSeed = {}) {
  const test = createWorkflowScenario(seed, ["trips", "canvas", "desktop"]);
  return Object.assign(test.services, { test });
}

describe("Canvas and Text/Link Cards", () => {
  it("renders canvas toolbar and creates a blank Card when clicking + Add Card", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
    });

    render(App, { props: { adapter } });

    await waitFor(() => {
      expect(screen.getByRole("button", { name: /\+ Add Card/i })).toBeInTheDocument();
    });
    expect(screen.getByRole("button", { name: /Zoom In/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Zoom Out/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Fit All/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Delete$/i })).toBeDisabled();

    await fireEvent.click(screen.getByRole("button", { name: /\+ Add Card/i }));

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(1);
    });

    expect(screen.getByText(/Empty Card/i)).toBeInTheDocument();
  });

  it("routes Cmd+V on empty Canvas for URLs and plain text, while respecting focused inputs", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
      clipboardText: "https://www.airbnb.com/rooms/42",
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByTestId("canvas-surface")).toBeInTheDocument();
    });

    // Cmd+V with URL spawns a link Card with domain-derived title
    await fireEvent.keyDown(window, { key: "v", metaKey: true });

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(1);
      expect(cards[0].sourceUrl).toBe("https://www.airbnb.com/rooms/42");
      expect(cards[0].title).toBe("airbnb.com");
    });

    // Cmd+V with plain text spawns a text-note Card
    adapter.test.data.clipboardText = "Bring reef-safe sunscreen and dry bag";
    await fireEvent.keyDown(window, { key: "v", metaKey: true });

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(2);
      expect(cards[1].notes).toBe("Bring reef-safe sunscreen and dry bag");
      expect(cards[1].sourceUrl).toBeNull();
    });

    // Cmd+V while an input is focused must NOT spawn a Card
    await fireEvent.click(screen.getByRole("button", { name: /\+ New Trip/i }));
    const titleInput = screen.getByLabelText(/Trip Title/i);
    titleInput.focus();
    await fireEvent.keyDown(titleInput, { key: "v", metaKey: true });

    const cardsAfterInputPaste = await adapter.vault.listCards("t1");
    expect(cardsAfterInputPaste).toHaveLength(2);
  });

  it("opens inline editing on double-click or Edit button, saves Card fields, and opens source URL", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", cameraInitialized: true })],
      initialCards: [
        makeCard({
          id: "c1",
          tripId: "t1",
          title: "Coco Grove",
          notes: "Nice beach",
          sourceUrl: "https://www.cocogrovebeachresort.com",
        }),
      ],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByText("Coco Grove")).toBeInTheDocument();
    });

    // Clicking source URL calls adapter.openExternalUrl
    const urlBtn = screen.getByRole("button", { name: /cocogrovebeachresort\.com/i });
    await fireEvent.click(urlBtn);
    expect(adapter.test.log.openedUrls).toEqual(["https://www.cocogrovebeachresort.com"]);

    // Clicking Edit button opens inline editor
    await fireEvent.click(screen.getByRole("button", { name: /Edit card/i }));
    const titleInput = screen.getByLabelText(/Card Title/i) as HTMLInputElement;
    const notesInput = screen.getByLabelText(/Card Notes/i) as HTMLTextAreaElement;
    const urlInput = screen.getByLabelText(/Source URL/i) as HTMLInputElement;

    await fireEvent.input(titleInput, { target: { value: "Coco Grove Resort" } });
    await fireEvent.input(notesInput, { target: { value: "Book beachfront cottage" } });
    await fireEvent.input(urlInput, { target: { value: "https://cocogrove.example.com" } });
    await fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(screen.getByText("Coco Grove Resort")).toBeInTheDocument();
      expect(screen.getByText("Book beachfront cottage")).toBeInTheDocument();
    });

    const cards = await adapter.vault.listCards("t1");
    expect(cards[0].title).toBe("Coco Grove Resort");
    expect(cards[0].sourceUrl).toBe("https://cocogrove.example.com");

    // Double-clicking the card also opens edit mode
    await fireEvent.dblClick(screen.getByTestId("canvas-card"));
    expect(screen.getByLabelText(/Card Title/i)).toBeInTheDocument();
  });

  it("selects, drags to reposition, and deletes Cards via toolbar or Backspace/Delete key", async () => {
    const adapter = canvasScenario({
      initialTrips: [
        makeTrip({
          id: "t1",
          title: "Siquijor",
          cameraX: 0,
          cameraY: 0,
          cameraZoom: 1,
          cameraInitialized: true,
        }),
      ],
      initialCards: [
        makeCard({ id: "c1", tripId: "t1", title: "Card One", posX: 100, posY: 100 }),
        makeCard({ id: "c2", tripId: "t1", title: "Card Two", posX: 400, posY: 100 }),
      ],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByText("Card One")).toBeInTheDocument();
      expect(screen.getByText("Card Two")).toBeInTheDocument();
    });

    const cardEls = screen.getAllByTestId("canvas-card");
    const firstCard = cardEls[0];

    // Drag first card by (+75, +40)
    await fireEvent.pointerDown(firstCard, { pointerId: 1, clientX: 120, clientY: 120, button: 0 });
    await fireEvent.pointerMove(window, { pointerId: 1, clientX: 195, clientY: 160 });
    await fireEvent.pointerUp(window, { pointerId: 1, clientX: 195, clientY: 160 });

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards[0].posX).toBe(175);
      expect(cards[0].posY).toBe(140);
    });

    // Delete first card via toolbar Delete button
    const deleteBtn = screen.getByRole("button", { name: /^Delete$/i });
    expect(deleteBtn).not.toBeDisabled();
    await fireEvent.click(deleteBtn);

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(1);
      expect(cards[0].id).toBe("c2");
    });

    // Select second card and delete via Backspace key
    await fireEvent.pointerDown(screen.getByTestId("canvas-card"), {
      pointerId: 2,
      clientX: 410,
      clientY: 110,
      button: 0,
    });
    await fireEvent.pointerUp(window, { pointerId: 2, clientX: 410, clientY: 110 });

    await fireEvent.keyDown(window, { key: "Backspace" });

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(0);
    });
  });

  it("supports two-finger wheel pan, ctrlKey pinch-to-zoom, and per-Trip camera persistence", async () => {
    const adapter = canvasScenario({
      initialTrips: [
        makeTrip({ id: "t1", title: "Trip One", cameraInitialized: false }),
        makeTrip({
          id: "t2",
          title: "Trip Two",
          cameraX: 250,
          cameraY: -90,
          cameraZoom: 1.5,
          cameraInitialized: true,
        }),
      ],
      initialCards: [
        makeCard({ id: "c1", tripId: "t1", title: "Alpha", posX: 0, posY: 0 }),
        makeCard({ id: "c2", tripId: "t2", title: "Beta", posX: 50, posY: 50 }),
      ],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByText("Alpha")).toBeInTheDocument();
    });

    const viewport = screen.getByTestId("canvas-surface");
    const world = screen.getByTestId("canvas-world");

    // Two-finger pan via wheel
    const beforeTransform = world.style.transform;
    await fireEvent.wheel(viewport, { deltaX: 40, deltaY: 60, ctrlKey: false });
    expect(world.style.transform).not.toBe(beforeTransform);

    // Pinch-to-zoom via wheel + ctrlKey
    const zoomBefore = screen.getByTestId("zoom-indicator").textContent;
    await fireEvent.wheel(viewport, { deltaY: -20, ctrlKey: true, clientX: 200, clientY: 200 });
    expect(screen.getByTestId("zoom-indicator").textContent).not.toBe(zoomBefore);

    // Toolbar Zoom In
    const afterPinchZoom = screen.getByTestId("zoom-indicator").textContent;
    await fireEvent.click(screen.getByRole("button", { name: /Zoom In/i }));
    expect(screen.getByTestId("zoom-indicator").textContent).not.toBe(afterPinchZoom);

    const savedT1Transform = screen.getByTestId("canvas-world").style.transform;
    const savedT1Zoom = screen.getByTestId("zoom-indicator").textContent;

    // Switch to Trip Two -> restores Trip Two's persisted camera (150%, 250px, -90px)
    await fireEvent.click(screen.getByRole("button", { name: /Trip Two/i }));
    await waitFor(() => {
      expect(screen.getByText("Beta")).toBeInTheDocument();
    });
    expect(screen.getByTestId("zoom-indicator")).toHaveTextContent("150%");
    expect(screen.getByTestId("canvas-world").style.transform).toContain(
      "translate3d(250px, -90px, 0) scale(1.5)"
    );

    // Switch back to Trip One -> restores Trip One's persisted pan & zoom
    await fireEvent.click(screen.getByRole("button", { name: /Trip One/i }));
    await waitFor(() => {
      expect(screen.getByText("Alpha")).toBeInTheDocument();
    });
    expect(screen.getByTestId("zoom-indicator")).toBeInTheDocument();
    expect(screen.getByTestId("zoom-indicator").textContent).toBe(savedT1Zoom);
    expect(screen.getByTestId("canvas-world").style.transform).toBe(savedT1Transform);
  });

  it("pastes clipboard image onto empty Canvas vs. attaches image or URL onto selected Card", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
      clipboardImage: { bytes: [137, 80, 78, 71], extension: "png" },
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByTestId("canvas-surface")).toBeInTheDocument();
    });

    // Cmd+V on empty Canvas with clipboard image spawns normalized image Card
    await fireEvent.keyDown(window, { key: "v", metaKey: true });

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(1);
      expect(cards[0].imagePath).toMatch(/^assets\/t1\/.+\.png$/);
      expect(cards[0].width).toBe(240);
      expect(cards[0].imageHeight).toBe(160);
      expect(cards[0].imageFit).toBe("fill");
    });

    const firstImgPath = (await adapter.vault.listCards("t1"))[0].imagePath!;
    expect(adapter.test.data.storedAssets.has(firstImgPath)).toBe(true);

    // Newly spawned Card is selected -> Cmd+V with URL attaches sourceUrl to selected Card
    adapter.test.data.clipboardImage = null;
    adapter.test.data.clipboardText = "https://www.instagram.com/p/siquijor123";
    await fireEvent.keyDown(window, { key: "v", metaKey: true });

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(1);
      expect(cards[0].sourceUrl).toBe("https://www.instagram.com/p/siquijor123");
    });

    // Cmd+V with new clipboard image while Card is selected replaces image and cleans up old asset
    adapter.test.data.clipboardImage = { bytes: [1, 2, 3], extension: "jpg" };
    await fireEvent.keyDown(window, { key: "v", metaKey: true });

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(1);
      expect(cards[0].imagePath).not.toBe(firstImgPath);
      expect(cards[0].imagePath).toMatch(/\.jpg$/);
      expect(adapter.test.data.storedAssets.has(firstImgPath)).toBe(false);
    });
  });

  it("imports images via toolbar file picker and Card editor file picker", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
      pickedImageFiles: ["/Users/traveler/Downloads/lagoon.png", "/Users/traveler/Downloads/cafe.jpg"],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Import Images/i })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /Import Images/i }));

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards).toHaveLength(2);
      expect(cards[0].imagePath).toMatch(/\.png$/);
      expect(cards[1].imagePath).toMatch(/\.jpg$/);
    });

    // Open editor on first Card and replace its image via editor file picker
    adapter.test.data.pickedImageFiles = ["/Users/traveler/Downloads/updated.webp"];
    const editButtons = screen.getAllByRole("button", { name: /Edit card/i });
    await fireEvent.click(editButtons[0]);

    const replaceBtn = screen.getByRole("button", { name: /Replace Image/i });
    await fireEvent.click(replaceBtn);

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards[0].imagePath).toMatch(/\.webp$/);
    });
  });

  it("toggles Fill/Fit on image Cards, opens/closes Lightbox, and persists manual corner resize", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", cameraInitialized: true })],
      initialCards: [
        makeCard({
          id: "img-1",
          tripId: "t1",
          title: "Cambugahay Falls",
          imagePath: "assets/t1/falls.png",
          imageFit: "fill",
          width: 240,
          imageHeight: 160,
        }),
      ],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByAltText("Cambugahay Falls")).toBeInTheDocument();
    });

    const img = screen.getByAltText("Cambugahay Falls");
    expect(img.className).toContain("object-cover");

    // Toggle Fill -> Fit
    const fitToggle = screen.getByRole("button", { name: /Toggle image fit/i });
    expect(fitToggle).toHaveTextContent("Fill");
    await fireEvent.click(fitToggle);

    await waitFor(async () => {
      expect(fitToggle).toHaveTextContent("Fit");
      expect(img.className).toContain("object-contain");
      const cards = await adapter.vault.listCards("t1");
      expect(cards[0].imageFit).toBe("fit");
    });

    // Click image to open Lightbox, dismiss with Escape
    await fireEvent.click(img);
    expect(screen.getByRole("dialog", { name: /Image Lightbox/i })).toBeInTheDocument();

    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Image Lightbox/i })).not.toBeInTheDocument();
    });

    // Re-open Lightbox and dismiss by clicking outside (backdrop)
    await fireEvent.click(img);
    const lightbox = screen.getByRole("dialog", { name: /Image Lightbox/i });
    await fireEvent.click(lightbox);
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Image Lightbox/i })).not.toBeInTheDocument();
    });

    // Manual corner resize handle
    const handle = screen.getByTestId("card-resize-handle");
    await fireEvent.pointerDown(handle, { button: 0, clientX: 240, clientY: 160 });
    await fireEvent.pointerMove(window, { clientX: 340, clientY: 220 });
    await fireEvent.pointerUp(window);

    await waitFor(async () => {
      const cards = await adapter.vault.listCards("t1");
      expect(cards[0].width).toBe(340);
      expect(cards[0].imageHeight).toBe(220);
    });
  });

  it("does not dismiss card or group edit mode on pointerdown inside the edit form", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor", cameraInitialized: true })],
      initialCards: [
        makeCard({
          id: "c1",
          tripId: "t1",
          title: "Coco Grove",
          notes: "Nice beach",
        }),
      ],
    });

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByText("Coco Grove")).toBeInTheDocument();
    });

    const editBtn = screen.getByRole("button", { name: /Edit card/i });
    await fireEvent.pointerDown(editBtn, { button: 0 });
    await fireEvent.click(editBtn);

    const titleInput = screen.getByLabelText(/Card Title/i) as HTMLInputElement;
    const notesInput = screen.getByLabelText(/Card Notes/i) as HTMLTextAreaElement;
    const saveBtn = screen.getByRole("button", { name: /^Save$/i });

    // Real pointerdown on inputs/buttons inside edit form must not bubble to canvas viewport
    await fireEvent.pointerDown(titleInput, { button: 0 });
    expect(screen.getByLabelText(/Card Title/i)).toBeInTheDocument();

    await fireEvent.pointerDown(notesInput, { button: 0 });
    expect(screen.getByLabelText(/Card Notes/i)).toBeInTheDocument();

    await fireEvent.input(titleInput, { target: { value: "Coco Grove Updated" } });
    await fireEvent.pointerDown(saveBtn, { button: 0 });
    expect(screen.getByLabelText(/Card Title/i)).toBeInTheDocument();
    await fireEvent.click(saveBtn);

    await waitFor(() => {
      expect(screen.getByText("Coco Grove Updated")).toBeInTheDocument();
    });
  });
});
