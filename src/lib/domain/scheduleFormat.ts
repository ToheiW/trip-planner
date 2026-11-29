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
