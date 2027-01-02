// @vitest-environment happy-dom
import { cleanup, createEvent, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import {
  board,
  kinds,
  lanes,
  mats,
  photos,
  plan,
  spring,
  working,
} from '../../testing/harbour-board.ts';
import {
  alertText,
  NEVER,
  open,
  press,
  pressLast,
  refused,
  remembers,
  type,
} from '../../testing/screen.tsx';

afterEach(cleanup);

const cardsIn = async (column: string): Promise<(string | null)[]> =>
  within(await screen.findByRole('region', { name: column }))
    .queryAllByRole('listitem')
    .map((one) => within(one).getAllByRole('button')[0]?.textContent ?? null);

const card = (name: RegExp) => screen.findByRole('button', { name });

/** Drags a card onto a column or another card. */
function drag(what: HTMLElement, onto: Element): void {
  const kept = new Map<string, string>();
  const dataTransfer = {
    setData: (kind: string, text: string) => kept.set(kind, text),
    getData: (kind: string) => kept.get(kind) ?? '',
  };
  for (const [name, place] of [
    ['dragStart', what],
    ['dragOver', onto],
    ['drop', onto],
  ] as const) {
    const event = createEvent[name](place);
    Object.defineProperty(event, 'dataTransfer', { value: dataTransfer });
    fireEvent(place, event);
  }
}

const looked = {
  ...photos,
  state: 'in_review' as const,
  plan: { ...plan, review: 'needed' as const },
};

it('shows each task in its column, with what matters about it', async () => {
  open(
    '/board?who=all',
    working({
      projects: [spring],
      tasks: [
        {
          ...photos,
          plan: {
            ...plan,
            project_id: 'prj_1',
            due_on: '2027-01-04',
            priority: 'high',
          },
          planned_minutes: 90,
          comments: 2,
        },
        {
          ...mats,
          state: 'in_review',
          plan: { ...mats.plan, review: 'needed', due_on: '2027-01-09' },
        },
        { ...mats, task_id: 'tsk_3', state: 'backlog' },
        { ...mats, task_id: 'tsk_4', state: 'cancelled' },
      ],
    }),
  );
  expect(await cardsIn('To do')).toEqual([
    'Photos for the newsletterLate, was due January 4, 2027 · High priorityAna DiazSpring workshop1 h 30 min · 2 comments',
  ]);
  expect(await cardsIn('In review')).toEqual([
    'Clean the matsNobody yetDue January 9, 2027Needs a look',
  ]);
  expect(await cardsIn('Done')).toEqual([]);
});

it('shows a row for each part of the work, and one for what is in none', async () => {
  open(
    '/board?who=all',
    working({
      lanes,
      tasks: [{ ...photos, plan: { ...plan, task_lane_id: 'tln_1' } }, mats],
    }),
  );
  const row = await screen.findByRole('region', { name: 'Marketing' });
  expect(within(row).getAllByRole('listitem')).toHaveLength(1);
  expect(screen.getByRole('region', { name: 'Building' })).toBeTruthy();
  const loose = screen.getByRole('region', { name: 'No row' });
  expect(within(loose).getByRole('button', { name: /^Clean the mats/ })).toBeTruthy();
});

it('moves a card by dragging it, and shows it there at once', async () => {
  const sent = open('/board?who=all', { ...working(), '/api/v1/tasks/move': NEVER });
  const column = (await screen.findByRole('region', { name: 'In progress' })).firstElementChild;
  expect(column).not.toBeNull();
  drag(await card(/^Clean the mats/), column ?? document.body);
  expect(sent).toMatchObject([
    {
      path: '/api/v1/tasks/move',
      input: {
        task_id: 'tsk_2',
        state: 'in_progress',
        task_lane_id: null,
        before: null,
        version: 7,
      },
    },
  ]);
  expect(await cardsIn('In progress')).toHaveLength(1);
  // One move waits for the other, because the second needs the version that the first makes.
  expect((await card(/^Photos/)).getAttribute('draggable')).toBe('false');
  drag(await card(/^Photos/), column ?? document.body);
  expect(sent).toHaveLength(1);
});

it('puts a card before the one it is dropped on, and says why it goes back', async () => {
  const sent = open('/board?who=all', {
    ...working(),
    '/api/v1/tasks/move': refused('needs_review'),
  });
  drag(await card(/^Clean the mats/), await card(/^Photos/));
  await waitFor(() => {
    expect(sent[0]?.input).toMatchObject({
      task_id: 'tsk_2',
      state: 'todo',
      before: 'tsk_1',
    });
  });
  expect(await alertText()).toBe('Someone else has to look at this task before it is done.');
  expect((await cardsIn('To do'))[0]).toMatch(/^Photos/);
});

it('adds a task with the hours its kind usually takes', async () => {
  const sent = open('/board?who=per_2', {
    ...working({ kinds, lanes }),
    '/api/v1/tasks/create': { task_id: 'tsk_9' },
  });
  await press('Add a task');
  await press('Save');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  await type('Title', 'January letter');
  await type('Kind of task', 'tkd_1');
  expect(
    await screen.findByText('Such as 1:45, 1.5 or 20 min. Empty means 1 h 30 min, as usual.'),
  ).toBeTruthy();
  await type('Planned time', 'long');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('Planned time', '2.25');
  await type('Due', '2027-01-20');
  await press('Save');
  await waitFor(() => {
    expect(sent[0]?.input).toEqual({
      studio_id: 'stu_1',
      state: 'todo',
      plan: {
        ...plan,
        title: 'January letter',
        person_id: 'per_2',
        task_kind_id: 'tkd_1',
        due_on: '2027-01-20',
        minutes: 135,
      },
    });
  });
});

const tick = async (name: string): Promise<void> => {
  fireEvent.click(await screen.findByRole('checkbox', { name }));
};
const isGone = (name: RegExp) =>
  waitFor(() => {
    expect(screen.queryByRole('button', { name })).toBeNull();
  });

it('begins with the tasks of the reader, and shows those of others when asked', async () => {
  open('/board', working({ projects: [spring] }));
  expect(await card(/^Photos/)).toBeTruthy();
  expect(screen.getByText('Your tasks')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Clean the mats/ })).toBeNull();
  await press(/^Filters/);
  await tick('Nobody yet');
  expect(await card(/^Clean the mats/)).toBeTruthy();
  await tick('Ana Diaz');
  await isGone(/^Photos/);
  expect(screen.getByRole('button', { name: 'Filters (1)' })).toBeTruthy();
  await press('Show the whole board');
  expect(await screen.findByRole('button', { name: 'Filters' })).toBeTruthy();
  expect(await card(/^Photos/)).toBeTruthy();
  await type('Project', 'prj_1');
  await isGone(/^Photos/);
  expect(screen.getByText('No task fits what you chose.')).toBeTruthy();
});

it('begins with everyone for a reader without a task', async () => {
  open('/board', working({ tasks: [mats] }));
  expect(await card(/^Clean the mats/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Only yours' })).toBeNull();
});

const dueOn = (task: typeof photos, due_on: string | null, more = {}) => ({
  ...task,
  plan: { ...task.plan, due_on },
  ...more,
});

it('leads to what is late, due today, or waits for a look', async () => {
  const waits = { ...looked, task_id: 'tsk_3', review_since: '2027-01-05T02:00:00Z' };
  open(
    '/board?who=all',
    working({
      lanes,
      tasks: [
        dueOn(photos, '2027-01-04'),
        dueOn(mats, '2027-01-05'),
        {
          ...waits,
          person: 'Bo Lin',
          plan: { ...waits.plan, person_id: 'per_2', title: 'Song list' },
        },
      ],
    }),
  );
  expect((await card(/^Clean the mats/)).textContent).toContain('Due today');
  // On the clock of the studio it was still the day before.
  expect((await card(/^Song list/)).textContent).toContain(
    'Waiting for a look since January 4, 2027',
  );
  await press('1 late');
  await isGone(/^Clean the mats/);
  expect(await card(/^Photos/)).toBeTruthy();
  await press('1 late');
  await press('1 due today');
  await isGone(/^Photos/);
  expect(await card(/^Clean the mats/)).toBeTruthy();
  await press(/^Filters/);
  fireEvent.click(screen.getByRole('radio', { name: 'Waiting for a look' }));
  expect(await card(/^Song list/)).toBeTruthy();
  await isGone(/^Clean the mats/);
});

it('folds rows, and remembers it on this device', async () => {
  const tasks = [
    dueOn({ ...photos, plan: { ...plan, task_lane_id: 'tln_1' } }, '2027-01-04'),
    { ...mats, plan: { ...mats.plan, task_lane_id: 'tln_2' } },
  ];
  const lasting = remembers();
  open('/board?who=all', working({ lanes, tasks }), { lasting });
  const marketing = 'Marketing 1 task 1 late';
  await press(marketing);
  const isOpen = (name: string) =>
    screen.getByRole('button', { name }).getAttribute('aria-expanded') === 'true';
  expect(isOpen(marketing)).toBe(false);
  cleanup();

  open('/board?who=all', working({ lanes, tasks }), { lasting });
  await screen.findByRole('button', { name: marketing });
  expect(isOpen(marketing)).toBe(false);
  expect(isOpen('Building 1 task')).toBe(true);
  // A search in the page opens the row that it finds something in.
  const inside = screen.getByRole('button', { name: marketing }).getAttribute('aria-controls');
  const place = document.getElementById(inside ?? '');
  expect(place?.getAttribute('hidden')).toBe('until-found');
  fireEvent(place ?? document.body, new Event('beforematch'));
  expect(isOpen(marketing)).toBe(true);
  await press('Close all rows');
  expect(isOpen('Building 1 task')).toBe(false);
  // Whoever looks for something sees it, in open rows.
  await press('1 late');
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: /^Building/ })).toBeNull();
  });
  expect(await card(/^Photos/)).toBeTruthy();
});

it('brings a card on with its own button', async () => {
  const sent = open('/board', { ...working(), '/api/v1/tasks/move': NEVER });
  await press('Start it: Photos for the newsletter');
  expect(sent[0]?.input).toEqual({
    task_id: 'tsk_1',
    version: 3,
    state: 'in_progress',
    task_lane_id: null,
    before: null,
    days: null,
    priority: null,
    comment: '',
  });
  expect(await cardsIn('In progress')).toHaveLength(1);
  // The keyboard goes with it.
  expect(document.activeElement?.textContent).toContain('Photos for the newsletter');
});

it('keeps the keyboard on a card that the server sends back, and on the board without it', async () => {
  open('/board', { ...working(), '/api/v1/tasks/move': refused('changed_meanwhile') });
  await press('Start it: Photos for the newsletter');
  await alertText();
  expect(await cardsIn('To do')).toHaveLength(1);
  expect(document.activeElement?.textContent).toContain('Photos for the newsletter');
  cleanup();

  const late = dueOn(photos, '2027-01-04');
  open('/board?when=late', {
    ...working(),
    '/api/v1/board': [
      { ...board, tasks: [late] },
      { ...board, tasks: [{ ...late, state: 'done' }] },
    ],
    '/api/v1/tasks/move': {},
  });
  await press('Start it: Photos for the newsletter');
  await screen.findByText('No task fits what you chose.');
  await waitFor(() => {
    expect(document.activeElement?.textContent).toBe('No task fits what you chose.');
  });
});

it('does not turn to other tasks while the page is open', async () => {
  const cancelled = { ...photos, state: 'cancelled' };
  open('/board', {
    ...working(),
    '/api/v1/board': [
      { ...board, tasks: [cancelled, mats] },
      { ...board, tasks: [photos, mats] },
    ],
    '/api/v1/tasks/move': {},
  });
  // One that was given up is nothing to begin with.
  await press('Start it: Clean the mats');
  expect(await card(/^Photos/)).toBeTruthy();
  expect(screen.getByRole('button', { name: /^Clean the mats/ })).toBeTruthy();
});

it('asks why a card goes back that waited for a look', async () => {
  const sent = open('/board', {
    ...working({ tasks: [looked] }),
    '/api/v1/tasks/move': {},
  });
  const column = (await screen.findByRole('region', { name: 'To do' })).firstElementChild;
  drag(await card(/^Photos/), column ?? document.body);
  await screen.findByRole('dialog', { name: 'Send back: Photos for the newsletter' });
  await press('Send back');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('What still has to change', 'The date is wrong.');
  await press('Send back');
  await waitFor(() => {
    expect(sent[0]?.input).toMatchObject({ state: 'todo', comment: 'The date is wrong.' });
  });
});

it('decides about what was left from before this week, one after the other', async () => {
  const tasks = [
    dueOn(photos, '2026-12-30'),
    dueOn({ ...photos, task_id: 'tsk_3', plan: { ...plan, title: 'Poster' } }, '2027-01-01'),
    dueOn({ ...photos, task_id: 'tsk_4', plan: { ...plan, title: 'Flyer' } }, '2027-01-04'),
  ];
  const sent = open('/board', { ...working({ tasks }), '/api/v1/tasks/postpone': {} });
  expect(await screen.findByText('2 tasks are left from before this week.')).toBeTruthy();
  await press('Decide what to do');
  await type('Photos for the newsletter', 'this_week');
  await type('Poster', 'backlog');
  await press('Save');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([
      { task_id: 'tsk_1', to: 'this_week', reason: '', version: 3 },
      { task_id: 'tsk_3', to: 'backlog', reason: '', version: 3 },
    ]);
  });
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});

it('puts a task off, and back again', async () => {
  const before = dueOn({ ...photos, plan: { ...plan, project_id: 'prj_1' } }, '2027-01-06');
  const after = { ...dueOn(before, '2027-01-13'), version: 4, carried_from: '2027-01-04' };
  const soon = { ...spring, plan: { ...spring.plan, due_on: '2027-01-08' } };
  const said = (task: typeof photos) => ({ studio_id: 'stu_1', task, log: [] });
  const sent = open('/board?task=tsk_1', {
    ...working({ tasks: [before], projects: [soon] }),
    '/api/v1/tasks/one': [said(before), said(after)],
    '/api/v1/tasks/postpone': {},
    '/api/v1/tasks/move': {},
  });
  await press("Can't fit this week");
  expect(screen.getByText('Its project is due January 8, 2027, before that.')).toBeTruthy();
  expect(screen.getByRole('radio', { name: 'Next week, due January 13, 2027' })).toBeTruthy();
  await type('Why', 'Two photo days.');
  await press('Put it off');
  await waitFor(() => {
    expect(sent[0]?.input).toEqual({
      task_id: 'tsk_1',
      to: 'next_week',
      reason: 'Two photo days.',
      version: 3,
    });
  });
  expect(await screen.findByText(/Carried over/)).toBeTruthy();
  await press('Put it back');
  await waitFor(() => {
    expect(sent[1]?.input).toMatchObject({
      state: 'todo',
      version: 4,
      days: { starts_on: null, due_on: '2027-01-06' },
    });
  });
});

it('gives a task a day with one press', async () => {
  const begun = dueOn({ ...photos, plan: { ...plan, starts_on: '2027-01-07' } }, '2027-01-08');
  const sent = open('/board?task=tsk_1', {
    ...working({ tasks: [begun, dueOn(mats, null)] }),
    ...one(begun),
    '/api/v1/tasks/move': {},
  });
  await press('Set the day');
  await press('Tomorrow, Wednesday, January 6');
  await waitFor(() => {
    // It stays in its place, and does not end before it begins.
    expect(sent[0]?.input).toMatchObject({
      state: 'todo',
      before: 'tsk_2',
      days: { starts_on: null, due_on: '2027-01-06' },
    });
  });
});

it('writes down what someone has just done, in the row and project that are shown', async () => {
  const sent = open('/board?lane=tln_1&project=prj_1', {
    ...working({ lanes, projects: [spring] }),
    '/api/v1/tasks/create': { task_id: 'tsk_9' },
  });
  await press('Add a task');
  await type('Title', 'Fixed the door');
  await type('Where it begins', 'backlog');
  await waitFor(() => {
    expect(screen.queryByLabelText('Due')).toBeNull();
  });
  await type('Where it begins', 'done');
  await press('Save');
  await waitFor(() => {
    expect(sent[0]?.input).toMatchObject({
      state: 'done',
      plan: { task_lane_id: 'tln_1', project_id: 'prj_1', person_id: 'per_1' },
    });
  });
});

const one = (task = photos, log: unknown[] = []) => ({
  '/api/v1/tasks/one': { studio_id: 'stu_1', task, log },
});

it('tells what happened to a task, and takes a comment', async () => {
  const at = '2027-01-05T14:00:00Z';
  const line = (what: string, was: string | null, is_now: string | null) => ({
    at,
    person: 'Bo Lin',
    by_program: what === 'comment',
    what,
    was,
    is_now,
  });
  const sent = open('/board', {
    ...working(),
    ...one({ ...photos, plan: { ...plan, notes: 'Bring the camera.' } }, [
      line('made', null, 'backlog'),
      line('state', 'backlog', 'todo'),
      line('minutes', null, '105'),
      line('due_on', '2027-01-05', null),
      line('person', 'Ana Diaz', 'Bo Lin'),
      line('comment', null, 'Half of it is ready.'),
    ]),
    '/api/v1/tasks/comment': {},
  });
  fireEvent.click(await card(/^Photos/));
  const dialog = within(await screen.findByRole('dialog', { name: 'Photos for the newsletter' }));
  expect(await dialog.findByText('Bring the camera.')).toBeTruthy();
  expect(
    dialog.getAllByRole('listitem').map((item) => item.querySelectorAll('p')[1]?.textContent),
  ).toEqual([
    'Added: Backlog',
    'Where it is: Backlog → To do',
    'Planned time: 1 h 45 min',
    'Due: January 5, 2027',
    'Who does it: Ana Diaz → Bo Lin',
    'Half of it is ready.',
  ]);
  expect(dialog.getByText(/^Bo Lin, through a program/)).toBeTruthy();
  await type('Say something about it', 'Thank you!');
  await press('Send');
  await waitFor(() => {
    expect(sent[0]).toMatchObject({
      path: '/api/v1/tasks/comment',
      input: { task_id: 'tsk_1', text: 'Thank you!' },
    });
  });
});

it('changes and moves a task without a mouse', async () => {
  const sent = open('/board?task=tsk_1', {
    ...working({ lanes }),
    ...one(),
    '/api/v1/tasks/change': {},
    '/api/v1/tasks/move': {},
  });
  await press('Change');
  await type('Title', 'Better photos');
  await press('Save');
  await waitFor(() => {
    expect(sent[0]?.input).toEqual({
      task_id: 'tsk_1',
      version: 3,
      plan: { ...plan, title: 'Better photos' },
    });
  });
  await press('Move');
  // The page behind it has one too, to look for a row.
  fireEvent.change(screen.getAllByLabelText('Row').at(-1) ?? document.body, {
    target: { value: 'tln_2' },
  });
  // It stays where it was in its column unless someone says so.
  expect(screen.getByLabelText('Before')).toHaveProperty('value', 'tsk_2');
  fireEvent.click(screen.getAllByRole('button', { name: 'Move' }).at(-1) ?? document.body);
  await waitFor(() => {
    expect(sent[1]?.input).toEqual({
      task_id: 'tsk_1',
      version: 3,
      state: 'todo',
      task_lane_id: 'tln_2',
      before: 'tsk_2',
      days: null,
      priority: null,
      comment: '',
    });
  });
  await press('Start it');
  await waitFor(() => {
    expect(sent[2]?.input).toMatchObject({
      state: 'in_progress',
      before: null,
    });
  });
  await pressLast('Close');
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});

it('lets only who may look over the work of others finish what needs a look', async () => {
  open('/board?task=tsk_1', {
    ...working({ tasks: [looked] }),
    ...one(looked),
  });
  await screen.findByRole('button', { name: 'Move' });
  expect(screen.queryByRole('button', { name: 'Done' })).toBeNull();
  await press('Move');
  expect(screen.queryByRole('option', { name: 'Done' })).toBeNull();
  await press('Cancel');
  await press('Change');
  expect(screen.queryByRole('radio', { name: 'No' })).toBeNull();
  cleanup();

  const sent = open('/board?task=tsk_1', {
    ...working({ tasks: [looked] }, ['tasks.edit', 'tasks.approve']),
    ...one(looked),
    '/api/v1/tasks/move': {},
  });
  await press('Done');
  await waitFor(() => {
    expect(sent[0]?.input).toMatchObject({ state: 'done' });
  });
});

const waiting = (id: string, title: string, more = {}, planMore = {}) => ({
  ...photos,
  task_id: id,
  state: 'backlog' as const,
  plan: { ...plan, title, ...planMore },
  planned_minutes: 45,
  ...more,
});

it('shows the backlog of each person, the most urgent first, and plans what is in it', async () => {
  const sent = open('/board?view=backlog', {
    ...working({
      tasks: [
        waiting('tsk_1', 'Letter'),
        waiting('tsk_2', 'Shelf', { person: null }, { person_id: null }),
        waiting('tsk_3', 'Song list', {}, { priority: 'high' }),
        waiting('tsk_4', 'Door', { carried_from: '2026-12-28' }, { priority: 'low' }),
      ],
    }),
    '/api/v1/tasks/move': {},
  });
  await screen.findByRole('heading', { name: 'Ana Diaz · 3 tasks · 2 h 15 min' });
  expect(screen.getAllByRole('heading').map((one) => one.textContent)).toEqual([
    'Tasks',
    'Ana Diaz · 3 tasks · 2 h 15 min',
    'Carried over',
    'High',
    'Medium',
    'Nobody yet · 1 task · 45 min',
    'Medium',
  ]);
  await press('Plan it: Letter');
  await type('Another day', '2027-01-20');
  await press('Plan it');
  await waitFor(() => {
    expect(sent[0]?.input).toMatchObject({
      task_id: 'tsk_1',
      state: 'todo',
      days: { starts_on: null, due_on: '2027-01-20' },
    });
  });
});

it('sorts the backlog with buttons and by dragging', async () => {
  const sent = open('/board?view=backlog', {
    ...working({
      tasks: [
        waiting('tsk_1', 'Letter'),
        waiting('tsk_2', 'Shelf'),
        waiting('tsk_3', 'Song list', {}, { priority: 'high' }),
      ],
    }),
    '/api/v1/tasks/move': {},
  });
  const last = async (count: number) => {
    await waitFor(() => {
      expect(sent).toHaveLength(count);
    });
    await waitFor(() => {
      expect(screen.queryAllByRole('button', { busy: true })).toEqual([]);
    });
    return sent.at(-1)?.input;
  };
  await press('Up: Shelf');
  expect(await last(1)).toMatchObject({ task_id: 'tsk_2', before: 'tsk_1', priority: null });
  await press('Up: Letter');
  expect(await last(2)).toMatchObject({ task_id: 'tsk_1', before: null, priority: 'high' });
  await press('Down: Song list');
  expect(await last(3)).toMatchObject({ task_id: 'tsk_3', before: 'tsk_1', priority: 'medium' });
  await press('Up: Song list');
  drag(screen.getByText('Shelf'), screen.getByText('Song list'));
  expect(await last(4)).toMatchObject({ task_id: 'tsk_2', before: 'tsk_3', priority: 'high' });
});

it('shows open projects with their tasks on a line of time', async () => {
  const own = (id: string, title: string, due_on: string | null) => ({
    ...photos,
    task_id: id,
    plan: { ...plan, title, due_on, project_id: 'prj_1' },
  });
  open(
    '/board?view=timeline',
    working({
      projects: [
        spring,
        { ...spring, project_id: 'prj_2', plan: { ...spring.plan, name: 'Floor' } },
      ],
      tasks: [own('tsk_1', 'Flyer', '2027-03-04'), own('tsk_2', 'Poster', null)],
    }),
  );
  const list = await screen.findByRole('list', { name: 'Timeline' });
  expect(
    within(list)
      .getAllByRole('listitem')
      .map((line) => line.textContent),
  ).toEqual([
    'Spring workshop1 of 4 done · Due Monday, March 1Will not be ready in time as planned now',
    'FlyerAna Diaz · Due Thursday, March 4',
    'PosterAna Diaz · No day yet',
    'Floor1 of 4 done · Due Monday, March 1',
  ]);
  expect(screen.getByText('December 28, 2026 to March 21, 2027')).toBeTruthy();
  await press('Later weeks');
  expect(screen.getByText('January 25, 2027 to April 18, 2027')).toBeTruthy();
});

it('shows how far a project is, and leads to its tasks', async () => {
  const sent = open('/board?view=projects', {
    ...working({ projects: [spring] }),
    '/api/v1/projects/change': {},
    '/api/v1/projects/create': { project_id: 'prj_2' },
  });
  expect(await screen.findByText('Open · 1 of 4 done · Ana Diaz · Due March 1, 2027')).toBeTruthy();
  await press('Change: Spring workshop');
  await type('State', 'done');
  await press('Save');
  await waitFor(() => {
    expect(sent[0]?.input).toEqual({
      project_id: 'prj_1',
      version: 2,
      plan: { ...spring.plan, state: 'done' },
    });
  });
  await press('Start a project');
  await type('Name', 'New floor');
  await press('Save');
  await waitFor(() => {
    expect(sent[1]?.input).toEqual({
      studio_id: 'stu_1',
      plan: {
        name: 'New floor',
        led_by: null,
        starts_on: null,
        due_on: null,
        state: 'open',
      },
    });
  });
  await press('Its tasks: Spring workshop');
  expect(await screen.findByText("Everyone's tasks · Spring workshop")).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Photos/ })).toBeNull();
});

it('turns the pages of what is finished', async () => {
  open('/board?view=closed', {
    ...working(),
    '/api/v1/tasks/closed?studio_id=stu_1': {
      items: [{ ...photos, state: 'done' }],
      next: 'tsk_1',
    },
    '/api/v1/tasks/closed?studio_id=stu_1&after=tsk_1': {
      items: [{ ...mats, state: 'done' }],
    },
  });
  expect(await screen.findByText('Photos for the newsletter')).toBeTruthy();
  await press('Older ones');
  expect(await screen.findByText('Clean the mats')).toBeTruthy();
  await press('The newest');
  expect(await screen.findByText('Photos for the newsletter')).toBeTruthy();
});

it('sets up the rows and kinds, in their order', async () => {
  const sent = open('/board?view=lists', {
    ...working({ lanes, kinds }, ['tasks.edit', 'tasks.approve']),
    '/api/v1/board/set-up': {},
  });
  await press('Earlier: Row 2');
  await press('Add a row');
  await type('Row 3', 'Clients');
  await press('Add a kind');
  await type('Kind 2', 'Cleaning');
  await press('Save');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  await type('Usual time for kind 2', '0.5');
  await press('Take away: Kind 1');
  await press('Save');
  await waitFor(() => {
    expect(sent).toMatchObject([
      {
        path: '/api/v1/board/set-up',
        input: {
          version: board.version,
          lanes: [
            { task_lane_id: 'tln_2', name: 'Building' },
            { task_lane_id: 'tln_1', name: 'Marketing' },
            { task_lane_id: null, name: 'Clients' },
          ],
          kinds: [{ task_kind_id: null, name: 'Cleaning', minutes: 30 }],
        },
      },
    ]);
  });
});

it('hides the rows and kinds from who may not change them', async () => {
  open('/board?view=lists', working());
  expect(await screen.findByRole('link', { name: 'Board' })).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Rows and kinds' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Add a row' })).toBeNull();
});

it('keeps a comment that is not sent yet, whatever else happens to the task', async () => {
  const line = {
    at: '2027-01-05T14:00:00Z',
    person: 'Ana Diaz',
    by_program: false,
    what: 'made',
    was: null,
    is_now: 'todo',
  };
  open('/board?task=tsk_1', {
    ...working(),
    '/api/v1/tasks/one': [
      { studio_id: 'stu_1', task: photos, log: [line] },
      {
        studio_id: 'stu_1',
        task: { ...photos, state: 'in_progress' },
        log: [line, { ...line, what: 'state' }],
      },
    ],
    '/api/v1/tasks/move': {},
    '/api/v1/tasks/comment': {},
  });
  await type('Say something about it', 'I will need');
  await press('Start it');
  await screen.findByRole('button', { name: 'Done' });
  await press('Change');
  await press('Cancel');
  const field = screen.getByLabelText('Say something about it');
  expect(field).toHaveProperty('value', 'I will need');
  await press('Send');
  await waitFor(() => {
    expect(screen.getByLabelText('Say something about it')).toHaveProperty('value', '');
  });
});

it('names someone who has left', async () => {
  const given = {
    ...photos,
    plan: { ...plan, person_id: 'per_9' },
    person: 'Di Gil',
  };
  open('/board?task=tsk_1', { ...working({ tasks: [given] }), ...one(given) });
  expect((await cardsIn('To do'))[0]).toContain('Di Gil');
  await press('Change');
  expect(screen.getByRole('option', { name: 'Di Gil' })).toHaveProperty('selected', true);
});

it('writes time down for a task, and shows how much it took', async () => {
  const spent = [{ ...mats, planned_minutes: 120, spent_minutes: 105 }];
  const sent = open('/board', {
    ...working({ tasks: spent }),
    '/api/v1/tasks/one': { studio_id: 'stu_1', task: mats, log: [] },
    '/api/v1/time-cards/lines/save': { time_line_id: 'tim_1' },
  });
  expect((await card(/^Clean the mats/)).textContent).toContain('1 h 45 min of 2 h');
  fireEvent.click(await card(/^Clean the mats/));
  await press('Log time');
  await type('Hours', '0.25');
  await press('Save');
  await waitFor(() => {
    expect(sent).toMatchObject([{ input: { plan: { task_id: 'tsk_2', minutes: 15 } } }]);
  });
});

it('takes no time for a task that was finished long ago', async () => {
  const old = { ...mats, state: 'done', closed_at: '2026-12-01T12:00:00Z' };
  open('/board?task=tsk_2', {
    ...working(),
    '/api/v1/tasks/one': { studio_id: 'stu_1', task: old, log: [] },
  });
  expect(await screen.findByRole('button', { name: 'Change' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Log time' })).toBeNull();
});
