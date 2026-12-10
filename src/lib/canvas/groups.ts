import type { Group, GroupColor } from "../domain/types";

export interface GroupColorStyle {
  key: GroupColor;
  label: string;
  containerClass: string;
  nestedContainerClass: string;
  mutedTextClass: string;
  actionClass: string;
  emptyBorderClass: string;
  handleClass: string;
  badgeClass: string;
  swatchClass: string;
  swatchCheckClass: string;
}

export const GROUP_COLORS: GroupColorStyle[] = [
  {
    key: "sky",
    label: "Sky",
    containerClass: "bg-sky-50/90 border-sky-200/90 text-sky-950",
    nestedContainerClass: "bg-white/65 border-sky-300/80 text-sky-950",
    mutedTextClass: "text-sky-800",
    actionClass: "text-sky-800 hover:text-sky-950 hover:bg-sky-200/50",
    emptyBorderClass: "border-sky-300/80",
    handleClass: "bg-sky-400/70 group-hover/handle:bg-sky-600",
    badgeClass: "bg-sky-200/60 text-sky-900",
    swatchClass: "bg-sky-300 border-sky-400/60",
    swatchCheckClass: "text-sky-950",
  },
  {
    key: "mint",
    label: "Mint",
    containerClass: "bg-emerald-50/90 border-emerald-200/90 text-emerald-950",
    nestedContainerClass: "bg-white/65 border-emerald-300/80 text-emerald-950",
    mutedTextClass: "text-emerald-800",
    actionClass: "text-emerald-800 hover:text-emerald-950 hover:bg-emerald-200/50",
    emptyBorderClass: "border-emerald-300/80",
    handleClass: "bg-emerald-400/70 group-hover/handle:bg-emerald-600",
    badgeClass: "bg-emerald-200/60 text-emerald-900",
    swatchClass: "bg-emerald-300 border-emerald-400/60",
    swatchCheckClass: "text-emerald-950",
  },
  {
    key: "lavender",
    label: "Lavender",
    containerClass: "bg-violet-50/90 border-violet-200/90 text-violet-950",
    nestedContainerClass: "bg-white/65 border-violet-300/80 text-violet-950",
    mutedTextClass: "text-violet-800",
    actionClass: "text-violet-800 hover:text-violet-950 hover:bg-violet-200/50",
    emptyBorderClass: "border-violet-300/80",
    handleClass: "bg-violet-400/70 group-hover/handle:bg-violet-600",
    badgeClass: "bg-violet-200/60 text-violet-900",
    swatchClass: "bg-violet-300 border-violet-400/60",
    swatchCheckClass: "text-violet-950",
  },
  {
    key: "peach",
    label: "Peach",
    containerClass: "bg-orange-50/90 border-orange-200/90 text-orange-950",
    nestedContainerClass: "bg-white/65 border-orange-300/80 text-orange-950",
    mutedTextClass: "text-orange-800",
    actionClass: "text-orange-800 hover:text-orange-950 hover:bg-orange-200/50",
    emptyBorderClass: "border-orange-300/80",
    handleClass: "bg-orange-400/70 group-hover/handle:bg-orange-600",
    badgeClass: "bg-orange-200/60 text-orange-900",
    swatchClass: "bg-orange-300 border-orange-400/60",
    swatchCheckClass: "text-orange-950",
  },
  {
    key: "rose",
    label: "Rose",
    containerClass: "bg-rose-50/90 border-rose-200/90 text-rose-950",
    nestedContainerClass: "bg-white/65 border-rose-300/80 text-rose-950",
    mutedTextClass: "text-rose-800",
    actionClass: "text-rose-800 hover:text-rose-950 hover:bg-rose-200/50",
    emptyBorderClass: "border-rose-300/80",
    handleClass: "bg-rose-400/70 group-hover/handle:bg-rose-600",
    badgeClass: "bg-rose-200/60 text-rose-900",
    swatchClass: "bg-rose-300 border-rose-400/60",
    swatchCheckClass: "text-rose-950",
  },
  {
    key: "lemon",
    label: "Lemon",
    containerClass: "bg-amber-50/90 border-amber-200/90 text-amber-950",
    nestedContainerClass: "bg-white/65 border-amber-300/80 text-amber-950",
    mutedTextClass: "text-amber-900",
    actionClass: "text-amber-900 hover:text-amber-950 hover:bg-amber-200/50",
    emptyBorderClass: "border-amber-300/80",
    handleClass: "bg-amber-500/70 group-hover/handle:bg-amber-700",
    badgeClass: "bg-amber-200/70 text-amber-950",
    swatchClass: "bg-amber-300 border-amber-400/60",
    swatchCheckClass: "text-amber-950",
  },
  {
    key: "sand",
    label: "Sand",
    containerClass: "bg-stone-100/90 border-stone-300/90 text-stone-900",
    nestedContainerClass: "bg-white/70 border-stone-300 text-stone-900",
    mutedTextClass: "text-stone-700",
    actionClass: "text-stone-700 hover:text-stone-950 hover:bg-stone-200/70",
    emptyBorderClass: "border-stone-300",
    handleClass: "bg-stone-400/70 group-hover/handle:bg-stone-600",
    badgeClass: "bg-stone-200/80 text-stone-800",
    swatchClass: "bg-stone-300 border-stone-400/60",
    swatchCheckClass: "text-stone-900",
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
