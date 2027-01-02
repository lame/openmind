// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { office } from '../../testing/harbour-week.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const NOTES = '/api/v1/people/notes?studio_id=stu_1&person_id=per_5';
const note = (id: string, text: string): Schemas['NoteInfo'] => ({
  note_id: id,
  content: { text, audience: 'all_staff', sensitive: false, pinned: true },
  author: 'Cy Fox',
  written_at: '2027-01-05T14:00:00Z',
  can_change: true,
  version: 3,
});
const dee: Schemas['PersonRecord'] = {
  person_id: 'per_5',
  details: { given_name: 'Dee', family_name: 'Moss', pronouns: '', born_on: null, language: null },
  archived: false,
  is_staff: false,
  contacts: [],
  guardians: [],
  dependents: [],
  tag_ids: [],
  levels: [],
  version: 5,
};
const answers = {
  ...office,
  '/api/v1/me': {
    ...ana,
    permissions: [
      { permission: 'people.view' },
      { permission: 'schedule.view', studio_id: 'stu_1' },
    ],
  },
  '/api/v1/people/one': dee,
  [NOTES]: {
    items: [
      note('nte_1', 'Likes mint tea\nand a quiet place'),
      { ...note('nte_2', 'From a colleague'), can_change: false },
    ],
    some_hidden: true,
  },
};

it('shows what is written about a client, and that there is more', async () => {
  open('/clients/per_5?part=notes', answers);
  expect(await screen.findByText('Likes mint tea')).toBeTruthy();
  expect(screen.getByText('and a quiet place')).toBeTruthy();
  expect(screen.getByText('There are more notes that are not for your role.')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /Remove the note: From/ })).toBeNull();
});

it('says why a studio that they never came to has no notes of them', async () => {
  open('/clients/per_5?part=notes', { ...answers, [NOTES]: refused('not_found') });
  expect(await screen.findByText(/its notes begin with a booking/)).toBeTruthy();
});

it('shows what happened page by page', async () => {
  const HISTORY = '/api/v1/people/history?person_id=per_5';
  const line = (what: Schemas['HistoryKind'], by: string | null): Schemas['HistoryLine'] => ({
    at: '2027-01-05T14:00:00Z',
    what,
    by,
    by_program: what === 'tags_changed',
    session:
      what === 'booked'
        ? {
            service_id: 'svc_1',
            starts_at: '2027-01-06T14:00:00Z',
            time_zone: 'America/New_York',
          }
        : null,
  });
  const next = '2027-01-05T14:00:00Z';
  open('/clients/per_5?part=account', {
    ...answers,
    [HISTORY]: { items: [line('booked', 'Dee Moss'), line('sent_reminder', null)], next },
    [`${HISTORY}&before=${encodeURIComponent(next)}`]: {
      items: [line('tags_changed', 'Cy Fox')],
      next: null,
    },
  });
  await press('Show what happened');
  expect(await screen.findByText('Booked')).toBeTruthy();
  expect(screen.getByText(/9:00.* · Dee Moss · /)).toBeTruthy();
  await press('Show earlier');
  expect(await screen.findByText(/a program of Cy Fox/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Show earlier' })).toBeNull();
});

it('writes, changes and removes a note', async () => {
  const sent = open('/clients/per_5?part=notes', {
    ...answers,
    '/api/v1/people/notes/write': { note_id: 'nte_3' },
    '/api/v1/people/notes/change': {},
    '/api/v1/people/notes/remove': {},
  });
  await press('Write a note');
  await type('What to remember', 'Has a sore knee');
  fireEvent.change(await screen.findByLabelText('Who may read it'), {
    target: { value: 'instructors' },
  });
  fireEvent.click(await screen.findByLabelText('It is about their health'));
  await press('Save');
  await press('Change the note: Likes mint tea and a quiet place');
  await type('What to remember', 'Likes black tea');
  await press('Save');
  await press('Remove the note: Likes mint tea and a quiet place');
  const mine = { studio_id: 'stu_1', note_id: 'nte_1' };
  expect(sent.map(({ input }) => input)).toEqual([
    {
      studio_id: 'stu_1',
      person_id: 'per_5',
      content: {
        text: 'Has a sore knee',
        audience: 'instructors',
        sensitive: true,
        pinned: false,
      },
    },
    {
      ...mine,
      version: 3,
      content: { text: 'Likes black tea', audience: 'all_staff', sensitive: false, pinned: true },
    },
    mine,
  ]);
});
