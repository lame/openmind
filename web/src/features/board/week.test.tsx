// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { mats, photos, plan, working } from '../../testing/harbour-board.ts';
import { alertText, keeper, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

type Week = Schemas['PlannedWeek'];

const full: Week = {
  monday: '2027-01-04',
  limit_minutes: 1200,
  class_minutes: 360,
  written_minutes: 120,
  task_minutes: 900,
  without_time: 1,
};
const free: Week = {
  ...full,
  monday: '2027-01-11',
  class_minutes: 0,
  written_minutes: 0,
  task_minutes: 0,
  without_time: 0,
};
const late = { ...photos, plan: { ...plan, due_on: '2027-01-08' } };
const letter = {
  ...photos,
  task_id: 'tsk_3',
  plan: { ...plan, title: 'Newsletter', due_on: '2027-01-07', starts_on: '2027-01-06' },
  version: 9,
};
const started = {
  ...photos,
  task_id: 'tsk_4',
  state: 'in_progress' as const,
  plan: { ...plan, title: 'Paint the door' },
};

const calendar: Schemas['MyCalendar'] = {
  registered: true,
  connection: null,
  hours: { days: [1, 2, 3], from: '09:00:00', until: '17:30:00' },
};

const week = (
  shown: Partial<Schemas['WeekPlan']> = {},
  tasks: Schemas['TaskInfo'][] = [late, letter, started],
  permissions: readonly Schemas['Permission'][] = ['tasks.edit'],
) => ({
  ...working({ tasks }, permissions),
  '/api/v1/board/week-plan': { person_id: 'per_1', weeks: [full, free], suggestions: [], ...shown },
  '/api/v1/me/board-emails': { own: true, team: null },
  '/api/v1/me/calendar': calendar,
});

const region = (name: string) => screen.findByRole('region', { name });
const titlesIn = async (name: string) =>
  within(await region(name))
    .getAllByRole('listitem')
    .map((one) => within(one).getAllByRole('button')[0]?.textContent);

it('says how full each week is, and by what', async () => {
  open('/board?view=week', week());
  const loads = within(await region('How full the next weeks are')).getAllByRole('listitem');
  expect(loads.map(({ textContent }) => textContent)).toEqual([
    'Week of January 4, 202723 h of 20 h 3 h too muchClasses 6 h · Written under Hours 2 h · Tasks 15 h · 1 task without a planned time',
    'Week of January 11, 20270 min of 20 h ',
  ]);
  expect(screen.queryByRole('region', { name: 'Suggested days' })).toBeNull();
  expect(screen.queryByLabelText('Whose week')).toBeNull();
});

it('says so where nobody set how much someone works', async () => {
  open('/board?view=week', week({ weeks: [{ ...full, limit_minutes: null }] }));
  expect(await screen.findByText(/^Nobody has said how much/)).toBeTruthy();
  expect(screen.queryByText(/too much$/)).toBeNull();
});

it('moves only the suggestions that stay ticked', async () => {
  const sent = open('/board?view=week', {
    ...week({
      suggestions: [
        { task_id: 'tsk_1', title: plan.title, due_on: '2027-01-08', to: '2027-01-15' },
        { task_id: 'tsk_3', title: 'Newsletter', due_on: '2027-01-07', to: null },
        { task_id: 'tsk_4', title: 'Paint the door', due_on: '2027-01-07', to: '2027-01-14' },
      ],
    }),
    '/api/v1/tasks/move': {},
    '/api/v1/tasks/postpone': {},
  });
  (await screen.findByLabelText(/^Paint the door: from Thursday/)).click();
  expect(screen.getByLabelText(/^Newsletter: .*because no week has room$/)).toBeTruthy();
  await press('Move what is ticked');
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  expect(sent).toMatchObject([
    {
      path: '/api/v1/tasks/move',
      input: { task_id: 'tsk_1', version: 3, days: { starts_on: null, due_on: '2027-01-15' } },
    },
    {
      path: '/api/v1/tasks/postpone',
      input: { task_id: 'tsk_3', version: 9, to: 'backlog' },
    },
  ]);
});

it('stops at the first suggestion that is refused, and says why', async () => {
  const to = '2027-01-15';
  const sent = open('/board?view=week', {
    ...week({
      suggestions: [
        { task_id: 'tsk_1', title: plan.title, due_on: '2027-01-08', to },
        { task_id: 'tsk_3', title: 'Newsletter', due_on: '2027-01-07', to },
      ],
    }),
    '/api/v1/tasks/move': refused('changed_meanwhile'),
  });
  await press('Move what is ticked');
  expect(await alertText()).toBeTruthy();
  expect(sent).toHaveLength(1);
});

it('lists what is to do now in order, and changes the order', async () => {
  const waits = { ...photos, task_id: 'tsk_5', state: 'backlog' as const };
  const nextWeek = { ...late, task_id: 'tsk_6', plan: { ...plan, due_on: '2027-01-12' } };
  const sent = open('/board?view=week', {
    ...week({}, [late, letter, started, waits, nextWeek, mats]),
    '/api/v1/tasks/move': {},
  });
  expect(await titlesIn('To do this week')).toEqual([
    'Paint the door',
    'Photos for the newsletter',
    'Newsletter',
  ]);
  expect(await titlesIn('Next in the backlog')).toEqual(['Photos for the newsletter']);
  await press('Up: Newsletter');
  await waitFor(() => {
    expect(sent[0]?.input).toMatchObject({ task_id: 'tsk_3', before: 'tsk_1', days: null });
  });
  await press('Down: Photos for the newsletter');
  await waitFor(() => {
    // Right after the newsletter, so before what comes next on the board.
    expect(sent[1]?.input).toMatchObject({ task_id: 'tsk_1', before: 'tsk_6' });
  });
  const first = screen.getByRole('button', { name: 'Up: Paint the door' });
  expect(first.getAttribute('aria-disabled') ?? first.hasAttribute('disabled')).toBeTruthy();
});

it('shows the week of someone else to who looks after the team', async () => {
  const all = week({}, [late], ['tasks.edit', 'team.view', 'tasks.approve']);
  open('/board?view=week&who=per_2', {
    ...all,
    '/api/v1/board': {
      ...all['/api/v1/board'],
      tasks: [{ ...late, state: 'in_review' }],
    },
  });
  expect((await screen.findByLabelText<HTMLSelectElement>('Whose week')).value).toBe('per_2');
  expect(await screen.findByText('Nothing is planned for this week.')).toBeTruthy();
  // What waits for a look is theirs to look at, whoever did it.
  expect(await region('Waiting for a look')).toBeTruthy();
  expect(screen.queryByRole('region', { name: 'Emails about the board' })).toBeNull();
});

it('keeps which emails the reader wants', async () => {
  const sent = open('/board?view=week', {
    ...week(),
    '/api/v1/me/board-emails': [
      { own: true, team: true },
      { own: true, team: false },
    ],
    '/api/v1/me/board-emails/set': {},
  });
  const team = await screen.findByLabelText<HTMLInputElement>(/^The team:/);
  expect(team.checked).toBe(true);
  team.click();
  await waitFor(() => {
    expect(sent[0]).toMatchObject({
      path: '/api/v1/me/board-emails/set',
      input: { own: true, team: false },
    });
  });
  await waitFor(() => {
    expect(screen.getByLabelText<HTMLInputElement>(/^The team:/).checked).toBe(false);
  });
});

it('shows a box as it was when the choice was refused', async () => {
  open('/board?view=week', {
    ...week(),
    '/api/v1/me/board-emails/set': refused('not_allowed'),
  });
  const own = await screen.findByLabelText<HTMLInputElement>(/^Your tasks:/);
  own.click();
  expect(await alertText()).toBeTruthy();
  expect(screen.getByLabelText<HTMLInputElement>(/^Your tasks:/).checked).toBe(true);
});

it('connects the calendar of the reader, and comes back to this page', async () => {
  const kept = keeper();
  const left: string[] = [];
  const started = { challenge_id: 'cha_1', address: 'https://g.example/', browser_secret: 's' };
  const sent = open(
    '/board?view=week',
    { ...week(), '/api/v1/connections/start': started },
    { kept, leave: (address) => left.push(address) },
  );
  expect(
    await screen.findByText(
      'You work on tasks on Monday, Tuesday, and Wednesday, from 9:00 AM to 5:30 PM.',
    ),
  ).toBeTruthy();
  await press('Connect your Google Calendar');
  await waitFor(() => {
    expect(left).toEqual(['https://g.example/']);
  });
  expect(sent[0]?.input).toEqual({ apps: ['own_calendar'] });
  cleanup();
  open(
    '/connections/return#state=cha_1&code=4/abc',
    { ...week(), '/api/v1/connections/finish': { apps: ['own_calendar'] } },
    { kept },
  );
  expect(await region('Times in your Google Calendar')).toBeTruthy();
});

it('says what is wrong with the calendar, and how to mend or end it', async () => {
  const connection = {
    connection_id: 'con_1',
    account: 'ana@example.com',
    state: 'needs_sign_in',
    last_ok_at: null,
    newer_version: false,
    trouble: 'signed_out',
  };
  const sent = open('/board?view=week', {
    ...week(),
    '/api/v1/me/calendar': { ...calendar, connection },
    '/api/v1/connections/disconnect': {},
  });
  expect(await screen.findByText('Connected to ana@example.com')).toBeTruthy();
  expect(screen.getByText(/^The app no longer lets us in/)).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Connect it again' })).toBeTruthy();
  await press('Disconnect Google Calendar');
  await press('Disconnect');
  await waitFor(() => {
    expect(sent[0]?.input).toEqual({ connection_id: 'con_1' });
  });
});

it('keeps when the reader works, also before an app is registered', async () => {
  const sent = open('/board?view=week', {
    ...week(),
    '/api/v1/me/calendar': { ...calendar, registered: false },
    '/api/v1/me/work-hours/set': {},
  });
  expect(await screen.findByText(/^This can be used once an app is registered/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Connect your Google Calendar' })).toBeNull();
  await press('Change when you work');
  await type('From', '10:15');
  screen.getByLabelText('Monday').click();
  await press('Save');
  await waitFor(() => {
    expect(sent[0]?.input).toEqual({
      hours: { days: [2, 3], from: '10:15', until: '17:30' },
    });
  });
});
