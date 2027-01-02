// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { client } from '../../testing/harbour-visits.ts';
import { manager, office } from '../../testing/harbour-week.ts';
import { goOn, open, press, pressLast, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const course: Schemas['ServiceInfo'] = {
  service_id: 'svc_3',
  slug: 'beginners',
  kind: 'course',
  copy: { en: { name: 'Beginners', summary: '', description: '' } },
  minutes: 60,
  default_capacity: 8,
  delivery: 'in_person',
  version: 1,
};
const on = (day: string): Schemas['When'] => ({
  day,
  time: '18:00',
  starts_at: `${day}T23:00:00Z`,
  ends_at: `${day}T23:59:00Z`,
});
const run: Schemas['CourseRunInfo'] = {
  course_run_id: 'crs_1',
  service_id: 'svc_3',
  state: 'draft',
  places: 8,
  joined: 1,
  join_until: '2027-01-12T23:00:00Z',
  single_visits: false,
  sessions: [
    { session_id: 'ses_7', when: on('2027-01-12'), state: 'open' },
    { session_id: 'ses_8', when: on('2027-01-19'), state: 'cancelled' },
    { session_id: 'ses_9', when: on('2027-01-26'), state: 'open' },
  ],
  version: 3,
};
const answers = {
  ...office,
  '/api/v1/me': {
    ...manager,
    permissions: [...manager.permissions, { permission: 'bookings.edit' }],
  },
  '/api/v1/services': { items: [course] },
  '/api/v1/courses/office': { items: [run] },
};

it('plans a course on the days that are left', async () => {
  const sent = open('/courses', { ...answers, '/api/v1/courses/create': {} });
  await press('Plan a course');
  await type('Last day', '2027-01-27');
  await goOn(2);
  // It began with a Wednesday, tomorrow.
  expect(await screen.findByLabelText('Wednesday, January 6')).toBeTruthy();
  fireEvent.click(await screen.findByLabelText('Wednesday, January 13'));
  await type('Time', '18:30');
  await goOn(3);
  await type('Last day to join', '2027-01-05');
  await pressLast('Plan a course');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('Until what time that day', '20:00');
  await pressLast('Plan a course');
  await screen.findByText(
    'Only staff see it · 2 sessions · January 12, 2027 to January 26, 2027 · 1 of 8 joined',
  );
  expect(sent).toMatchObject([
    {
      input: {
        service_id: 'svc_3',
        days: ['2027-01-06', '2027-01-20', '2027-01-27'],
        plan: { time: '18:30', capacity: 8 },
        places: 8,
        join_until: '2027-01-06T01:00:00.000Z',
        draft: false,
      },
    },
  ]);
});

it('shows, changes and cancels a course, and takes someone out', async () => {
  const eve = { person_id: 'per_5', given_name: 'Eve', family_name: 'Hill', left: false };
  const sent = open('/courses', {
    ...answers,
    '/api/v1/courses/people': {
      items: [eve, { ...eve, person_id: 'per_6', given_name: 'Flo', left: true }],
    },
    '/api/v1/courses/open': {},
    '/api/v1/courses/change': {},
    '/api/v1/courses/leave': {},
    '/api/v1/courses/sessions/create': { session_id: 's', booked: 1, not_booked: ['per_6'] },
    '/api/v1/courses/cancel': {},
  });
  await press('Show it to everyone: Beginners');
  await press('Change: Beginners');
  await type('How many people can join', '9');
  await press('Save');
  await press('Who joined: Beginners');
  await press('Take them out: Eve Hill');
  await pressLast('Take them out');
  await press('Close');
  await press('Add a session: Beginners');
  await type('Day', '2027-02-02');
  await press('Add a session');
  expect(await screen.findByText(/1 person has a place in it. 1 person who joined/)).toBeTruthy();
  expect(await screen.findByText('Flo Hill')).toBeTruthy();
  await press('Close');
  await press('Cancel the course: Beginners');
  await press('Cancel the course');
  expect(sent.map(({ input }) => input)).toMatchObject([
    { course_run_id: 'crs_1' },
    { places: 9, join_until: '2027-01-12T23:00:00Z', version: 3 },
    { person_id: 'per_5' },
    { day: '2027-02-02', plan: { time: '18:00', capacity: 8 } },
    { reason: '' },
  ]);
});

it('can still make up for the last session of a course that is over', async () => {
  const over = { ...run, state: 'finished', places: 12 };
  const sent = open('/courses', {
    ...answers,
    '/api/v1/courses/office': { items: [over] },
    '/api/v1/courses/sessions/create': refused('wrong_fields', [
      { field: 'plan.capacity', code: 'wrong_form' },
    ]),
  });
  await press('Add a session: Beginners');
  await press('Add a session');
  expect(await screen.findByRole('alert')).toBeTruthy();
  // Everyone who joined needs a place.
  expect(sent).toMatchObject([{ input: { plan: { capacity: 12 } } }]);
  expect(screen.queryByRole('button', { name: 'Change: Beginners', hidden: true })).toBeNull();
});

it('tells everyone which courses can be joined, and until when', async () => {
  const shown: Schemas['PublicCourse'] = {
    course_run_id: 'crs_1',
    service_id: 'svc_3',
    places_left: 7,
    join_until: run.join_until,
    single_visits: false,
    sessions: run.sessions.map(({ session_id, when, state }) => ({
      session_id,
      when,
      cancelled: state === 'cancelled',
    })),
  };
  const late = { ...shown, course_run_id: 'crs_2', join_until: '2027-01-04T23:00:00Z' };
  open('/', {
    ...client,
    '/api/v1/services': { items: [course] },
    '/api/v1/courses': { items: [shown, late], time_zone: 'America/New_York' },
  });
  expect(
    await screen.findByText(/^7 places left · To join until Tuesday, January 12, 6:00/),
  ).toBeTruthy();
  expect(await screen.findByText('It is too late to join.')).toBeTruthy();
});
