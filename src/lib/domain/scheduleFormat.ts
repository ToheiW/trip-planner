/**
 * Formats a Schedule Day tab label.
 * When `startDate` (YYYY-MM-DD) is set, includes weekday and calendar date
 * using UTC calendar arithmetic to avoid local timezone shifts.
 */
export function formatDayTabLabel(
  dayIndex: number,
  startDate: string | null
): string {
  const dayNumber = dayIndex + 1;
  if (!startDate) {
    return `Day ${dayNumber}`;
  }
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(startDate.trim());
  if (!match) {
    return `Day ${dayNumber}`;
  }
  const year = Number(match[1]);
  const month = Number(match[2]) - 1;
  const day = Number(match[3]);
  const date = new Date(Date.UTC(year, month, day + dayIndex));
  const weekday = new Intl.DateTimeFormat("en-US", {
    weekday: "short",
    timeZone: "UTC",
  }).format(date);
  const monthDay = new Intl.DateTimeFormat("en-US", {
    month: "short",
    day: "numeric",
    timeZone: "UTC",
  }).format(date);
  return `Day ${dayNumber} · ${weekday} ${monthDay}`;
}

/**
 * Formats 0-based scheduled day indices into a compact badge label:
 * e.g., `Day 1`, `Day 1–3`, or `Day 1, 3`.
 */
export function formatCardDayBadge(dayIndices: number[]): string | null {
  const uniqueSorted = Array.from(new Set(dayIndices)).sort((a, b) => a - b);
  if (uniqueSorted.length === 0) {
    return null;
  }

  const ranges: string[] = [];
  let start = uniqueSorted[0];
  let end = uniqueSorted[0];

  for (let i = 1; i < uniqueSorted.length; i++) {
    const current = uniqueSorted[i];
    if (current === end + 1) {
      end = current;
    } else {
      ranges.push(start === end ? `${start + 1}` : `${start + 1}–${end + 1}`);
      start = current;
      end = current;
    }
  }
  ranges.push(start === end ? `${start + 1}` : `${start + 1}–${end + 1}`);

  return `Day ${ranges.join(", ")}`;
}
