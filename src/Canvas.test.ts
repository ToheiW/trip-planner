import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { createWorkflowScenario } from "./test/workflowScenario";
import type { ScenarioSeed } from "./test/scenarioData";
import type { Card, Trip } from "./lib/domain/types";

function makeTrip(overrides: Partial<Trip> = {}): Trip {
  return {
    id: "trip-1",
    title: "Siquijor Island",
    startDate: "2026-06-12",
    currency: "CNY", budgetMinor: null, cameraX: 0,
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
    categoryId: null,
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

function canvasScenario(seed: ScenarioSeed = {}, vault: Parameters<typeof createWorkflowScenario>[1] = {}) {
  const test = createWorkflowScenario(seed, vault);
  return Object.assign(test.services, { test });
}

describe("Canvas and Text/Link Cards", () => {
  it("renders canvas toolbar and creates a blank Card when clicking + Add Card", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
    }, {
      createCard: async (input) => makeCard({ id: "created-card", ...input }),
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

    expect(await screen.findByText(/Empty Card/i)).toBeInTheDocument();
    expect(adapter.vault.createCard).toHaveBeenCalledWith(expect.objectContaining({ tripId: "t1" }));
  });

  it("routes Cmd+V on empty Canvas for URLs and plain text, while respecting focused inputs", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
      clipboardText: "https://www.airbnb.com/rooms/42",
    }, {
      createCard: async (input) => makeCard({ id: `created-${input.sourceUrl ? "url" : "text"}`, ...input }),
    });

    adapter.desktop.readClipboardText = vi.fn()
      .mockResolvedValueOnce("https://www.airbnb.com/rooms/42")
      .mockResolvedValueOnce("Bring reef-safe sunscreen and dry bag");
    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByTestId("canvas-surface")).toBeInTheDocument();
    });

    // Cmd+V with URL spawns a link Card with domain-derived title
    await fireEvent.keyDown(window, { key: "v", metaKey: true });

    await waitFor(() => expect(adapter.vault.createCard).toHaveBeenCalledWith(expect.objectContaining({
      sourceUrl: "https://www.airbnb.com/rooms/42", title: "airbnb.com",
    })));

    // Cmd+V with plain text spawns a text-note Card
    await fireEvent.keyDown(window, { key: "v", metaKey: true });
    await waitFor(() => expect(adapter.vault.createCard).toHaveBeenCalledWith(expect.objectContaining({
      notes: "Bring reef-safe sunscreen and dry bag", sourceUrl: null,
    })));

    // Cmd+V while an input is focused must NOT spawn a Card
    await fireEvent.click(screen.getByRole("button", { name: /\+ New Trip/i }));
    const titleInput = screen.getByLabelText(/Trip Title/i);
    titleInput.focus();
    await fireEvent.keyDown(titleInput, { key: "v", metaKey: true });

    expect(adapter.vault.createCard).toHaveBeenCalledTimes(2);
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
    }, {
      updateCard: async (input) => makeCard({
        id: input.id, tripId: "t1", title: input.title, notes: input.notes, sourceUrl: input.sourceUrl,
      }),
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

    expect(adapter.vault.updateCard).toHaveBeenCalledWith({
      id: "c1", title: "Coco Grove Resort", notes: "Book beachfront cottage",
      sourceUrl: "https://cocogrove.example.com",
    });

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
    }, {
      updateCardPosition: async (input) => makeCard({
        id: input.id, tripId: "t1", title: input.id === "c1" ? "Card One" : "Card Two",
        posX: input.posX, posY: input.posY,
      }),
      deleteCard: async () => undefined,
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

    await waitFor(() => expect(adapter.vault.updateCardPosition).toHaveBeenCalledWith({
      id: "c1", posX: 175, posY: 140,
    }));

    // Delete first card via toolbar Delete button
    const deleteBtn = screen.getByRole("button", { name: /^Delete$/i });
    expect(deleteBtn).not.toBeDisabled();
    await fireEvent.click(deleteBtn);

    await waitFor(() => expect(screen.queryByText("Card One")).not.toBeInTheDocument());
    expect(adapter.vault.deleteCard).toHaveBeenCalledWith("c1", undefined);

    // Select second card and delete via Backspace key
    await fireEvent.pointerDown(screen.getByTestId("canvas-card"), {
      pointerId: 2,
      clientX: 410,
      clientY: 110,
      button: 0,
    });
    await fireEvent.pointerUp(window, { pointerId: 2, clientX: 410, clientY: 110 });

    await fireEvent.keyDown(window, { key: "Backspace" });

    await waitFor(() => expect(screen.queryByText("Card Two")).not.toBeInTheDocument());
    expect(adapter.vault.deleteCard).toHaveBeenCalledWith("c2", undefined);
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
    }, {
      updateTripCamera: async (input) => makeTrip({
        id: input.tripId, title: input.tripId === "t1" ? "Trip One" : "Trip Two",
        cameraX: input.cameraX, cameraY: input.cameraY,
        cameraZoom: input.cameraZoom, cameraInitialized: true,
      }),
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

  it("routes clipboard image and URL responses for empty and selected Cards", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
      clipboardImage: { bytes: [137, 80, 78, 71], extension: "png" },
    }, {
      createCardFromImageBytes: async (input) => makeCard({
        id: "clipboard-card", tripId: input.tripId,
        imagePath: `assets/${input.tripId}/clipboard.${input.extension}`,
        posX: input.posX, posY: input.posY,
      }),
      updateCard: async (input) => makeCard({ tripId: "t1", ...input }),
      attachImageBytesToCard: async (input) => makeCard({
        id: input.cardId, tripId: "t1", imagePath: `assets/t1/replacement.${input.extension}`,
      }),
    });

    adapter.desktop.readClipboardImage = vi.fn()
      .mockResolvedValueOnce({ bytes: [137, 80, 78, 71], extension: "png" })
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ bytes: [1, 2, 3], extension: "jpg" });
    adapter.desktop.readClipboardText = vi.fn().mockResolvedValueOnce("https://www.instagram.com/p/siquijor123");
    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByTestId("canvas-surface")).toBeInTheDocument();
    });

    // Cmd+V on empty Canvas with clipboard image spawns normalized image Card
    await fireEvent.keyDown(window, { key: "v", metaKey: true });

    await waitFor(() => expect(adapter.vault.createCardFromImageBytes).toHaveBeenCalledWith(expect.objectContaining({
      tripId: "t1", bytes: [137, 80, 78, 71], extension: "png",
    })));

    // Newly spawned Card is selected -> Cmd+V with URL attaches sourceUrl to selected Card
    await fireEvent.keyDown(window, { key: "v", metaKey: true });
    await waitFor(() => expect(adapter.vault.updateCard).toHaveBeenCalledWith(expect.objectContaining({
      sourceUrl: "https://www.instagram.com/p/siquijor123",
    })));

    // Cmd+V with new clipboard image while Card is selected replaces image and cleans up old asset
    await fireEvent.keyDown(window, { key: "v", metaKey: true });
    await waitFor(() => expect(adapter.vault.attachImageBytesToCard).toHaveBeenCalledWith(expect.objectContaining({
      bytes: [1, 2, 3], extension: "jpg",
    })));
  });

  it("imports images via toolbar file picker and Card editor file picker", async () => {
    const adapter = canvasScenario({
      initialTrips: [makeTrip({ id: "t1", title: "Siquijor" })],
      pickedImageFiles: ["/Users/traveler/Downloads/lagoon.png", "/Users/traveler/Downloads/cafe.jpg"],
    }, {
      createCardFromImageFile: async (input) => makeCard({
        id: input.filePath.includes("lagoon") ? "lagoon" : "cafe", tripId: input.tripId,
        imagePath: `assets/t1/${input.filePath.split("/").pop()}`,
        posX: input.posX, posY: input.posY,
      }),
      attachImageFileToCard: async (input) => makeCard({
        id: input.cardId, tripId: "t1", imagePath: "assets/t1/updated.webp",
      }),
    });

    adapter.desktop.pickImageFiles = vi.fn()
      .mockResolvedValueOnce(["/Users/traveler/Downloads/lagoon.png", "/Users/traveler/Downloads/cafe.jpg"])
      .mockResolvedValueOnce(["/Users/traveler/Downloads/updated.webp"]);
    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Import Images/i })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: /Import Images/i }));

    await waitFor(() => expect(adapter.vault.createCardFromImageFile).toHaveBeenCalledTimes(2));

    // Open editor on first Card and replace its image via editor file picker
    const editButtons = screen.getAllByRole("button", { name: /Edit card/i });
    await fireEvent.click(editButtons[0]);

    const replaceBtn = screen.getByRole("button", { name: /Replace Image/i });
    await fireEvent.click(replaceBtn);

    await waitFor(() => expect(adapter.vault.attachImageFileToCard).toHaveBeenCalledWith(expect.objectContaining({
      filePath: "/Users/traveler/Downloads/updated.webp",
    })));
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
    }, {
      updateCardImageFit: async (input) => makeCard({
        id: input.id, tripId: "t1", title: "Cambugahay Falls",
        imagePath: "assets/t1/falls.png", imageFit: input.imageFit,
      }),
      updateCardSize: async (input) => makeCard({
        id: input.id, tripId: "t1", title: "Cambugahay Falls",
        imagePath: "assets/t1/falls.png", imageFit: "fit",
        width: input.width, imageHeight: input.imageHeight,
      }),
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

    await waitFor(() => {
      expect(fitToggle).toHaveTextContent("Fit");
      expect(img.className).toContain("object-contain");
    });
    expect(adapter.vault.updateCardImageFit).toHaveBeenCalledWith({ id: "img-1", imageFit: "fit" });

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

    await waitFor(() => expect(adapter.vault.updateCardSize).toHaveBeenCalledWith({
      id: "img-1", width: 340, imageHeight: 220,
    }));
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
    }, {
      updateCard: async (input) => makeCard({ tripId: "t1", ...input }),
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

  it("allows Space+drag and middle-mouse pan over schedule grip and schedule popover and overrides child cursors", async () => {
    const adapter = canvasScenario(
      {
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
          makeCard({
            id: "c1",
            tripId: "t1",
            title: "Coco Grove",
            posX: 100,
            posY: 120,
          }),
        ],
      },
      {
        updateTripCamera: async (input) =>
          makeTrip({
            id: input.tripId,
            title: "Siquijor",
            cameraX: input.cameraX,
            cameraY: input.cameraY,
            cameraZoom: input.cameraZoom,
            cameraInitialized: true,
          }),
      }
    );

    render(App, { props: { adapter } });
    await waitFor(() => {
      expect(screen.getByText("Coco Grove")).toBeInTheDocument();
    });

    const surface = screen.getByTestId("canvas-surface");
    const world = screen.getByTestId("canvas-world");
    const editCardBtn = screen.getByRole("button", { name: /Edit card/i });

    // Legacy cross-pane schedule-grip button is removed now that Schedule is a full-width tab
    expect(screen.queryByTestId("schedule-grip")).not.toBeInTheDocument();

    // 1. Holding Space sets grab cursor and descendant override on Canvas surface
    await fireEvent.keyDown(window, { key: " ", code: "Space" });
    expect(surface.className).toContain("cursor-grab");
    expect(surface.className).toContain("**:cursor-grab!");

    // 2. Space+left-drag over Card header controls pans Canvas without triggering card edit or drag
    await fireEvent.pointerDown(editCardBtn, { button: 0, clientX: 100, clientY: 100 });
    expect(surface.className).toContain("cursor-grabbing");
    expect(surface.className).toContain("**:cursor-grabbing!");

    await fireEvent.pointerMove(window, { clientX: 160, clientY: 140 });
    expect(world.style.transform).toContain("translate3d(60px, 40px, 0)");

    await fireEvent.pointerUp(window, { clientX: 160, clientY: 140 });
    await waitFor(() =>
      expect(adapter.vault.updateTripCamera).toHaveBeenLastCalledWith({
        tripId: "t1",
        cameraX: 60,
        cameraY: 40,
        cameraZoom: 1,
      })
    );

    // Releasing Space removes grab cursor classes
    await fireEvent.keyUp(window, { key: " ", code: "Space" });
    expect(surface.className).not.toContain("cursor-grab");
    expect(surface.className).not.toContain("**:cursor-grab!");

    // 3. Middle-mouse drag over Card controls pans Canvas cleanly
    await fireEvent.pointerDown(editCardBtn, { button: 1, clientX: 200, clientY: 200 });
    expect(surface.className).toContain("cursor-grabbing");
    expect(surface.className).toContain("**:cursor-grabbing!");
    await fireEvent.pointerMove(window, { clientX: 170, clientY: 180 });
    expect(world.style.transform).toContain("translate3d(30px, 20px, 0)");
    await fireEvent.pointerUp(window, { clientX: 170, clientY: 180 });

    // 4. Open schedule popover: Space+drag and middle-mouse drag over popover form pan Canvas
    await fireEvent.click(screen.getByRole("button", { name: /Add to Schedule/i }));
    const popoverForm = screen.getByLabelText(/Schedule target/i).closest("form")!;
    expect(popoverForm).toBeInTheDocument();

    // Space+left-drag on popover form
    await fireEvent.keyDown(window, { key: " ", code: "Space" });
    await fireEvent.pointerDown(popoverForm, { button: 0, clientX: 100, clientY: 100 });
    await fireEvent.pointerMove(window, { clientX: 145, clientY: 125 });
    expect(world.style.transform).toContain("translate3d(75px, 45px, 0)");
    await fireEvent.pointerUp(window, { clientX: 145, clientY: 125 });
    await fireEvent.keyUp(window, { key: " ", code: "Space" });

    // Middle-mouse drag on popover form
    await fireEvent.pointerDown(popoverForm, { button: 1, clientX: 100, clientY: 100 });
    await fireEvent.pointerMove(window, { clientX: 80, clientY: 70 });
    expect(world.style.transform).toContain("translate3d(55px, 15px, 0)");
    await fireEvent.pointerUp(window, { clientX: 80, clientY: 70 });

    expect(adapter.vault.updateCardPosition).not.toHaveBeenCalled();
  });

  it("displays Card Price pills, quick Price popover (exact, range, Free, Clear, validation, Escape focus restore), and inline edit form pricing", async () => {
    const adapter = canvasScenario(
      {
        initialTrips: [makeTrip({ id: "t1", title: "Chengdu", currency: "CNY", cameraInitialized: true })],
        initialCards: [
          makeCard({
            id: "c1",
            tripId: "t1",
            title: "Panda Base",
            priceMinMinor: null,
            priceMaxMinor: null,
          }),
          makeCard({
            id: "c2",
            tripId: "t1",
            title: "People's Park",
            priceMinMinor: 0,
            priceMaxMinor: 0,
          }),
        ],
      },
      {
        updateCardPrice: async (input) =>
          makeCard({
            id: input.cardId,
            tripId: "t1",
            title: input.cardId === "c1" ? "Panda Base" : "People's Park",
            priceMinMinor: input.priceMinMinor,
            priceMaxMinor: input.priceMaxMinor,
          }),
        updateCard: async (input) =>
          makeCard({
            id: input.id,
            tripId: "t1",
            title: input.title,
            notes: input.notes,
            sourceUrl: input.sourceUrl,
            priceMinMinor: input.priceMinMinor ?? null,
            priceMaxMinor: input.priceMaxMinor ?? null,
          }),
      }
    );

    render(App, { props: { adapter } });
    await screen.findByText("Panda Base");

    // Priced Free card displays quiet Free pill; unpriced card reveals + Price trigger
    const freePill = screen.getByRole("button", { name: /^Price: Free$/i });
    expect(freePill).toHaveTextContent("Free");
    const addPriceBtn = screen.getByRole("button", { name: /^\+ Price$/i });

    // Open quick Price popover on unpriced card -> enter only Min -> saves exact min == max
    await fireEvent.click(addPriceBtn);
    let popover = screen.getByRole("dialog", { name: /Edit price/i });
    expect(within(popover).queryByRole("button", { name: /^Clear$/i })).not.toBeInTheDocument();

    // Validation: Max < Min
    await fireEvent.input(within(popover).getByLabelText(/^Min$/i), { target: { value: "500" } });
    await fireEvent.input(within(popover).getByLabelText(/^Max/i), { target: { value: "200" } });
    await fireEvent.click(within(popover).getByRole("button", { name: /^Save$/i }));
    expect(within(popover).getByRole("alert")).toHaveTextContent(/greater than or equal/i);
    expect(adapter.vault.updateCardPrice).not.toHaveBeenCalled();

    // Validation: negative amount
    await fireEvent.input(within(popover).getByLabelText(/^Min$/i), { target: { value: "-10" } });
    await fireEvent.input(within(popover).getByLabelText(/^Max/i), { target: { value: "" } });
    await fireEvent.click(within(popover).getByRole("button", { name: /^Save$/i }));
    expect(within(popover).getByRole("alert")).toHaveTextContent(/negative/i);

    // Save exact amount (only Min entered)
    await fireEvent.input(within(popover).getByLabelText(/^Min$/i), { target: { value: "480" } });
    await fireEvent.click(within(popover).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(adapter.vault.updateCardPrice).toHaveBeenCalledWith({
        cardId: "c1",
        priceMinMinor: 48000,
        priceMaxMinor: 48000,
      });
    });
    const exactPill = await screen.findByRole("button", { name: /^Price: ¥480$/i });
    expect(exactPill).toHaveTextContent("¥480");

    // Re-open via Price pill -> shows Clear, enter Max to save range
    await fireEvent.click(exactPill);
    popover = screen.getByRole("dialog", { name: /Edit price/i });
    expect((within(popover).getByLabelText(/^Min$/i) as HTMLInputElement).value).toBe("480");
    expect((within(popover).getByLabelText(/^Max/i) as HTMLInputElement).value).toBe("");
    await fireEvent.input(within(popover).getByLabelText(/^Max/i), { target: { value: "650.50" } });
    await fireEvent.click(within(popover).getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(adapter.vault.updateCardPrice).toHaveBeenLastCalledWith({
        cardId: "c1",
        priceMinMinor: 48000,
        priceMaxMinor: 65050,
      });
    });
    const rangePill = await screen.findByRole("button", { name: /^Price: ¥480 to ¥650\.50$/i });
    expect(rangePill).toHaveTextContent("¥480–¥650.50");

    // Escape dismisses popover and restores focus to trigger
    await fireEvent.click(rangePill);
    expect(screen.getByRole("dialog", { name: /Edit price/i })).toBeInTheDocument();
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Edit price/i })).not.toBeInTheDocument();
    });
    expect(document.activeElement).toBe(rangePill);

    // One-click Free and Clear actions
    await fireEvent.click(rangePill);
    popover = screen.getByRole("dialog", { name: /Edit price/i });
    await fireEvent.click(within(popover).getByRole("button", { name: /^Clear$/i }));
    await waitFor(() => {
      expect(adapter.vault.updateCardPrice).toHaveBeenLastCalledWith({
        cardId: "c1",
        priceMinMinor: null,
        priceMaxMinor: null,
      });
    });
    const restoredAddPrice = await screen.findByRole("button", { name: /^\+ Price$/i });
    await fireEvent.click(restoredAddPrice);
    popover = screen.getByRole("dialog", { name: /Edit price/i });
    await fireEvent.click(within(popover).getByRole("button", { name: /^Free$/i }));
    await waitFor(() => {
      expect(adapter.vault.updateCardPrice).toHaveBeenLastCalledWith({
        cardId: "c1",
        priceMinMinor: 0,
        priceMaxMinor: 0,
      });
    });

    // Full inline Card edit form supports setting and clearing Price
    const editButtons = screen.getAllByRole("button", { name: /Edit card/i });
    await fireEvent.click(editButtons[0]);
    const minEdit = screen.getByLabelText(/Min price/i) as HTMLInputElement;
    const maxEdit = screen.getByLabelText(/Max price/i) as HTMLInputElement;
    expect(minEdit.value).toBe("0");
    await fireEvent.input(minEdit, { target: { value: "120" } });
    await fireEvent.input(maxEdit, { target: { value: "180" } });
    await fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(adapter.vault.updateCard).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "c1",
          priceMinMinor: 12000,
          priceMaxMinor: 18000,
        })
      );
    });
    expect(await screen.findByRole("button", { name: /^Price: ¥120 to ¥180$/i })).toBeInTheDocument();
  });

  it("defers external vault-changed reloads while a Card quick Price popover is open", async () => {
    const trip = makeTrip({ id: "t1", title: "Chengdu", currency: "CNY", cameraInitialized: true });
    const card = makeCard({ id: "c1", tripId: "t1", title: "Teahouse" });
    const listeners: Array<() => void> = [];
    const test = createWorkflowScenario(
      { initialTrips: [trip], initialCards: [card] },
      {
        listTrips: async () => [trip],
        getTripSnapshot: async () => ({
          cards: [card],
          groups: [],
          categories: [],
          scheduleDays: [],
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
      }
    );
    const adapter = test.services;

    render(App, { props: { adapter } });
    await screen.findByText("Teahouse");
    vi.mocked(adapter.vault.listTrips).mockClear();

    await fireEvent.click(screen.getByRole("button", { name: /^\+ Price$/i }));
    const popover = screen.getByRole("dialog", { name: /Edit price/i });
    const minInput = within(popover).getByLabelText(/^Min$/i) as HTMLInputElement;
    await fireEvent.input(minInput, { target: { value: "350" } });

    // External change arrives while popover is open -> must be deferred
    for (const emit of listeners) emit();
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();
    expect(minInput.value).toBe("350");

    // Closing popover flushes deferred reload
    await fireEvent.click(within(popover).getByRole("button", { name: /^Cancel$/i }));
    await waitFor(() => {
      expect(adapter.vault.listTrips).toHaveBeenCalled();
    });
  });

  it("supports inline Location search, coordinate paste, auto-filling empty Card title, Open in Maps, Clear, Escape focus restore, and full edit form", async () => {
    const trip = makeTrip({ id: "t1", title: "Tokyo", cameraInitialized: true });
    let currentCard = makeCard({
      id: "c1",
      tripId: "t1",
      title: null,
      notes: "Photo spot",
      sourceUrl: null,
      location: null,
    });

    const test = createWorkflowScenario(
      { initialTrips: [trip], initialCards: [currentCard] },
      {
        updateCard: async (input) => {
          currentCard = {
            ...currentCard,
            title: input.title,
            notes: input.notes,
            sourceUrl: input.sourceUrl,
            location: input.location !== undefined ? input.location : currentCard.location,
          };
          return currentCard;
        },
        updateCardLocation: async (input) => {
          currentCard = { ...currentCard, location: input.location };
          return currentCard;
        },
      },
      {},
      {},
      {
        searchLocations: async (query) =>
          query.toLowerCase().includes("senso")
            ? [
                {
                  name: "Senso-ji Temple",
                  address: "2-3-1 Asakusa, Taito, Tokyo",
                  latitude: 35.7148,
                  longitude: 139.7967,
                },
              ]
            : [],
      },
    );
    const adapter = test.services;

    render(App, { props: { adapter } });
    await screen.findByText("Photo spot");

    // Open LocationPopover via + Location button
    const addLocBtn = screen.getByRole("button", { name: /^\+ Location$/i });
    await fireEvent.click(addLocBtn);
    const popover = screen.getByRole("dialog", { name: /Edit location/i });
    const searchInput = within(popover).getByRole("combobox");

    // Search via MapKit and pick result -> auto-fills empty Card title
    await fireEvent.input(searchInput, { target: { value: "Senso" } });
    const option = await within(popover).findByRole("option", { name: /Senso-ji Temple/i });
    await fireEvent.click(option);

    await waitFor(() => {
      expect(adapter.vault.updateCard).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "c1",
          title: "Senso-ji Temple",
          location: expect.objectContaining({
            name: "Senso-ji Temple",
            latitude: 35.7148,
            longitude: 139.7967,
          }),
        }),
      );
    });

    // Open in Maps button inside popover opens Apple Maps URL
    await fireEvent.click(within(popover).getByRole("button", { name: /Open in Maps/i }));
    expect(test.log.openedUrls[0]).toContain("https://maps.apple.com/?ll=35.714800,139.796700");

    // Escape closes popover and restores focus to the Location pill trigger
    await fireEvent.keyDown(popover, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Edit location/i })).not.toBeInTheDocument();
    });
    const locPill = screen.getByRole("button", { name: /^Location: Senso-ji Temple$/i });
    expect(document.activeElement).toBe(locPill);

    // Re-open, paste raw coordinates, then Clear
    await fireEvent.click(locPill);
    const reopened = screen.getByRole("dialog", { name: /Edit location/i });
    await fireEvent.input(within(reopened).getByRole("combobox"), {
      target: { value: "35.6586, 139.7454" },
    });
    const coordOption = await within(reopened).findByRole("option", {
      name: /Use coordinates \(35\.6586, 139\.7454\)/i,
    });
    await fireEvent.click(coordOption);

    await waitFor(() => {
      expect(adapter.vault.updateCardLocation).toHaveBeenCalledWith({
        cardId: "c1",
        location: expect.objectContaining({
          latitude: 35.6586,
          longitude: 139.7454,
        }),
      });
    });

    await fireEvent.click(within(reopened).getByRole("button", { name: /^Clear$/i }));
    await waitFor(() => {
      expect(adapter.vault.updateCardLocation).toHaveBeenLastCalledWith({
        cardId: "c1",
        location: null,
      });
    });
    await fireEvent.keyDown(reopened, { key: "Escape" });

    // Full inline edit form also edits Location
    await fireEvent.click(screen.getByRole("button", { name: /Edit card/i }));
    const editLocInput = screen.getByLabelText(/^Location$/i);
    await fireEvent.input(editLocInput, { target: { value: "35.6762, 139.6503" } });
    const editCoordOption = await screen.findByRole("option", {
      name: /Use coordinates \(35\.6762, 139\.6503\)/i,
    });
    await fireEvent.click(editCoordOption);
    await fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(adapter.vault.updateCard).toHaveBeenLastCalledWith(
        expect.objectContaining({
          id: "c1",
          location: expect.objectContaining({
            latitude: 35.6762,
            longitude: 139.6503,
          }),
        }),
      );
    });
  });

  it("defers external vault-changed reloads while a Card LocationPopover is open", async () => {
    const trip = makeTrip({ id: "t1", title: "Tokyo", cameraInitialized: true });
    const card = makeCard({ id: "c1", tripId: "t1", title: "Ramen Shop", location: null });
    const listeners: Array<() => void> = [];
    const test = createWorkflowScenario(
      { initialTrips: [trip], initialCards: [card] },
      {
        listTrips: async () => [trip],
        getTripSnapshot: async () => ({
          cards: [card],
          groups: [],
          categories: [],
          scheduleDays: [],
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
    const adapter = test.services;

    render(App, { props: { adapter } });
    await screen.findByText("Ramen Shop");
    vi.mocked(adapter.vault.listTrips).mockClear();

    await fireEvent.click(screen.getByRole("button", { name: /^\+ Location$/i }));
    const popover = screen.getByRole("dialog", { name: /Edit location/i });

    for (const emit of listeners) emit();
    await Promise.resolve();
    await Promise.resolve();
    expect(adapter.vault.listTrips).not.toHaveBeenCalled();

    await fireEvent.keyDown(popover, { key: "Escape" });
    await waitFor(() => {
      expect(adapter.vault.listTrips).toHaveBeenCalled();
    });
  });

  it("shows anchor chip, Origin tag, relative distances (routed/estimate/same-spot), mode switcher, and Category spotlight anchor", async () => {
    let trip = makeTrip({
      id: "t1",
      title: "Tokyo",
      defaultTravelMode: "driving",
      distanceUnit: "km",
      cameraInitialized: true,
    });
    const stayCat = {
      id: "cat-stay",
      tripId: "t1",
      name: "Places to Stay",
      color: "sky",
      sortOrder: 0,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };
    const eatCat = {
      id: "cat-eat",
      tripId: "t1",
      name: "Places to Eat",
      color: "mint",
      sortOrder: 1,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    };

    const hotel = makeCard({
      id: "c-hotel",
      tripId: "t1",
      categoryId: "cat-stay",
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
    const sushi = makeCard({
      id: "c-sushi",
      tripId: "t1",
      categoryId: "cat-eat",
      title: "Tsukiji Sushi",
      posX: 340,
      posY: 40,
      location: {
        name: "Tsukiji Market",
        address: "Chuo, Tokyo",
        latitude: 35.6655,
        longitude: 139.7708,
      },
    });
    const lobbyCafe = makeCard({
      id: "c-cafe",
      tripId: "t1",
      categoryId: "cat-eat",
      title: "Lobby Coffee",
      posX: 640,
      posY: 40,
      location: {
        name: "Granbell Cafe",
        address: "Shinjuku, Tokyo",
        latitude: 35.69385,
        longitude: 139.70345,
      },
    });
    const packingNote = makeCard({
      id: "c-note",
      tripId: "t1",
      categoryId: null,
      title: "Packing List",
      posX: 40,
      posY: 280,
      location: null,
    });

    const test = createWorkflowScenario(
      {
        initialTrips: [trip],
        initialCards: [hotel, sushi, lobbyCafe, packingNote],
        initialCategories: [stayCat, eatCat],
      },
      {
        updateTrip: async (input) => {
          trip = {
            ...trip,
            defaultTravelMode: input.defaultTravelMode ?? trip.defaultTravelMode,
            distanceUnit: input.distanceUnit ?? trip.distanceUnit,
          };
          return trip;
        },
        getTripScheduleDays: async () => [],
      },
      {},
      {},
      {
        resolveRoute: async (query) => ({
          originLatE5: Math.round(query.originLat * 100_000),
          originLngE5: Math.round(query.originLng * 100_000),
          destLatE5: Math.round(query.destLat * 100_000),
          destLngE5: Math.round(query.destLng * 100_000),
          travelMode: query.travelMode,
          distanceMeters: query.travelMode === "walking" ? 7400 : 8200,
          durationSeconds: query.travelMode === "walking" ? 5400 : 1260,
          source: "mapkit",
          fetchedAt: "2026-01-01T00:00:00Z",
        }),
      },
    );
    const adapter = test.services;

    render(App, { props: { adapter } });
    await screen.findByText("Shinjuku Hotel");

    // No distance badges when nothing is selected
    expect(screen.queryByTestId("card-distance-badge")).not.toBeInTheDocument();
    expect(screen.queryByTestId("canvas-anchor-chip")).not.toBeInTheDocument();

    // Activate Category spotlight filter for "Places to Eat" (dims hotel)
    const filterGroup = screen.getByRole("group", { name: /Filter by category/i });
    await fireEvent.click(within(filterGroup).getByRole("button", { name: /Places to Eat/i }));

    // Select dimmed hotel Card as anchor
    const hotelEl = screen.getByText("Shinjuku Hotel").closest("article")!;
    await fireEvent.pointerDown(hotelEl, { button: 0, clientX: 60, clientY: 60 });
    await fireEvent.pointerUp(window, { button: 0, clientX: 60, clientY: 60 });

    // Toolbar shows Atlas Teal anchor chip and hotel shows Origin tag
    expect(screen.getByTestId("canvas-anchor-chip")).toHaveTextContent("From Shinjuku Hotel");
    expect(within(hotelEl).getByTestId("card-origin-tag")).toHaveTextContent("Origin");

    // Unlocated Card omits distance badge
    const noteEl = screen.getByText("Packing List").closest("article")!;
    expect(within(noteEl).queryByTestId("card-distance-badge")).not.toBeInTheDocument();

    // Lobby Coffee (< 50 m) shows Same spot
    const cafeEl = screen.getByText("Lobby Coffee").closest("article")!;
    expect(within(cafeEl).getByTestId("card-distance-badge")).toHaveTextContent("Same spot");

    // Tsukiji Sushi starts as straight-line estimate, then upgrades to routed Driving time
    const sushiEl = screen.getByText("Tsukiji Sushi").closest("article")!;
    await waitFor(() => {
      expect(within(sushiEl).getByTestId("card-distance-badge")).toHaveTextContent("21 min · 8.2 km");
    });

    // Switch Travel Mode in CanvasToolbar to Walking -> updates Trip & refreshes distance
    const modeGroup = screen.getByRole("group", { name: /Travel mode/i });
    const walkingBtn = within(modeGroup).getByRole("button", { name: /^Walking$/i });
    await fireEvent.click(walkingBtn);

    await waitFor(() => {
      expect(adapter.vault.updateTrip).toHaveBeenCalledWith(
        expect.objectContaining({ defaultTravelMode: "walking" }),
      );
    });
    await waitFor(() => {
      expect(within(sushiEl).getByTestId("card-distance-badge")).toHaveTextContent("1h 30m · 7.4 km");
    });

    // Selecting unlocated Card hides distance badges and anchor chip
    await fireEvent.pointerDown(noteEl, { button: 0, clientX: 60, clientY: 300 });
    await fireEvent.pointerUp(window, { button: 0, clientX: 60, clientY: 300 });
    expect(screen.queryByTestId("card-distance-badge")).not.toBeInTheDocument();
    expect(screen.queryByTestId("canvas-anchor-chip")).not.toBeInTheDocument();
  });

  it("prioritizes viewport-visible Cards before offscreen Cards when queueing route resolutions", async () => {
    const trip = makeTrip({
      id: "t1",
      title: "Kyoto",
      defaultTravelMode: "driving",
      distanceUnit: "km",
      cameraX: 0,
      cameraY: 0,
      cameraZoom: 1,
      cameraInitialized: true,
    });
    const anchor = makeCard({
      id: "c-anchor",
      tripId: "t1",
      title: "Kyoto Station",
      posX: 50,
      posY: 50,
      location: { name: "Kyoto Station", address: null, latitude: 34.9858, longitude: 135.7588 },
    });
    const offscreen = makeCard({
      id: "c-offscreen",
      tripId: "t1",
      title: "Far Offscreen Shrine",
      posX: 4000,
      posY: 4000,
      location: { name: "Arashiyama", address: null, latitude: 35.0094, longitude: 135.6668 },
    });
    const visible = makeCard({
      id: "c-visible",
      tripId: "t1",
      title: "Visible Temple",
      posX: 350,
      posY: 80,
      location: { name: "Kiyomizu-dera", address: null, latitude: 34.9949, longitude: 135.785 },
    });

    const resolvedDestLats: number[] = [];
    const test = createWorkflowScenario(
      { initialTrips: [trip], initialCards: [anchor, offscreen, visible] },
      {},
      {},
      {},
      {
        resolveRoute: async (query) => {
          resolvedDestLats.push(query.destLat);
          return {
            originLatE5: Math.round(query.originLat * 100_000),
            originLngE5: Math.round(query.originLng * 100_000),
            destLatE5: Math.round(query.destLat * 100_000),
            destLngE5: Math.round(query.destLng * 100_000),
            travelMode: query.travelMode,
            distanceMeters: 3000,
            durationSeconds: 600,
            source: "mapkit",
            fetchedAt: "2026-01-01T00:00:00Z",
          };
        },
      },
    );

    render(App, { props: { adapter: test.services } });
    const anchorHeading = await screen.findByRole("heading", { name: "Kyoto Station" });

    const surface = screen.getByTestId("canvas-surface");
    vi.spyOn(surface, "getBoundingClientRect").mockReturnValue({
      x: 0,
      y: 0,
      left: 0,
      top: 0,
      right: 1000,
      bottom: 700,
      width: 1000,
      height: 700,
      toJSON: () => ({}),
    });

    const anchorEl = anchorHeading.closest("article")!;
    await fireEvent.pointerDown(anchorEl, { button: 0, clientX: 80, clientY: 80 });
    await fireEvent.pointerUp(window, { button: 0, clientX: 80, clientY: 80 });

    await waitFor(() => {
      expect(resolvedDestLats).toHaveLength(2);
    });
    // Visible card (34.9949) must be resolved ahead of offscreen card (35.0094)
    expect(resolvedDestLats[0]).toBeCloseTo(34.9949, 4);
    expect(resolvedDestLats[1]).toBeCloseTo(35.0094, 4);
  });

  it("clears selected anchor and hides relative distances on Escape, and closes LocationPopover when clicking another Card", async () => {
    const trip = makeTrip({ id: "t1", title: "Tokyo", cameraInitialized: true });
    const cardA = makeCard({
      id: "c-a",
      tripId: "t1",
      title: "Shinjuku Hotel",
      posX: 40,
      posY: 40,
      location: { name: "Shinjuku", address: null, latitude: 35.6938, longitude: 139.7034 },
    });
    const cardB = makeCard({
      id: "c-b",
      tripId: "t1",
      title: "Asakusa Shrine",
      posX: 340,
      posY: 40,
      location: { name: "Asakusa", address: null, latitude: 35.7148, longitude: 139.7967 },
    });

    const test = createWorkflowScenario({
      initialTrips: [trip],
      initialCards: [cardA, cardB],
    });
    render(App, { props: { adapter: test.services } });
    await screen.findByRole("heading", { name: "Shinjuku Hotel" });

    const cardAEl = screen.getByRole("heading", { name: "Shinjuku Hotel" }).closest("article")!;
    const cardBEl = screen.getByRole("heading", { name: "Asakusa Shrine" }).closest("article")!;

    // Select Card A -> anchor chip and distance badge on Card B appear
    await fireEvent.pointerDown(cardAEl, { button: 0, clientX: 60, clientY: 60 });
    await fireEvent.pointerUp(window, { button: 0, clientX: 60, clientY: 60 });
    expect(screen.getByTestId("canvas-anchor-chip")).toHaveTextContent("From Shinjuku Hotel");
    expect(within(cardBEl).getByTestId("card-distance-badge")).toBeInTheDocument();

    // Open LocationPopover on Card A -> clicking Card B must close Card A's popover
    await fireEvent.click(within(cardAEl).getByRole("button", { name: /^Location: Shinjuku$/i }));
    expect(screen.getByRole("dialog", { name: /Edit location/i })).toBeInTheDocument();

    await fireEvent.pointerDown(cardBEl, { button: 0, clientX: 360, clientY: 60 });
    await fireEvent.pointerUp(window, { button: 0, clientX: 360, clientY: 60 });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /Edit location/i })).not.toBeInTheDocument();
    });
    expect(screen.getByTestId("canvas-anchor-chip")).toHaveTextContent("From Asakusa Shrine");

    // Pressing Escape on Canvas clears selection and hides relative distance badges
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByTestId("canvas-anchor-chip")).not.toBeInTheDocument();
      expect(screen.queryByTestId("card-distance-badge")).not.toBeInTheDocument();
    });
  });

  it("hydrates cached routes in a batch on anchor select and cancels stale Canvas route queries when switching or clearing anchor", async () => {
    const trip = makeTrip({
      id: "t1",
      title: "Kyoto",
      defaultTravelMode: "driving",
      distanceUnit: "km",
      cameraInitialized: true,
    });
    const cardA = makeCard({
      id: "c-a",
      tripId: "t1",
      title: "Stop A",
      posX: 40,
      posY: 40,
      location: { name: "A", address: null, latitude: 35.0, longitude: 135.75 },
    });
    const cardB = makeCard({
      id: "c-b",
      tripId: "t1",
      title: "Stop B",
      posX: 340,
      posY: 40,
      location: { name: "B", address: null, latitude: 35.02, longitude: 135.78 },
    });

    const getCachedRoutes = vi.fn(async (queries) =>
      queries
        .filter((q: { originLat: number }) => Math.abs(q.originLat - 35.02) < 0.001)
        .map((q: { originLat: number; originLng: number; destLat: number; destLng: number; travelMode: "driving" | "transit" | "walking" }) => ({
          originLatE5: Math.round(q.originLat * 100_000),
          originLngE5: Math.round(q.originLng * 100_000),
          destLatE5: Math.round(q.destLat * 100_000),
          destLngE5: Math.round(q.destLng * 100_000),
          travelMode: q.travelMode,
          distanceMeters: 4100,
          durationSeconds: 660, // 11 min
          source: "cache" as const,
          fetchedAt: "2026-01-01T00:00:00Z",
        })),
    );
    const resolveRoute = vi.fn(async (q) => ({
      originLatE5: Math.round(q.originLat * 100_000),
      originLngE5: Math.round(q.originLng * 100_000),
      destLatE5: Math.round(q.destLat * 100_000),
      destLngE5: Math.round(q.destLng * 100_000),
      travelMode: q.travelMode,
      distanceMeters: 5000,
      durationSeconds: 900,
      source: "mapkit" as const,
      fetchedAt: "2026-01-01T00:00:00Z",
    }));

    const test = createWorkflowScenario(
      { initialTrips: [trip], initialCards: [cardA, cardB] },
      {},
      {},
      {},
      { getCachedRoutes, resolveRoute },
    );
    render(App, { props: { adapter: test.services } });
    await screen.findByRole("heading", { name: "Stop A" });

    const cardAEl = screen.getByRole("heading", { name: "Stop A" }).closest("article")!;
    const cardBEl = screen.getByRole("heading", { name: "Stop B" }).closest("article")!;

    // Select Stop A (uncached), then immediately switch to Stop B (cached) within the 200ms debounce
    await fireEvent.pointerDown(cardAEl, { button: 0, clientX: 60, clientY: 60 });
    await fireEvent.pointerUp(window, { button: 0, clientX: 60, clientY: 60 });

    await fireEvent.pointerDown(cardBEl, { button: 0, clientX: 360, clientY: 60 });
    await fireEvent.pointerUp(window, { button: 0, clientX: 360, clientY: 60 });

    // Batch cache hydration immediately populates Stop A's badge from Stop B without calling resolveRoute
    await waitFor(() => {
      expect(within(cardAEl).getByTestId("card-distance-badge")).toHaveTextContent("11 min · 4.1 km");
    });

    // Wait past the 200ms debounce -> stale Stop A -> Stop B query must have been cancelled
    await new Promise((r) => setTimeout(r, 260));
    expect(getCachedRoutes).toHaveBeenCalled();
    expect(resolveRoute).not.toHaveBeenCalled();
  });
});
