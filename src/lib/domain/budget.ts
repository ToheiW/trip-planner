import type { Category, ScheduleDay, ScheduleEntry, Section } from "./types";

export const DEFAULT_TRIP_CURRENCY = "CNY";

/**
 * Upper bound of 1 billion major units in 1/100 minor units (`100 = 1.00`),
 * matching Rust `MAX_MONETARY_MINOR` and keeping sums safe in JS integers.
 */
export const MAX_MONETARY_MINOR = 100_000_000_000;

export interface CurrencyOption {
  code: string;
  name: string;
  symbol: string;
}

export const CURATED_CURRENCIES: readonly CurrencyOption[] = [
  { code: "CNY", name: "Chinese Yuan (RMB)", symbol: "¥" },
  { code: "USD", name: "US Dollar", symbol: "$" },
  { code: "EUR", name: "Euro", symbol: "€" },
  { code: "GBP", name: "British Pound", symbol: "£" },
  { code: "JPY", name: "Japanese Yen", symbol: "JP¥" },
  { code: "HKD", name: "Hong Kong Dollar", symbol: "HK$" },
  { code: "TWD", name: "New Taiwan Dollar", symbol: "NT$" },
  { code: "KRW", name: "South Korean Won", symbol: "₩" },
  { code: "SGD", name: "Singapore Dollar", symbol: "S$" },
  { code: "AUD", name: "Australian Dollar", symbol: "A$" },
  { code: "CAD", name: "Canadian Dollar", symbol: "C$" },
  { code: "THB", name: "Thai Baht", symbol: "฿" },
  { code: "MYR", name: "Malaysian Ringgit", symbol: "RM" },
  { code: "CHF", name: "Swiss Franc", symbol: "CHF " },
] as const;

const CURRENCY_SYMBOL_MAP = new Map<string, string>(
  CURATED_CURRENCIES.map((option) => [option.code, option.symbol]),
);

export interface PriceRange {
  minMinor: number;
  maxMinor: number;
}

export interface EffectiveEntryPrice {
  range: PriceRange | null;
  isOverride: boolean;
}

export interface BudgetRollup {
  minMinor: number;
  maxMinor: number;
  pricedCount: number;
  unpricedCount: number;
}

export type BudgetStatus =
  | {
      kind: "within";
      remainingMinMinor: number;
      remainingMaxMinor: number;
    }
  | {
      kind: "straddling";
      remainingMaxMinor: number;
      overageMaxMinor: number;
    }
  | {
      kind: "over";
      overageMinMinor: number;
      overageMaxMinor: number;
    };

export interface SectionBudgetSummary {
  sectionId: string;
  rollup: BudgetRollup;
}

export interface DayBudgetSummary {
  dayId: string;
  rollup: BudgetRollup;
  sections: SectionBudgetSummary[];
}

export interface CategoryBudgetSummary {
  categoryId: string | null;
  categoryName: string;
  color: string | null;
  rollup: BudgetRollup;
}

export interface TripBudgetSummary {
  currency: string;
  budgetMinor: number | null;
  total: BudgetRollup;
  status: BudgetStatus | null;
  days: DayBudgetSummary[];
  categories: CategoryBudgetSummary[];
}

export type ParseAmountResult =
  | { ok: true; value: number }
  | { ok: false; error: string };

const CURRENCY_CODE_RE = /^[A-Z]{3}$/;
const STRICT_DECIMAL_RE = /^\d+(?:\.\d{1,2})?$/;

export function normalizeCurrencyCode(raw: string): string | null {
  const normalized = raw.trim().toUpperCase();
  return CURRENCY_CODE_RE.test(normalized) ? normalized : null;
}

export function getCurrencySymbol(currency: string): string {
  const normalized = normalizeCurrencyCode(currency) ?? DEFAULT_TRIP_CURRENCY;
  return CURRENCY_SYMBOL_MAP.get(normalized) ?? `${normalized} `;
}

export function parseMajorAmountToMinor(raw: string): ParseAmountResult {
  const trimmed = raw.trim();
  if (!trimmed) {
    return { ok: false, error: "Amount is required" };
  }
  if (trimmed.startsWith("-")) {
    return { ok: false, error: "Amount cannot be negative" };
  }
  if (!STRICT_DECIMAL_RE.test(trimmed)) {
    return {
      ok: false,
      error: "Enter a valid non-negative number with up to 2 decimal places",
    };
  }

  const [wholePart, fracPart = ""] = trimmed.split(".");
  const whole = Number(wholePart);
  const frac = Number(fracPart.padEnd(2, "0"));
  if (!Number.isSafeInteger(whole) || !Number.isSafeInteger(frac)) {
    return { ok: false, error: "Amount is too large" };
  }
  const minor = whole * 100 + frac;
  if (!Number.isSafeInteger(minor) || minor > MAX_MONETARY_MINOR) {
    return { ok: false, error: "Amount exceeds maximum allowed value" };
  }
  return { ok: true, value: minor };
}

export function formatMinorToInputValue(minor: number): string {
  const truncated = Math.trunc(minor);
  const sign = truncated < 0 ? "-" : "";
  const abs = Math.abs(truncated);
  const whole = Math.floor(abs / 100);
  const cents = abs % 100;
  if (cents === 0) {
    return `${sign}${whole}`;
  }
  return `${sign}${whole}.${String(cents).padStart(2, "0")}`;
}

export function formatMinorAmount(minor: number, currency: string): string {
  const truncated = Math.trunc(minor);
  const sign = truncated < 0 ? "-" : "";
  const abs = Math.abs(truncated);
  const whole = Math.floor(abs / 100);
  const cents = abs % 100;
  const symbol = getCurrencySymbol(currency);
  const wholeFormatted = whole.toLocaleString("en-US");
  const numberPart =
    cents === 0
      ? wholeFormatted
      : `${wholeFormatted}.${String(cents).padStart(2, "0")}`;
  return `${sign}${symbol}${numberPart}`;
}

export function formatPriceRange(
  minMinor: number,
  maxMinor: number,
  currency: string,
): string {
  if (minMinor === 0 && maxMinor === 0) {
    return "Free";
  }
  if (minMinor === maxMinor) {
    return formatMinorAmount(minMinor, currency);
  }
  return `${formatMinorAmount(minMinor, currency)}–${formatMinorAmount(maxMinor, currency)}`;
}

function emptyRollup(): BudgetRollup {
  return { minMinor: 0, maxMinor: 0, pricedCount: 0, unpricedCount: 0 };
}

function addPriceToRollup(rollup: BudgetRollup, range: PriceRange | null): void {
  if (range) {
    rollup.minMinor += range.minMinor;
    rollup.maxMinor += range.maxMinor;
    rollup.pricedCount += 1;
  } else {
    rollup.unpricedCount += 1;
  }
}

function mergeRollup(target: BudgetRollup, source: BudgetRollup): void {
  target.minMinor += source.minMinor;
  target.maxMinor += source.maxMinor;
  target.pricedCount += source.pricedCount;
  target.unpricedCount += source.unpricedCount;
}

export function resolveEffectiveEntryPrice(entry: ScheduleEntry): EffectiveEntryPrice {
  if (
    entry.priceMinMinor !== null &&
    entry.priceMinMinor !== undefined &&
    entry.priceMaxMinor !== null &&
    entry.priceMaxMinor !== undefined
  ) {
    return {
      range: {
        minMinor: entry.priceMinMinor,
        maxMinor: entry.priceMaxMinor,
      },
      isOverride: entry.cardId !== null,
    };
  }

  const card = entry.linkedCard;
  if (
    card &&
    card.priceMinMinor !== null &&
    card.priceMinMinor !== undefined &&
    card.priceMaxMinor !== null &&
    card.priceMaxMinor !== undefined
  ) {
    return {
      range: {
        minMinor: card.priceMinMinor,
        maxMinor: card.priceMaxMinor,
      },
      isOverride: false,
    };
  }

  return { range: null, isOverride: false };
}

export function resolveEffectiveEntryCategoryId(entry: ScheduleEntry): string | null {
  if (entry.cardId !== null) {
    return entry.linkedCard?.categoryId ?? null;
  }
  return entry.categoryId ?? null;
}

export function evaluateBudgetStatus(
  rollup: BudgetRollup,
  budgetMinor: number | null,
): BudgetStatus | null {
  if (budgetMinor === null || budgetMinor === undefined) {
    return null;
  }
  if (rollup.maxMinor <= budgetMinor) {
    return {
      kind: "within",
      remainingMinMinor: budgetMinor - rollup.maxMinor,
      remainingMaxMinor: budgetMinor - rollup.minMinor,
    };
  }
  if (rollup.minMinor <= budgetMinor) {
    return {
      kind: "straddling",
      remainingMaxMinor: budgetMinor - rollup.minMinor,
      overageMaxMinor: rollup.maxMinor - budgetMinor,
    };
  }
  return {
    kind: "over",
    overageMinMinor: rollup.minMinor - budgetMinor,
    overageMaxMinor: rollup.maxMinor - budgetMinor,
  };
}

export function computeSectionBudget(section: Section): SectionBudgetSummary {
  const rollup = emptyRollup();
  for (const entry of section.entries) {
    addPriceToRollup(rollup, resolveEffectiveEntryPrice(entry).range);
  }
  return { sectionId: section.id, rollup };
}

export function computeDayBudget(day: ScheduleDay): DayBudgetSummary {
  const rollup = emptyRollup();
  const sections: SectionBudgetSummary[] = [];
  for (const section of day.sections) {
    const summary = computeSectionBudget(section);
    mergeRollup(rollup, summary.rollup);
    sections.push(summary);
  }
  return { dayId: day.id, rollup, sections };
}

export function computeScheduleBudget(
  scheduleDays: ScheduleDay[],
  categories: Category[],
  currency: string,
  budgetMinor: number | null,
): TripBudgetSummary {
  const total = emptyRollup();
  const days: DayBudgetSummary[] = [];
  const categoryRollups = new Map<string | null, BudgetRollup>();

  for (const day of scheduleDays) {
    const daySummary = computeDayBudget(day);
    mergeRollup(total, daySummary.rollup);
    days.push(daySummary);

    for (const section of day.sections) {
      for (const entry of section.entries) {
        const effectivePrice = resolveEffectiveEntryPrice(entry).range;
        const effectiveCategoryId = resolveEffectiveEntryCategoryId(entry);
        let bucket = categoryRollups.get(effectiveCategoryId);
        if (!bucket) {
          bucket = emptyRollup();
          categoryRollups.set(effectiveCategoryId, bucket);
        }
        addPriceToRollup(bucket, effectivePrice);
      }
    }
  }

  const categorySummaries: CategoryBudgetSummary[] = [];
  for (const category of categories) {
    const rollup = categoryRollups.get(category.id);
    if (rollup) {
      categorySummaries.push({
        categoryId: category.id,
        categoryName: category.name,
        color: category.color,
        rollup,
      });
      categoryRollups.delete(category.id);
    }
  }

  const uncategorized = categoryRollups.get(null) ?? emptyRollup();
  categoryRollups.delete(null);
  for (const leftover of categoryRollups.values()) {
    mergeRollup(uncategorized, leftover);
  }
  if (uncategorized.pricedCount + uncategorized.unpricedCount > 0) {
    categorySummaries.push({
      categoryId: null,
      categoryName: "Uncategorized",
      color: null,
      rollup: uncategorized,
    });
  }

  return {
    currency: normalizeCurrencyCode(currency) ?? DEFAULT_TRIP_CURRENCY,
    budgetMinor,
    total,
    status: evaluateBudgetStatus(total, budgetMinor),
    days,
    categories: categorySummaries,
  };
}
