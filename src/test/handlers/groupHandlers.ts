import type { Card, Group } from "../../lib/domain/types";
import type { VaultHandlers } from "../stubServices";
import { nextId, scenarioMissing, type ScenarioData } from "../scenarioData";

type Child = { kind: "group"; item: Group } | { kind: "card"; item: Card };

function children(data: ScenarioData, groupId: string): Child[] {
  return [
    ...data.groups.filter((group) => group.parentGroupId === groupId).map((item) => ({ kind: "group" as const, item })),
    ...data.cards.filter((card) => card.groupId === groupId).map((item) => ({ kind: "card" as const, item })),
  ].sort((a, b) => a.item.sortOrder - b.item.sortOrder || a.item.createdAt.localeCompare(b.item.createdAt));
}

function reindex(items: Child[]): void { items.forEach((child, index) => { child.item.sortOrder = index; }); }
function reindexGroup(data: ScenarioData, groupId: string): void { reindex(children(data, groupId)); }

export function groupHandlers(data: ScenarioData): VaultHandlers {
  return {
    listGroups: async (tripId) => structuredClone(data.groups.filter((group) => group.tripId === tripId)
      .sort((a, b) => a.sortOrder - b.sortOrder || a.createdAt.localeCompare(b.createdAt))),
    createGroup: async (input) => {
      const now = new Date().toISOString();
      const created: Group = {
        id: nextId(data, "group"), tripId: input.tripId, parentGroupId: input.parentGroupId ?? null,
        title: input.title.trim(), color: input.color?.trim().toLowerCase() || "sky",
        sortOrder: input.parentGroupId ? children(data, input.parentGroupId).length : 0,
        posX: input.posX, posY: input.posY, wrapWidth: input.wrapWidth ?? null,
        createdAt: now, updatedAt: now,
      };
      data.groups.push(created);
      return structuredClone(created);
    },
    updateGroup: async (input) => {
      const index = data.groups.findIndex((group) => group.id === input.id);
      if (index === -1) scenarioMissing("Group", input.id);
      data.groups[index] = {
        ...data.groups[index], title: input.title.trim(), color: input.color.trim().toLowerCase() || "sky",
        updatedAt: new Date().toISOString(),
      };
      return structuredClone(data.groups[index]);
    },
    updateGroupPosition: async (input) => {
      const index = data.groups.findIndex((group) => group.id === input.id);
      if (index === -1) scenarioMissing("Group", input.id);
      data.groups[index] = {
        ...data.groups[index], posX: input.posX, posY: input.posY, updatedAt: new Date().toISOString(),
      };
      return structuredClone(data.groups[index]);
    },
    updateGroupWrapWidth: async (input) => {
      const index = data.groups.findIndex((group) => group.id === input.id);
      if (index === -1) scenarioMissing("Group", input.id);
      data.groups[index] = {
        ...data.groups[index], wrapWidth: input.wrapWidth, updatedAt: new Date().toISOString(),
      };
      return structuredClone(data.groups[index]);
    },
    moveGroup: async (input) => {
      const group = data.groups.find((candidate) => candidate.id === input.groupId) ?? scenarioMissing("Group", input.groupId);
      const previous = group.parentGroupId;
      group.parentGroupId = input.targetParentGroupId;
      group.updatedAt = new Date().toISOString();
      if (previous && previous !== input.targetParentGroupId) reindexGroup(data, previous);
      if (input.targetParentGroupId) {
        const target = children(data, input.targetParentGroupId).filter((child) => !(child.kind === "group" && child.item.id === group.id));
        target.splice(Math.min(input.targetIndex ?? target.length, target.length), 0, { kind: "group", item: group });
        reindex(target);
      } else {
        group.sortOrder = 0;
        if (input.posX != null) group.posX = input.posX;
        if (input.posY != null) group.posY = input.posY;
      }
      return structuredClone(group);
    },
    moveCard: async (input) => {
      const card = data.cards.find((candidate) => candidate.id === input.cardId) ?? scenarioMissing("Card", input.cardId);
      const previous = card.groupId;
      card.groupId = input.targetGroupId;
      card.updatedAt = new Date().toISOString();
      if (previous && previous !== input.targetGroupId) reindexGroup(data, previous);
      if (input.targetGroupId) {
        const target = children(data, input.targetGroupId).filter((child) => !(child.kind === "card" && child.item.id === card.id));
        target.splice(Math.min(input.targetIndex ?? target.length, target.length), 0, { kind: "card", item: card });
        reindex(target);
      } else {
        card.sortOrder = 0;
        if (input.posX != null) card.posX = input.posX;
        if (input.posY != null) card.posY = input.posY;
      }
      return structuredClone(card);
    },
    deleteGroup: async (groupId) => {
      const index = data.groups.findIndex((group) => group.id === groupId);
      if (index === -1) scenarioMissing("Group", groupId);
      const removed = data.groups[index];
      const direct = children(data, groupId);
      if (removed.parentGroupId) {
        for (const child of direct) {
          if (child.kind === "group") child.item.parentGroupId = removed.parentGroupId;
          else child.item.groupId = removed.parentGroupId;
        }
        data.groups.splice(index, 1);
        reindexGroup(data, removed.parentGroupId);
      } else {
        direct.forEach((child, offset) => {
          if (child.kind === "group") child.item.parentGroupId = null;
          else child.item.groupId = null;
          child.item.sortOrder = 0;
          child.item.posX = removed.posX + offset * 28;
          child.item.posY = removed.posY + offset * 28;
        });
        data.groups.splice(index, 1);
      }
    },
  };
}
