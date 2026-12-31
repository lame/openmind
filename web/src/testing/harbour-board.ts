import type { Schemas } from '../api/client.ts';
import { bay } from './harbour-week.ts';
import { ana } from './screen.tsx';

/** A made-up board, on Tuesday 5 January 2027. */

type Task = Schemas['TaskInfo'];

export const plan: Task['plan'] = {
  title: 'Photos for the newsletter',
  notes: '',
  task_lane_id: null,
  task_kind_id: null,
  project_id: null,
  person_id: 'per_1',
  priority: 'medium',
  review: 'not_needed',
  starts_on: null,
  due_on: null,
  minutes: null,
};

export const photos: Task = {
  task_id: 'tsk_1',
  plan,
  person: 'Ana Diaz',
  state: 'todo',
  planned_minutes: null,
  spent_minutes: 0,
  comments: 0,
  review_since: null,
  carried_from: null,
  closed_at: null,
  version: 3,
};

export const mats: Task = {
  ...photos,
  task_id: 'tsk_2',
  plan: { ...plan, title: 'Clean the mats', person_id: null },
  person: null,
  version: 7,
};

export const spring: Schemas['ProjectInfo'] = {
  project_id: 'prj_1',
  plan: {
    name: 'Spring workshop',
    led_by: 'per_1',
    starts_on: null,
    due_on: '2027-03-01',
    state: 'open',
  },
  leader: 'Ana Diaz',
  tasks: 4,
  tasks_done: 1,
  version: 2,
};

export const board: Schemas['Board'] = {
  today: '2027-01-05',
  lanes: [],
  kinds: [],
  projects: [],
  people: [
    { person_id: 'per_1', name: 'Ana Diaz' },
    { person_id: 'per_2', name: 'Bo Lin' },
  ],
  tasks: [photos, mats],
  version: 5,
};

export const lanes: Schemas['LaneInfo'][] = [
  { task_lane_id: 'tln_1', name: 'Marketing' },
  { task_lane_id: 'tln_2', name: 'Building' },
];

export const kinds: Schemas['KindInfo'][] = [
  { task_kind_id: 'tkd_1', name: 'Newsletter', minutes: 90 },
];

/** What the server says to someone who works with this board. */
export const working = (
  shown: Partial<Schemas['Board']> = {},
  permissions: readonly Schemas['Permission'][] = ['tasks.edit'],
) => ({
  '/api/v1/me': {
    ...ana,
    permissions: permissions.map((permission) => ({ permission })),
  },
  '/api/v1/places': { items: [bay] },
  '/api/v1/board': { ...board, ...shown },
});
