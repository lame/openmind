import { later, weekOf } from '../../domain/days.ts';
import { firstDay, monthAfter, monthOf, weeksOfMonth } from '../../domain/months.ts';
import type { View } from './place.ts';

const daysFrom = (day: string, count: number): readonly string[] =>
  Array.from({ length: count }, (_, step) => later(day, step));

export function shownDays(view: View, day: string, isNarrow: boolean): readonly string[] {
  switch (view) {
    case 'day':
      return [day];
    case 'week':
      return isNarrow ? daysFrom(day, 3) : weekOf(day);
    case 'month':
      return weeksOfMonth(monthOf(day));
    case 'list':
      return daysFrom(day, 7);
  }
}

export function dayBeside(view: View, day: string, by: 1 | -1, isNarrow: boolean): string {
  switch (view) {
    case 'day':
      return later(day, by);
    case 'week':
      return later(day, by * (isNarrow ? 3 : 7));
    case 'list':
      return later(day, by * 7);
    case 'month':
      return firstDay(monthAfter(monthOf(day), by));
  }
}
