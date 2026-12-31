import { expect, it } from 'vitest';
import { photos } from '../../testing/harbour-board.ts';
import type { Task } from './place.ts';
import { atTop, down, onto, sorted, up } from './sorting.ts';
import { isOffTrack, spanOf } from './timeline.tsx';

const task = (task_id: string, priority: Task['plan']['priority'], carried = false): Task => ({
  ...photos,
  task_id,
  state: 'backlog',
  plan: { ...photos.plan, priority },
  carried_from: carried ? '2026-12-28' : null,
});
const [carried, later, high, low, last] = [
  task('carried', 'low', true),
  task('later', 'medium', true),
  task('high', 'high'),
  task('low', 'low'),
  task('last', 'low'),
];
const all = [low, high, carried, last, later];

it('sorts what was carried over first, then by priority', () => {
  expect(sorted(all)).toEqual([carried, later, high, low, last]);
});

it('goes up and down, also from one group to the next', () => {
  expect(up(all, later)).toEqual({ before: 'carried' });
  expect(up(all, carried)).toBeNull();
  // Nobody can say that a task was carried over.
  expect(up(all, high)).toBeNull();
  expect(up(all, low)).toEqual({ priority: 'medium', before: null });
  expect(down(all, low)).toEqual({ before: null });
  expect(down(all, high)).toEqual({ priority: 'medium', before: null });
  expect(down(all, later)).toEqual({ priority: 'high', before: 'high' });
  expect(down(all, last)).toBeNull();
});

it('takes the priority of what it is dropped on', () => {
  expect(onto(low, high)).toEqual({ before: 'high', priority: 'high' });
  expect(onto(last, low)).toEqual({ before: 'low' });
  expect(onto(low, low)).toBeNull();
  expect(onto(low, carried)).toBeNull();
  expect(onto(carried, low)).toEqual({ before: 'low', priority: 'low' });
  expect(atTop(all, high, 'low')).toEqual({ before: 'low', priority: 'low' });
  expect(atTop(all, high, 'medium')).toEqual({ before: null, priority: 'medium' });
});

it('shows only the part of a bar that is on the line', () => {
  const from = '2027-01-04';
  const days = (starts_on: string | null, due_on: string | null) => ({ starts_on, due_on });
  expect(spanOf(from, days(null, null))).toBeNull();
  expect(spanOf(from, days(null, '2027-01-04'))).toEqual({ from: 0, to: 1 / 84 });
  expect(spanOf(from, days('2026-12-01', '2027-01-24'))).toEqual({ from: 0, to: 21 / 84 });
  expect(spanOf(from, days('2027-03-15', '2027-06-01'))).toEqual({ from: 70 / 84, to: 1 });
  expect(spanOf(from, days(null, '2027-01-03'))).toBeNull();
  expect(spanOf(from, days('2027-03-29', null))).toBeNull();
});

it('says when a project will not be ready in time', () => {
  const project = {
    project_id: 'prj_1',
    plan: {
      name: 'Floor',
      led_by: null,
      starts_on: null,
      due_on: '2027-01-20',
      state: 'open' as const,
    },
    leader: null,
    tasks: 1,
    tasks_done: 0,
    version: 1,
  };
  const due = (due_on: string, state: Task['state'] = 'todo'): Task => ({
    ...photos,
    state,
    plan: { ...photos.plan, due_on },
  });
  const isOff = (tasks: Task[], today = '2027-01-05') => isOffTrack(project, tasks, today);
  expect(isOff([due('2027-01-20')])).toBe(false);
  expect(isOff([due('2027-01-21')])).toBe(true);
  expect(isOff([due('2027-01-21', 'done')])).toBe(false);
  expect(isOff([due('2027-01-04')])).toBe(true);
  expect(isOff([], '2027-01-21')).toBe(true);
});
