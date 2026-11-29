import type { Card } from "../../lib/domain/types";
import type { VaultHandlers } from "../stubServices";
import { nextId, scenarioMissing, type ScenarioData } from "../scenarioData";

function card(data: ScenarioData, id: string): { value: Card; index: number } {
  const index = data.cards.findIndex((candidate) => candidate.id === id);
  if (index === -1) scenarioMissing("Card", id);
  return { value: data.cards[index], index };
}

function text(value: string | null | undefined): string | null {
  return value?.trim() || null;
}

function replace(data: ScenarioData, index: number, value: Card): Card {
  data.cards[index] = value;
  return structuredClone(value);
}

export function canvasHandlers(data: ScenarioData): VaultHandlers {
  return {
    listCards: async (tripId) => structuredClone(data.cards.filter((candidate) => candidate.tripId === tripId)),
    createCard: async (input) => {
      const now = new Date().toISOString();
      const created: Card = {
        id: nextId(data, "card"), tripId: input.tripId, groupId: null, sortOrder: 0,
        title: text(input.title), notes: text(input.notes), sourceUrl: text(input.sourceUrl),
        imagePath: null, imageFit: "fill", posX: input.posX, posY: input.posY,
        width: 240, imageHeight: 160, createdAt: now, updatedAt: now,
      };
      data.cards.push(created);
      return structuredClone(created);
    },
    updateCard: async (input) => {
      const found = card(data, input.id);
      return replace(data, found.index, {
        ...found.value, title: text(input.title), notes: text(input.notes),
        sourceUrl: text(input.sourceUrl), updatedAt: new Date().toISOString(),
      });
    },
    updateCardPosition: async (input) => {
      const found = card(data, input.id);
      return replace(data, found.index, {
        ...found.value, posX: input.posX, posY: input.posY, updatedAt: new Date().toISOString(),
      });
    },
    deleteCard: async (cardId, mode) => {
      const found = card(data, cardId);
      for (const days of data.daysByTrip.values()) for (const day of days) for (const section of day.sections) {
        const linked = section.entries.filter((entry) => entry.cardId === cardId);
        if (mode === "delete_entries") section.entries = section.entries.filter((entry) => entry.cardId !== cardId);
        if (mode === "detach_entries") for (const entry of linked) {
          entry.cardId = null;
          entry.title = found.value.title ?? found.value.sourceUrl ?? "Untitled Card";
          entry.notes = found.value.notes && entry.notes
            ? `${found.value.notes}\n\n${entry.notes}` : found.value.notes ?? entry.notes ?? null;
          entry.linkedCard = null;
        }
        section.entries.forEach((entry, index) => { entry.sortOrder = index; });
      }
      data.cards.splice(found.index, 1);
      if (found.value.imagePath && !data.cards.some((candidate) => candidate.imagePath === found.value.imagePath)) {
        data.storedAssets.delete(found.value.imagePath);
      }
    },
    createCardFromImageBytes: async (input) => {
      const now = new Date().toISOString();
      const imagePath = `assets/${input.tripId}/${nextId(data, "img")}.${input.extension.replace(/^\./, "").toLowerCase() || "png"}`;
      data.storedAssets.set(imagePath, [...input.bytes]);
      const created: Card = {
        id: nextId(data, "card"), tripId: input.tripId, groupId: null, sortOrder: 0,
        title: text(input.title), notes: null, sourceUrl: null, imagePath, imageFit: "fill",
        posX: input.posX, posY: input.posY, width: 240, imageHeight: 160,
        createdAt: now, updatedAt: now,
      };
      data.cards.push(created);
      return structuredClone(created);
    },
    createCardFromImageFile: async (input) => {
      const extension = input.filePath.split(".").pop()?.toLowerCase() || "png";
      return canvasHandlers(data).createCardFromImageBytes!({
        tripId: input.tripId, bytes: [1, 2, 3], extension,
        posX: input.posX, posY: input.posY,
      });
    },
    attachImageBytesToCard: async (input) => {
      const found = card(data, input.cardId);
      const oldPath = found.value.imagePath;
      const imagePath = `assets/${found.value.tripId}/${nextId(data, "img")}.${input.extension.replace(/^\./, "").toLowerCase() || "png"}`;
      data.storedAssets.set(imagePath, [...input.bytes]);
      const updated = replace(data, found.index, {
        ...found.value, imagePath, updatedAt: new Date().toISOString(),
      });
      if (oldPath && !data.cards.some((candidate) => candidate.imagePath === oldPath)) data.storedAssets.delete(oldPath);
      return updated;
    },
    attachImageFileToCard: async (input) => {
      const extension = input.filePath.split(".").pop()?.toLowerCase() || "png";
      return canvasHandlers(data).attachImageBytesToCard!({
        cardId: input.cardId, bytes: [5, 6, 7], extension,
      });
    },
    updateCardImageFit: async (input) => {
      const found = card(data, input.id);
      return replace(data, found.index, {
        ...found.value, imageFit: input.imageFit, updatedAt: new Date().toISOString(),
      });
    },
    updateCardSize: async (input) => {
      const found = card(data, input.id);
      return replace(data, found.index, {
        ...found.value, width: input.width, imageHeight: input.imageHeight,
        updatedAt: new Date().toISOString(),
      });
    },
  };
}
