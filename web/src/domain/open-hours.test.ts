import { expect, it } from 'vitest';
import { minutesOf } from './day-grid.ts';
import { isOpenThen, type OpenLine } from './open-hours.ts';

// 2027-01-05 is a Tuesday, weekday 1.
const TUESDAY = '2027-01-05';
const WEDNESDAY = '2027-01-06';

const every = (weekday: number, from: string, until: string, open = true): OpenLine => ({
  on: { type: 'every', weekday },
  from,
  until,
  open,
});

const only = (day: string, from: string, until: string, open = true): OpenLine => ({
  on: { type: 'only', day },
  from,
  until,
  open,
});

const at = (day: string, from: string, minutes: number) => ({
  day,
  start: minutesOf(from),
  minutes,
});

it('is open when touching or overlapping open lines cover the whole span', () => {
  const touching = [every(1, '09:00', '12:00'), every(1, '12:00', '14:00')];
  expect(isOpenThen(touching, at(TUESDAY, '11:00', 120))).toBe(true);
  const overlapping = [every(1, '09:00', '11:00'), every(1, '10:30', '12:00')];
  expect(isOpenThen(overlapping, at(TUESDAY, '10:00', 90))).toBe(true);
});

it('is not open when a gap or an outside edge leaves part of the span uncovered', () => {
  const split = [every(1, '09:00', '10:00'), every(1, '11:00', '12:00')];
  expect(isOpenThen(split, at(TUESDAY, '09:30', 60))).toBe(false);
  expect(isOpenThen(split, at(TUESDAY, '09:00', 60))).toBe(true);
  expect(isOpenThen(split, at(TUESDAY, '11:30', 30))).toBe(true);
  expect(isOpenThen(split, at(TUESDAY, '08:30', 60))).toBe(false);
  expect(isOpenThen([], at(TUESDAY, '09:00', 60))).toBe(false);
});

it('joins lines of every weekday and of one day together for that day', () => {
  const lines = [every(1, '09:00', '12:00'), only(TUESDAY, '12:00', '14:00')];
  expect(isOpenThen(lines, at(TUESDAY, '11:30', 120))).toBe(true);
  expect(isOpenThen(lines, at(WEDNESDAY, '09:00', 60))).toBe(false);
  expect(isOpenThen([every(2, '09:00', '12:00')], at(TUESDAY, '09:00', 60))).toBe(false);
  expect(isOpenThen([only(WEDNESDAY, '09:00', '12:00')], at(TUESDAY, '09:00', 60))).toBe(false);
});

it('takes out the hours of a closed line but leaves the touching edges', () => {
  const lines = [every(1, '09:00', '17:00'), only(TUESDAY, '12:00', '13:00', false)];
  expect(isOpenThen(lines, at(TUESDAY, '11:00', 60))).toBe(true);
  expect(isOpenThen(lines, at(TUESDAY, '11:30', 60))).toBe(false);
  expect(isOpenThen(lines, at(TUESDAY, '13:00', 60))).toBe(true);
  expect(isOpenThen(lines, at(WEDNESDAY, '12:00', 60))).toBe(false);
});

it('takes midnight as the end of the day and will not cover a span past it', () => {
  const lines = [every(1, '20:00', '00:00')];
  expect(isOpenThen(lines, at(TUESDAY, '23:00', 60))).toBe(true);
  expect(isOpenThen(lines, at(TUESDAY, '23:30', 60))).toBe(false);
  expect(isOpenThen([every(1, '00:00', '00:00')], at(TUESDAY, '01:00', 60))).toBe(true);
});
