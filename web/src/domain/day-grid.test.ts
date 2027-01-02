import { expect, it } from 'vitest';
import { drawnSpan, hourHeight, hoursShown, minutesOf } from './day-grid.ts';

it('reads clock times as minutes since midnight', () => {
  expect(minutesOf('09:30')).toBe(570);
  expect(minutesOf('00:00')).toBe(0);
  expect(minutesOf('23:45')).toBe(1425);
});

it('shows at least seven in the morning to nine at night, and nothing for no spans', () => {
  expect(hoursShown([])).toEqual({ from: 420, to: 1260 });
  expect(hoursShown([{ from: minutesOf('10:00'), to: minutesOf('11:00') }])).toEqual({
    from: 420,
    to: 1260,
  });
});

it('begins an hour before the first session and ends an hour after the last', () => {
  const span = (from: string, to: string) => ({ from: minutesOf(from), to: minutesOf(to) });
  expect(hoursShown([span('06:30', '07:30')])).toEqual({ from: 300, to: 1260 });
  expect(hoursShown([span('09:30', '10:30')])).toEqual({ from: 420, to: 1260 });
  expect(hoursShown([span('20:30', '21:30')])).toEqual({ from: 420, to: 1380 });
});

it('keeps the whole day on the wall clock when the clock changes', () => {
  expect(hoursShown([{ from: minutesOf('01:30'), to: minutesOf('03:30') }])).toEqual({
    from: 0,
    to: 1260,
  });
});

it('cuts the grid to the hours of the day', () => {
  const span = (from: string, to: string) => ({ from: minutesOf(from), to: minutesOf(to) });
  expect(hoursShown([span('00:00', '00:30')])).toEqual({ from: 0, to: 1260 });
  expect(hoursShown([span('23:00', '23:59')])).toEqual({ from: 420, to: 1440 });
});

it('keeps an hour between 46 and 64 pixels', () => {
  expect(hourHeight(600, 16)).toBe(46);
  expect(hourHeight(900, 16)).toBe(56.25);
  expect(hourHeight(1500, 16)).toBe(64);
});

it('cuts a session at midnight and keeps it on the day it starts', () => {
  const at = minutesOf('23:00');
  expect(drawnSpan({ from: at, to: at + 120 }, 30)).toEqual({ from: 1380, to: 1440 });
});

it('begins a short session earlier when its least length would pass midnight', () => {
  const at = minutesOf('23:50');
  expect(drawnSpan({ from: at, to: at + 10 }, 30)).toEqual({ from: 1410, to: 1440 });
});

it('leaves a normal session as it is and lengthens a short one', () => {
  const at = minutesOf('09:00');
  expect(drawnSpan({ from: at, to: at + 60 }, 30)).toEqual({ from: 540, to: 600 });
  expect(drawnSpan({ from: at, to: at + 10 }, 30)).toEqual({ from: 540, to: 570 });
});
