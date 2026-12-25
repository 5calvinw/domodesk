import { calendarStatus, listEvents, type CalendarEvent, type CalendarStatus } from "./api";
import { dateKey } from "./data.svelte";

/** Kept apart from `data`, so trouble with Google never holds up notes and tasks. */
export const calendar = $state({
  /** Unknown until the server answers. */
  google: null as CalendarStatus | null,
  events: [] as CalendarEvent[],
  error: "",
});

let latest = 0;

/** Loads the events from one day up to, but not including, another. */
export async function loadCalendar(from: Date, to: Date) {
  // Skipping through months quickly can bring answers back out of order.
  const request = ++latest;
  try {
    let google = await calendarStatus();
    let events: CalendarEvent[] = [];
    if (google.connected) {
      try {
        events = await listEvents(from.toISOString(), to.toISOString());
      } catch (e) {
        // Google may have just ended the connection.
        google = await calendarStatus();
        if (google.connected) throw e;
      }
    }
    if (request === latest) Object.assign(calendar, { google, events, error: "" });
  } catch (e) {
    if (request === latest) calendar.error = String(e);
  }
}

/** The start of the day `days` after this one. Safe when the clocks change. */
export const addDays = (date: Date, days: number) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);

/** The whole weeks that cover a month. */
export function monthDays(month: Date, firstWeekday: number) {
  const first = new Date(month.getFullYear(), month.getMonth(), 1);
  const lead = (first.getDay() - firstWeekday + 7) % 7;
  const length = new Date(month.getFullYear(), month.getMonth() + 1, 0).getDate();
  const cells = Math.ceil((lead + length) / 7) * 7;
  return Array.from({ length: cells }, (_, i) => addDays(first, i - lead));
}

/** Whether an event is on a day, given as YYYY-MM-DD. */
export function isOn(event: CalendarEvent, day: string) {
  if (event.all_day) return event.start <= day && day < event.end;
  const start = new Date(event.start);
  // Something that ends at midnight isn't on the next day.
  const last = new Date(Math.max(+start, +new Date(event.end) - 1));
  return dateKey(start) <= day && day <= dateKey(last);
}

/** All-day events first, then by time. */
export const byTime = (a: CalendarEvent, b: CalendarEvent) =>
  +b.all_day - +a.all_day || +new Date(a.start) - +new Date(b.start);

/** Leaves out ":00" where AM or PM still makes it a time. */
export const shortClock = (time: string) => clock(time).replace(/:00(?=\s*[ap]m)/i, "");

export const clock = (time: string) =>
  new Date(time).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
