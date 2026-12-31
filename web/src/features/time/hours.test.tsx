// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { atWork, card, letter, printer, team, week } from '../../testing/harbour-hours.ts';
import { alertText, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const LEADS = ['tasks.edit', 'team.view', 'team.edit'] as const;
const saved = { time_line_id: 'tim_9' };

const pick = (label: string, value: string) => {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
};

it('shows the week by day, with what was written by someone else', async () => {
  open('/hours', atWork());
  const monday = await screen.findByRole('region', {
    name: /Monday, January 4 · 1 h 30 min/,
  });
  expect(within(monday).getByRole('listitem').textContent).toContain('Newsletter · 1 h 30 min');
  const tuesday = screen.getByRole('region', {
    name: /Tuesday, January 5 · 15 min/,
  });
  expect(tuesday.textContent).toContain('Called the printer · 15 min');
  expect(tuesday.textContent).toContain('Written by Bo Lin');
  // Only those who look after the team see the others.
  expect(screen.queryByRole('link', { name: 'Team' })).toBeNull();
});

it('writes time down for a task, in hours', async () => {
  const sent = open('/hours', {
    ...atWork(),
    '/api/v1/time-cards/lines/save': saved,
  });
  await press('Add time');
  pick('What for', 'tsk_2');
  await type('Hours', '1:45');
  await press('Save');
  expect(sent).toMatchObject([
    {
      input: {
        studio_id: 'stu_1',
        person_id: 'per_1',
        time_line_id: null,
        plan: { day: '2027-01-05', task_id: 'tsk_2', minutes: 105, note: '' },
      },
    },
  ]);
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});

it('asks what it was when it was for no task, and for hours that can be read', async () => {
  const sent = open('/hours', atWork());
  await press('Add time');
  await type('Hours', 'two');
  await press('Save');
  expect(await alertText()).not.toBe('');
  expect(sent).toHaveLength(0);
  expect(screen.getByLabelText('Note').getAttribute('aria-invalid')).toBe('true');
  expect(screen.getByLabelText('Hours').getAttribute('aria-invalid')).toBe('true');
});

it('changes a line whose task is no longer among those to choose from', async () => {
  const old = {
    ...letter,
    plan: { ...letter.plan, task_id: 'tsk_8' },
    task: 'Old flyer',
  };
  const sent = open('/hours', {
    ...atWork({ lines: [old] }),
    '/api/v1/time-cards/lines/save': saved,
  });
  await press('Change: Old flyer');
  await type('Hours', '2');
  await press('Save');
  expect(sent).toMatchObject([
    {
      input: {
        time_line_id: 'tim_1',
        plan: { task_id: 'tsk_8', minutes: 120 },
      },
    },
  ]);
});

it('takes a line away', async () => {
  const sent = open('/hours', {
    ...atWork(),
    '/api/v1/time-cards/lines/remove': {},
  });
  await press('Take away: Called the printer');
  expect(sent).toMatchObject([{ input: { time_line_id: 'tim_2' } }]);
});

it('proposes what was finished, with the hours that were planned', async () => {
  const suggestions = [{ task_id: 'tsk_3', title: 'Order mats', day: '2027-01-04', minutes: 60 }];
  const sent = open('/hours', {
    ...atWork({ suggestions }),
    '/api/v1/time-cards/lines/save': saved,
  });
  await press('Add time: Order mats');
  await press('Save');
  expect(sent).toMatchObject([
    { input: { plan: { day: '2027-01-04', task_id: 'tsk_3', minutes: 60 } } },
  ]);
});

it('sends a week, and asks why when it is longer than agreed with its classes', async () => {
  const classes = [{ name: 'Flow', day: '2027-01-04', time: '09:00', minutes: 60 }];
  const limits = { usual_minutes: 60, most_minutes: 120 };
  const sent = open('/hours', {
    ...atWork({ classes, limits, left_minutes: 75 }),
    '/api/v1/time-cards/send': {},
  });
  const sums = await screen.findByRole('region', { name: 'Week total' });
  expect(sums.textContent).toContain('With classes2 h 45 min');
  expect(sums.textContent).toContain('usually 1 h · at most 2 h');
  expect(sums.textContent).toContain('1 h 15 min');
  await press('Send the week');
  await alertText();
  expect(sent).toHaveLength(0);
  await type('Why it is longer', 'The open day');
  await press('Send the week');
  expect(sent).toMatchObject([
    {
      input: {
        person_id: 'per_1',
        monday: '2027-01-04',
        reason: 'The open day',
        version: 3,
      },
    },
  ]);
});

it('leaves an approved week alone', async () => {
  open('/hours', atWork({ week: { ...week, state: 'approved', decided_by: 'Cy Fox' } }));
  expect(await screen.findByText('Approved by Cy Fox')).toBeTruthy();
  for (const name of ['Add time', 'Send the week', 'Take away: Newsletter', 'Give it back']) {
    expect(screen.queryByRole('button', { name })).toBeNull();
  }
});

it('says why a week was given back', async () => {
  const back = {
    ...week,
    returned_because: 'Is Tuesday missing?',
    decided_by: 'Cy Fox',
  };
  open('/hours', atWork({ week: back }));
  expect(await screen.findByText('Cy Fox gave it back: Is Tuesday missing?')).toBeTruthy();
});

it('shows a manager the hours of the team, and what waits', async () => {
  open('/hours?view=team', atWork({}, LEADS));
  const all = await screen.findByRole('region', { name: 'Team' });
  const [ana, bo] = within(all).getAllByRole('listitem');
  expect(ana?.textContent).toContain(
    '10 h and 1 h of classes · usually 8 h · at most 10 h · Longer than agreed · Sent, waits to be approved',
  );
  expect(ana?.textContent).toContain('Why it is longer: The open day');
  expect(bo?.textContent).toContain('0 min');
  const waiting = screen.getByRole('region', {
    name: 'Waiting to be approved',
  });
  const link = within(waiting).getByRole('link', { name: 'Ana Diaz' });
  expect(link.getAttribute('href')).toContain('person=per_1');
});

const bos: Partial<Schemas['TimeCard']> = {
  person_id: 'per_2',
  person: 'Bo Lin',
  week: { ...week, state: 'sent', version: 4 },
  lines: [printer],
};

it('lets a manager approve a week, or give it back with a reason', async () => {
  const sent = open('/hours?person=per_2&day=2027-01-04', {
    ...atWork(bos, LEADS),
    '/api/v1/time-cards/approve': {},
    '/api/v1/time-cards/give-back': refused('changed_meanwhile'),
  });
  expect(await screen.findByText('The hours of Bo Lin')).toBeTruthy();
  await press('Approve');
  const which = {
    studio_id: 'stu_1',
    person_id: 'per_2',
    monday: '2027-01-04',
    version: 4,
  };
  await waitFor(() => {
    expect(sent).toMatchObject([{ input: which }]);
  });
  await press('Give it back');
  const dialog = await screen.findByRole('dialog');
  await type('What is wrong with it', 'Is Tuesday missing?');
  fireEvent.click(within(dialog).getByRole('button', { name: 'Give it back' }));
  await alertText();
  expect(sent[1]).toMatchObject({
    input: { ...which, because: 'Is Tuesday missing?' },
  });
});

it('writes for the person whose card it is', async () => {
  const sent = open('/hours?person=per_2', {
    ...atWork(bos, LEADS),
    '/api/v1/time-cards/lines/save': saved,
  });
  await press('Add time');
  await type('Hours', '1');
  await type('Note', 'Swept the floor');
  await press('Save');
  expect(sent).toMatchObject([{ input: { person_id: 'per_2' } }]);
});

it('sets how much someone works, where empty means that nobody says it', async () => {
  const sent = open('/hours?view=team', {
    ...atWork({}, LEADS),
    '/api/v1/time-cards/limits': {},
  });
  await screen.findByRole('region', { name: 'Team' });
  fireEvent.click(screen.getAllByRole('button', { name: 'Set hours' })[0] ?? document.body);
  await type('Hours in a normal week', '');
  await type('Hours at most', '12.5');
  await press('Save');
  expect(sent).toMatchObject([
    {
      input: {
        person_id: 'per_1',
        limits: { usual_minutes: null, most_minutes: 750 },
      },
    },
  ]);
});

const pay: Schemas['PayHours'] = {
  from: '2027-01-04',
  until: '2027-01-17',
  lines: [
    {
      person_id: 'per_1',
      person: 'Ana Diaz',
      day: '2027-01-04',
      task: 'Newsletter',
      note: '=1+1',
      minutes: 90,
      state: 'approved',
    },
    {
      person_id: 'per_1',
      person: 'Ana Diaz',
      day: '2027-01-12',
      task: null,
      note: 'Printer, again',
      minutes: 15,
      state: 'open',
    },
  ],
};

it('makes a file for payroll that says what is not approved', async () => {
  const files: string[][] = [];
  open(
    '/hours?view=pay',
    {
      ...atWork({}, ['tasks.edit', 'team.view']),
      '/api/v1/time-cards': {
        ...team,
        pay_period: { first_monday: '2027-01-04', weeks: 2 },
      },
      '/api/v1/time-cards/pay-hours': pay,
    },
    {
      saveText: (text, name) => {
        files.push([name, text]);
      },
    },
  );
  const row = await screen.findByRole('row', { name: /Ana Diaz/ });
  expect(row.textContent).toBe('Ana Diaz1 h 30 min15 min');
  // Who only sees the hours does not say how often the studio pays.
  expect(screen.queryByRole('button', { name: 'Set the pay period' })).toBeNull();
  await press('Download for payroll');
  expect(files).toEqual([
    [
      'hours-2027-01-04-2027-01-17.csv',
      [
        '\uFEFFPerson,Day,Task,Note,Hours,Minutes,State',
        "Ana Diaz,2027-01-04,Newsletter,'=1+1,1.5,90,Approved",
        'Ana Diaz,2027-01-12,,"Printer, again",0.25,15,Not sent yet',
        '',
      ].join('\r\n'),
    ],
  ]);
});

it('asks how often the studio pays before there is anything to pay', async () => {
  const sent = open('/hours?view=pay', {
    ...atWork({}, LEADS),
    '/api/v1/time-cards/pay-period': {},
  });
  expect(await screen.findByText('The pay period has not been set yet.')).toBeTruthy();
  await press('Set the pay period');
  pick('How long a pay period is', '4');
  await press('Save');
  expect(sent).toMatchObject([
    {
      input: {
        studio_id: 'stu_1',
        period: { first_monday: '2027-01-04', weeks: 4 },
      },
    },
  ]);
});

it('offers no week that is still to come', async () => {
  open('/hours', atWork());
  await screen.findByRole('button', { name: 'Earlier week' });
  expect(screen.queryByRole('button', { name: 'Later week' })).toBeNull();
  cleanup();
  open('/hours?day=2026-12-30', atWork({ monday: '2026-12-28', lines: card.lines }));
  expect(await screen.findByRole('button', { name: 'Later week' })).toBeTruthy();
});

it('lets a manager send the week of someone who has left', async () => {
  const left = { ...bos, week };
  const sent = open('/hours?person=per_2', {
    ...atWork(left, LEADS),
    '/api/v1/time-cards/send': {},
  });
  await press('Send the week');
  expect(sent).toMatchObject([{ input: { person_id: 'per_2', version: 3 } }]);
});

it('shows who only looks after the team no card of their own', async () => {
  open('/hours', atWork({}, ['team.view']));
  expect(await screen.findByRole('region', { name: 'Waiting to be approved' })).toBeTruthy();
  expect(screen.getByRole('link', { name: 'Hours' })).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'My hours' })).toBeNull();
});

it('leads back to the weeks before', async () => {
  const earlier = [
    { monday: '2026-12-28', state: 'open', minutes: 7 },
    { monday: '2026-12-21', state: 'approved', minutes: 125 },
  ] as const;
  open('/hours', {
    ...atWork(),
    '/api/v1/time-cards/one?studio_id=stu_1': { ...card, earlier },
    '/api/v1/time-cards/one?studio_id=stu_1&day=2026-12-28': {
      ...card,
      monday: '2026-12-28',
      lines: [],
      earlier,
    },
  });
  expect(await screen.findByText('2 h 5 min · Approved')).toBeTruthy();
  expect(screen.getByText('7 min · Not sent yet')).toBeTruthy();
  await press('Open: Week of December 28, 2026');
  expect(await screen.findByText('Nothing is written down this week.')).toBeTruthy();
});
