import type { Schemas } from '../api/client.ts';
import { bay } from './harbour-week.ts';
import { ana } from './screen.tsx';

/** Made-up hours, in the week of Monday 4 January 2027. */

export const week: Schemas['WeekInfo'] = {
  state: 'open',
  reason: null,
  returned_because: null,
  decided_by: null,
  version: 3,
};

export const letter: Schemas['TimeLineInfo'] = {
  time_line_id: 'tim_1',
  plan: { day: '2027-01-04', task_id: 'tsk_1', minutes: 90, note: '' },
  task: 'Newsletter',
  written_by: null,
};

export const printer: Schemas['TimeLineInfo'] = {
  time_line_id: 'tim_2',
  plan: {
    day: '2027-01-05',
    task_id: null,
    minutes: 15,
    note: 'Called the printer',
  },
  task: null,
  written_by: 'Bo Lin',
};

export const card: Schemas['TimeCard'] = {
  person_id: 'per_1',
  person: 'Ana Diaz',
  monday: '2027-01-04',
  today: '2027-01-05',
  week,
  lines: [letter, printer],
  classes: [],
  tasks: [
    { task_id: 'tsk_1', title: 'Newsletter', is_own: true },
    { task_id: 'tsk_2', title: 'Clean the mats', is_own: false },
  ],
  suggestions: [],
  earlier: [],
  left_minutes: 0,
  limits: { usual_minutes: null, most_minutes: null },
};

export const team: Schemas['TimeCards'] = {
  monday: '2027-01-04',
  today: '2027-01-05',
  items: [
    {
      person_id: 'per_1',
      person: 'Ana Diaz',
      week: { ...week, state: 'sent', reason: 'The open day' },
      written_minutes: 600,
      class_minutes: 60,
      limits: { usual_minutes: 480, most_minutes: 600 },
    },
    {
      person_id: 'per_2',
      person: 'Bo Lin',
      week: { ...week, version: 0 },
      written_minutes: 0,
      class_minutes: 0,
      limits: { usual_minutes: null, most_minutes: null },
    },
  ],
  waiting: [
    {
      person_id: 'per_1',
      person: 'Ana Diaz',
      monday: '2027-01-04',
      sent_at: '2027-01-05T12:00:00Z',
    },
  ],
  pay_period: null,
};

/** What the server says to someone who works here. */
export const atWork = (
  shown: Partial<Schemas['TimeCard']> = {},
  permissions: readonly Schemas['Permission'][] = ['tasks.edit'],
) => ({
  '/api/v1/me': {
    ...ana,
    permissions: permissions.map((permission) => ({ permission })),
  },
  '/api/v1/places': { items: [bay] },
  '/api/v1/time-cards/one': { ...card, ...shown },
  '/api/v1/time-cards': team,
});
