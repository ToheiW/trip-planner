import type { Card, Group, GroupColor } from "../domain/types";

export interface GroupColorStyle {
  key: GroupColor;
  label: string;
  containerClass: string;
  swatchClass: string;
}

export const GROUP_COLORS: GroupColorStyle[] = [
  {
    key: "sky",
    label: "Sky",
    containerClass: "bg-sky-50/85 border-sky-200 text-sky-950",
    swatchClass: "bg-sky-300",
  },
  {
    key: "mint",
    label: "Mint",
    containerClass: "bg-emerald-50/85 border-emerald-200 text-emerald-950",
    swatchClass: "bg-emerald-300",
  },
  {
    key: "lavender",
    label: "Lavender",
    containerClass: "bg-violet-50/85 border-violet-200 text-violet-950",
    swatchClass: "bg-violet-300",
  },
  {
    key: "peach",
    label: "Peach",
    containerClass: "bg-orange-50/85 border-orange-200 text-orange-950",
    swatchClass: "bg-orange-300",
  },
  {
    key: "rose",
    label: "Rose",
    containerClass: "bg-rose-50/85 border-rose-200 text-rose-950",
    swatchClass: "bg-rose-300",
  },
  {
    key: "lemon",
    label: "Lemon",
    containerClass: "bg-amber-50/85 border-amber-200 text-amber-950",
    swatchClass: "bg-amber-300",
  },
  {
    key: "sand",
    label: "Sand",
    containerClass: "bg-stone-100/90 border-stone-300 text-stone-900",
    swatchClass: "bg-stone-300",
  },
];

export function getGroupColorStyle(color: string): GroupColorStyle {
  return GROUP_COLORS.find((c) => c.key === color) ?? GROUP_COLORS[0];
}

export type GroupChildItem =
  | { kind: "group"; group: Group }
  | { kind: "card"; card: Card };

export function getGroupChildrenOrdered(
  groupId: string,
  groups: Group[],
  cards: Card[]
): GroupChildItem[] {
  const childGroups = groups
    .filter((g) => g.parentGroupId === groupId)
    .map((group) => ({ kind: "group" as const, group, meta: group }));
  const childCards = cards
    .filter((c) => c.groupId === groupId)
    .map((card) => ({ kind: "card" as const, card, meta: card }));

  return [...childGroups, ...childCards]
    .sort((a, b) => {
      if (a.meta.sortOrder !== b.meta.sortOrder) {
        return a.meta.sortOrder - b.meta.sortOrder;
      }
      if (a.meta.createdAt !== b.meta.createdAt) {
        return a.meta.createdAt.localeCompare(b.meta.createdAt);
      }
      return a.meta.id.localeCompare(b.meta.id);
    })
    .map((entry) =>
      entry.kind === "group"
        ? { kind: "group", group: entry.group }
        : { kind: "card", card: entry.card }
    );
}

/**
 * Returns true if `candidateId` equals `ancestorId` or has `ancestorId` as an ancestor.
 */
export function isGroupDescendant(
  groups: Group[],
  ancestorId: string,
  candidateId: string
): boolean {
  let cursor: string | null = candidateId;
  const visited = new Set<string>();
  while (cursor) {
    if (cursor === ancestorId) return true;
    if (visited.has(cursor)) break;
    visited.add(cursor);
    const current = groups.find((g) => g.id === cursor);
    cursor = current?.parentGroupId ?? null;
  }
  return false;
}

function getDomDepth(el: Element): number {
  let depth = 0;
  let curr: Element | null = el;
  while (curr.parentElement) {
    depth++;
    curr = curr.parentElement;
  }
  return depth;
}

/**
 * Finds the deepest `[data-group-id]` element whose bounding box contains `(clientX, clientY)`.
 * Optionally excludes `excludeGroupId` (used when dragging a group so its own box doesn't shadow
 * when checking root drop, unless a descendant or other group is targeted).
 */
export function findDropTargetGroupId(
  clientX: number,
  clientY: number,
  excludeGroupId?: string | null
): string | null {
  const candidates = Array.from(document.querySelectorAll<HTMLElement>("[data-group-id]"));
  let bestId: string | null = null;
  let bestDepth = -1;

  for (const el of candidates) {
    const gid = el.dataset.groupId;
    if (!gid || gid === excludeGroupId) continue;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) continue;
    const inside =
      clientX >= rect.left &&
      clientX <= rect.right &&
      clientY >= rect.top &&
      clientY <= rect.bottom;
    if (!inside) continue;

    const depth = getDomDepth(el);
    if (depth > bestDepth) {
      bestDepth = depth;
      bestId = gid;
    }
  }

  return bestId;
}

/**
 * Computes the insertion index among direct children of `groupId` based on pointer position.
 * Returns null if no child rects are available (caller/backend appends to end).
 */
export function computeDropTargetIndex(
  groupId: string,
  clientX: number,
  clientY: number,
  draggedItemId: string
): number | null {
  const childEls = Array.from(
    document.querySelectorAll<HTMLElement>(`[data-group-child-of="${groupId}"]`)
  ).filter((el) => el.dataset.childId !== draggedItemId);

  if (childEls.length === 0) return 0;

  let validRectCount = 0;
  for (let i = 0; i < childEls.length; i++) {
    const rect = childEls[i].getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) continue;
    validRectCount++;
    const midX = rect.left + rect.width / 2;
    const midY = rect.top + rect.height / 2;
    if (clientY < rect.top || (clientY <= rect.bottom && clientX < midX) || clientY < midY - rect.height * 0.25) {
      return i;
    }
  }

  return validRectCount > 0 ? childEls.length : null;
}
