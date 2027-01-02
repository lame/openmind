import { inUtc } from './days.ts';

const DAY = 24 * 60 * 60 * 1000;
const WEEK = 7;

export const daysApart = (from: string, to: string): number =>
  Math.round((inUtc(to).getTime() - inUtc(from).getTime()) / DAY);

export function shiftedDays(days: readonly number[], by: number): readonly number[] {
  return days.map((day) => (((day + by) % WEEK) + WEEK) % WEEK).sort((a, b) => a - b);
}
