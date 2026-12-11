import type { CategoryColor } from "./types";

export interface CategoryColorStyle {
  key: CategoryColor;
  label: string;
  pillClass: string;
  pillHoverClass: string;
  activeChipClass: string;
  dotClass: string;
  swatchClass: string;
  swatchCheckClass: string;
}

export const DEFAULT_CATEGORY_SEEDS: ReadonlyArray<{
  name: string;
  color: CategoryColor;
}> = [
  { name: "Places to Go", color: "sky" },
  { name: "Places to Eat", color: "peach" },
  { name: "Places to Stay", color: "lavender" },
];

/**
 * Shared 7-color pastel Category palette for Canvas pills, toolbar filter chips,
 * Schedule tiles, and inline pickers. Every pill uses hue-tinted ink (>= 4.5:1
 * contrast against its pastel fill) and a crisp full border distinct from Group frames.
 */
export const CATEGORY_COLORS: CategoryColorStyle[] = [
  {
    key: "sky",
    label: "Sky",
    pillClass: "bg-sky-50 border-sky-300/80 text-sky-900",
    pillHoverClass: "hover:bg-sky-100/90 hover:border-sky-400/80",
    activeChipClass: "bg-sky-100 border-sky-400 text-sky-950",
    dotClass: "bg-sky-600",
    swatchClass: "bg-sky-300 border-sky-500/60",
    swatchCheckClass: "text-sky-950",
  },
  {
    key: "mint",
    label: "Mint",
    pillClass: "bg-emerald-50 border-emerald-300/80 text-emerald-900",
    pillHoverClass: "hover:bg-emerald-100/90 hover:border-emerald-400/80",
    activeChipClass: "bg-emerald-100 border-emerald-400 text-emerald-950",
    dotClass: "bg-emerald-600",
    swatchClass: "bg-emerald-300 border-emerald-500/60",
    swatchCheckClass: "text-emerald-950",
  },
  {
    key: "lavender",
    label: "Lavender",
    pillClass: "bg-violet-50 border-violet-300/80 text-violet-900",
    pillHoverClass: "hover:bg-violet-100/90 hover:border-violet-400/80",
    activeChipClass: "bg-violet-100 border-violet-400 text-violet-950",
    dotClass: "bg-violet-600",
    swatchClass: "bg-violet-300 border-violet-500/60",
    swatchCheckClass: "text-violet-950",
  },
  {
    key: "peach",
    label: "Peach",
    pillClass: "bg-orange-50 border-orange-300/80 text-orange-900",
    pillHoverClass: "hover:bg-orange-100/90 hover:border-orange-400/80",
    activeChipClass: "bg-orange-100 border-orange-400 text-orange-950",
    dotClass: "bg-orange-600",
    swatchClass: "bg-orange-300 border-orange-500/60",
    swatchCheckClass: "text-orange-950",
  },
  {
    key: "rose",
    label: "Rose",
    pillClass: "bg-rose-50 border-rose-300/80 text-rose-900",
    pillHoverClass: "hover:bg-rose-100/90 hover:border-rose-400/80",
    activeChipClass: "bg-rose-100 border-rose-400 text-rose-950",
    dotClass: "bg-rose-600",
    swatchClass: "bg-rose-300 border-rose-500/60",
    swatchCheckClass: "text-rose-950",
  },
  {
    key: "lemon",
    label: "Lemon",
    pillClass: "bg-amber-50 border-amber-300/90 text-amber-950",
    pillHoverClass: "hover:bg-amber-100/90 hover:border-amber-400/80",
    activeChipClass: "bg-amber-100 border-amber-400 text-amber-950",
    dotClass: "bg-amber-600",
    swatchClass: "bg-amber-300 border-amber-500/60",
    swatchCheckClass: "text-amber-950",
  },
  {
    key: "sand",
    label: "Sand",
    pillClass: "bg-stone-100 border-stone-300 text-stone-900",
    pillHoverClass: "hover:bg-stone-200/80 hover:border-stone-400/80",
    activeChipClass: "bg-stone-200/90 border-stone-400 text-stone-950",
    dotClass: "bg-stone-600",
    swatchClass: "bg-stone-300 border-stone-500/60",
    swatchCheckClass: "text-stone-950",
  },
];

export function getCategoryColorStyle(color: string | null | undefined): CategoryColorStyle {
  return CATEGORY_COLORS.find((c) => c.key === color) ?? CATEGORY_COLORS[0];
}
