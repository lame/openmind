import type { Span } from './side-by-side.ts';

/** Minutes since midnight, by the clock of the studio. */
export const minutesOf = (time: string): number => {
  const [hours = '0', minutes = '0'] = time.split(':');
  return Number(hours) * 60 + Number(minutes);
};

/**
 * A day always has 24 hours here, also on the two days a year when the clock changes. Everything is
 * by the clock on the wall.
 */
export function hoursShown(spans: readonly Span[]): Span {
  if (spans.length === 0) {
    return { from: 420, to: 1260 };
  }
  const first = Math.min(...spans.map((one) => one.from));
  const last = Math.max(...spans.map((one) => one.to));
  const start = Math.max(0, Math.min(420, Math.floor((first - 60) / 60) * 60));
  const end = Math.min(1440, Math.max(1260, Math.ceil((last + 60) / 60) * 60));
  return { from: start, to: end };
}

export const hourHeight = (room: number, hours: number): number =>
  Math.min(64, Math.max(46, room / hours));

export function drawnSpan(span: Span, least: number): Span {
  const to = Math.min(span.to, 1440);
  const wanted = span.from + least;
  if (wanted <= to) {
    return { from: span.from, to };
  }
  return wanted <= 1440 ? { from: span.from, to: wanted } : { from: Math.max(0, to - least), to };
}
