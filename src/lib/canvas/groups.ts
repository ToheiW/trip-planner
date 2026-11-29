import type { Group, GroupColor } from "../domain/types";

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
