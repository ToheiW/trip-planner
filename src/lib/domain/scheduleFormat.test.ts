import { describe, expect, it } from "vitest";
import { formatCardDayBadge } from "./scheduleFormat";

describe("formatCardDayBadge", () => {
  it("returns null for empty day indices", () => {
    expect(formatCardDayBadge([])).toBeNull();
  });

  it("formats a single day", () => {
    expect(formatCardDayBadge([0])).toBe("Day 1");
    expect(formatCardDayBadge([2])).toBe("Day 3");
  });

  it("formats contiguous ranges with an en-dash", () => {
    expect(formatCardDayBadge([0, 1, 2])).toBe("Day 1–3");
    expect(formatCardDayBadge([1, 2])).toBe("Day 2–3");
  });

  it("formats non-contiguous days with commas and deduplicates/sorts", () => {
    expect(formatCardDayBadge([0, 2])).toBe("Day 1, 3");
    expect(formatCardDayBadge([2, 0, 0])).toBe("Day 1, 3");
    expect(formatCardDayBadge([0, 1, 3, 4, 5])).toBe("Day 1–2, 4–6");
  });
});
