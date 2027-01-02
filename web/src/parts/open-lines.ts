import type { Schemas } from '../api/client.ts';
import type { OpenLine } from '../domain/open-hours.ts';
import { DAYS } from './plan-fields.tsx';

const weekdayOf = (weekday: number): Schemas['Day'] => DAYS.at(weekday) ?? 'monday';

/** A line of the server as the domain reads it. */
export const openLine = (hour: Schemas['OpenHours']): OpenLine => {
  const { on } = hour;
  return {
    from: hour.from,
    until: hour.until,
    open: hour.open,
    on:
      on.type === 'every'
        ? { type: 'every', weekday: DAYS.indexOf(on.weekday) }
        : { type: 'only', day: on.day },
  };
};

/** The same line as the server writes it. */
export const hourLine = (line: OpenLine): Schemas['OpenHours'] => ({
  on:
    line.on.type === 'every'
      ? { type: 'every', weekday: weekdayOf(line.on.weekday) }
      : { type: 'only', day: line.on.day },
  from: line.from,
  until: line.until,
  open: line.open,
});
