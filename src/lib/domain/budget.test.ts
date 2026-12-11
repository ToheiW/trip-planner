import { describe, expect, it } from "vitest";
import {
  CURATED_CURRENCIES,
  DEFAULT_TRIP_CURRENCY,
  MAX_MONETARY_MINOR,
  computeDayBudget,
  computeScheduleBudget,
  computeSectionBudget,
  evaluateBudgetStatus,
  formatMinorAmount,
  formatMinorToInputValue,
  formatPriceRange,
  getCurrencySymbol,
  normalizeCurrencyCode,
  parseMajorAmountToMinor,
  resolveEffectiveEntryCategoryId,
  resolveEffectiveEntryPrice,
} from "./budget";
import type { Card, Category, ScheduleDay, ScheduleEntry } from "./types";

function makeCard(overrides: Partial<Card> = {}): Card {
  return {
    id: "card-1",
    tripId: "trip-1",
    groupId: null,
    categoryId: null,
    sortOrder: 0,
    title: "Hotel",
    notes: null,
    sourceUrl: null,
    priceMinMinor: null,
    priceMaxMinor: null,
    imagePath: null,
    imageFit: "fill",
    posX: 0,
    posY: 0,
    width: 240,
    imageHeight: 160,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

function makeCategory(overrides: Partial<Category> = {}): Category {
  return {
    id: "cat-1",
    tripId: "trip-1",
    name: "Places to Stay",
    color: "lavender",
    sortOrder: 0,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

describe("currency registry and formatting", () => {
  it("lists CNY first as the default currency with disambiguated JPY and custom ISO fallback", () => {
    expect(DEFAULT_TRIP_CURRENCY).toBe("CNY");
    expect(CURATED_CURRENCIES[0].code).toBe("CNY");
    expect(CURATED_CURRENCIES.map((c) => c.code)).toEqual([
      "CNY",
      "USD",
      "EUR",
      "GBP",
      "JPY",
      "HKD",
      "TWD",
      "KRW",
      "SGD",
      "AUD",
      "CAD",
      "THB",
      "MYR",
      "CHF",
    ]);

    expect(getCurrencySymbol("CNY")).toBe("¥");
    expect(getCurrencySymbol("jpy")).toBe("JP¥");
    expect(getCurrencySymbol("USD")).toBe("$");
    expect(getCurrencySymbol("CAD")).toBe("C$");
    expect(getCurrencySymbol("PHP")).toBe("PHP ");
    expect(getCurrencySymbol("invalid")).toBe("¥");
  });

  it("normalizes and validates 3-letter ASCII ISO currency codes", () => {
    expect(normalizeCurrencyCode(" cny ")).toBe("CNY");
    expect(normalizeCurrencyCode("usd")).toBe("USD");
    expect(normalizeCurrencyCode("PHP")).toBe("PHP");
    expect(normalizeCurrencyCode("")).toBeNull();
    expect(normalizeCurrencyCode("US")).toBeNull();
    expect(normalizeCurrencyCode("USDX")).toBeNull();
    expect(normalizeCurrencyCode("12A")).toBeNull();
  });

  it("parses major decimal amounts strictly into 1/100 minor units", () => {
    expect(parseMajorAmountToMinor("0")).toEqual({ ok: true, value: 0 });
    expect(parseMajorAmountToMinor("0.00")).toEqual({ ok: true, value: 0 });
    expect(parseMajorAmountToMinor("480")).toEqual({ ok: true, value: 48_000 });
    expect(parseMajorAmountToMinor("12.5")).toEqual({ ok: true, value: 1_250 });
    expect(parseMajorAmountToMinor("12.50")).toEqual({ ok: true, value: 1_250 });
    expect(parseMajorAmountToMinor("1000000000")).toEqual({
      ok: true,
      value: MAX_MONETARY_MINOR,
    });

    for (const invalid of ["", " ", "-5", "12.345", "abc", "1e3", "NaN", "1000000000.01"]) {
      expect(parseMajorAmountToMinor(invalid).ok).toBe(false);
    }
  });

  it("formats Free, single amounts, ranges, decimals, and input values cleanly", () => {
    expect(formatPriceRange(0, 0, "CNY")).toBe("Free");
    expect(formatPriceRange(48_000, 48_000, "CNY")).toBe("¥480");
    expect(formatPriceRange(48_000, 65_000, "CNY")).toBe("¥480–¥650");
    expect(formatPriceRange(1_250, 1_250, "CNY")).toBe("¥12.50");
    expect(formatMinorAmount(120_000, "JPY")).toBe("JP¥1,200");
    expect(formatMinorAmount(50_000, "PHP")).toBe("PHP 500");
    expect(formatMinorToInputValue(0)).toBe("0");
    expect(formatMinorToInputValue(48_000)).toBe("480");
    expect(formatMinorToInputValue(1_250)).toBe("12.50");
  });
});

describe("schedule budget rollups", () => {
  it("resolves linked inheritance, per-entry overrides, Free vs unpriced, categories, and budget status", () => {
    const catGo = makeCategory({ id: "cat-go", name: "Places to Go", color: "sky", sortOrder: 0 });
    const catEat = makeCategory({ id: "cat-eat", name: "Places to Eat", color: "peach", sortOrder: 1 });
    const catStay = makeCategory({ id: "cat-stay", name: "Places to Stay", color: "lavender", sortOrder: 2 });

    const hotel = makeCard({
      id: "card-hotel",
      categoryId: catStay.id,
      priceMinMinor: 40_000,
      priceMaxMinor: 50_000,
    });

    const entryInherit: ScheduleEntry = {
      id: "e1",
      sectionId: "sec-1",
      cardId: hotel.id,
      title: null,
      notes: null,
      priceMinMinor: null,
      priceMaxMinor: null,
      categoryId: null,
      sortOrder: 0,
      linkedCard: hotel,
    };
    const entryOverride: ScheduleEntry = {
      id: "e2",
      sectionId: "sec-2",
      cardId: hotel.id,
      title: null,
      notes: "Weekend",
      priceMinMinor: 45_000,
      priceMaxMinor: 60_000,
      categoryId: null,
      sortOrder: 0,
      linkedCard: hotel,
    };
    const entryFree: ScheduleEntry = {
      id: "e3",
      sectionId: "sec-1",
      cardId: null,
      title: "Free Park",
      notes: null,
      priceMinMinor: 0,
      priceMaxMinor: 0,
      categoryId: catGo.id,
      sortOrder: 1,
      linkedCard: null,
    };
    const entryUnpriced: ScheduleEntry = {
      id: "e4",
      sectionId: "sec-1",
      cardId: null,
      title: "Mystery",
      notes: null,
      priceMinMinor: null,
      priceMaxMinor: null,
      categoryId: null,
      sortOrder: 2,
      linkedCard: null,
    };

    expect(resolveEffectiveEntryPrice(entryInherit)).toEqual({
      range: { minMinor: 40_000, maxMinor: 50_000 },
      isOverride: false,
    });
    expect(resolveEffectiveEntryPrice(entryOverride)).toEqual({
      range: { minMinor: 45_000, maxMinor: 60_000 },
      isOverride: true,
    });
    expect(resolveEffectiveEntryCategoryId(entryInherit)).toBe(catStay.id);
    expect(resolveEffectiveEntryCategoryId(entryFree)).toBe(catGo.id);
    expect(resolveEffectiveEntryCategoryId(entryUnpriced)).toBeNull();

    const days: ScheduleDay[] = [
      {
        id: "day-1",
        tripId: "trip-1",
        sortOrder: 0,
        sections: [
          {
            id: "sec-1",
            dayId: "day-1",
            name: "All-Day",
            isDefaultAllDay: true,
            sortOrder: 0,
            entries: [entryInherit, entryFree, entryUnpriced],
          },
        ],
      },
      {
        id: "day-2",
        tripId: "trip-1",
        sortOrder: 1,
        sections: [
          {
            id: "sec-2",
            dayId: "day-2",
            name: "All-Day",
            isDefaultAllDay: true,
            sortOrder: 0,
            entries: [entryOverride],
          },
        ],
      },
    ];

    expect(computeSectionBudget(days[0].sections[0]).rollup).toEqual({
      minMinor: 40_000,
      maxMinor: 50_000,
      pricedCount: 2,
      unpricedCount: 1,
    });
    expect(computeDayBudget(days[1]).rollup).toEqual({
      minMinor: 45_000,
      maxMinor: 60_000,
      pricedCount: 1,
      unpricedCount: 0,
    });

    const summary = computeScheduleBudget(days, [catGo, catEat, catStay], "CNY", 100_000);
    expect(summary.total).toEqual({
      minMinor: 85_000,
      maxMinor: 110_000,
      pricedCount: 3,
      unpricedCount: 1,
    });
    expect(summary.status).toEqual({
      kind: "straddling",
      remainingMaxMinor: 15_000,
      overageMaxMinor: 10_000,
    });
    // Places to Eat has 0 scheduled entries so it is omitted; Uncategorized is appended
    expect(summary.categories.map((c) => c.categoryName)).toEqual([
      "Places to Go",
      "Places to Stay",
      "Uncategorized",
    ]);
    expect(summary.categories[0].rollup).toEqual({
      minMinor: 0,
      maxMinor: 0,
      pricedCount: 1,
      unpricedCount: 0,
    });
    expect(summary.categories[2].rollup).toEqual({
      minMinor: 0,
      maxMinor: 0,
      pricedCount: 0,
      unpricedCount: 1,
    });

    expect(evaluateBudgetStatus(summary.total, 120_000)).toEqual({
      kind: "within",
      remainingMinMinor: 10_000,
      remainingMaxMinor: 35_000,
    });
    expect(evaluateBudgetStatus(summary.total, 80_000)).toEqual({
      kind: "over",
      overageMinMinor: 5_000,
      overageMaxMinor: 30_000,
    });
    expect(evaluateBudgetStatus(summary.total, null)).toBeNull();
  });
});
