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
import { alertText, NEVER, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const cardsIn = async (column: string): Promise<(string | null)[]> =>
  within(await screen.findByRole('region', { name: column }))
    .queryAllByRole('button')
    .map((card) => card.textContent);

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

it('shows each task in its column, with what matters about it', async () => {
  open(
    '/board',
    working({
      projects: [spring],
      tasks: [
        {
          ...photos,
          plan: { ...plan, project_id: 'prj_1', due_on: '2027-01-04', priority: 'high' },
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
    'Photos for the newsletterLate, was due January 4, 2027 · High priorityAna DiazSpring workshop1.5 h · 2 comments',
  ]);
  expect(await cardsIn('In review')).toEqual([
    'Clean the matsNobody yetDue January 9, 2027Needs a look',
  ]);
  expect(await cardsIn('Done')).toEqual([]);
});

it('shows a row for each part of the work, and one for what is in none', async () => {
  open(
    '/board',
    working({ lanes, tasks: [{ ...photos, plan: { ...plan, task_lane_id: 'tln_1' } }, mats] }),
  );
  const row = await screen.findByRole('region', { name: 'Marketing' });
  expect(within(row).getAllByRole('button')).toHaveLength(1);
  expect(screen.getByRole('region', { name: 'Building' })).toBeTruthy();
  const loose = screen.getByRole('region', { name: 'No row' });
  expect(within(loose).getByRole('button', { name: /Clean the mats/ })).toBeTruthy();
});

it('moves a card by dragging it, and shows it there at once', async () => {
  const sent = open('/board', { ...working(), '/api/v1/tasks/move': NEVER });
  const column = (await screen.findByRole('region', { name: 'In progress' })).firstElementChild;
  expect(column).not.toBeNull();
  drag(await card(/Clean the mats/), column ?? document.body);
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
  expect((await card(/Photos/)).getAttribute('draggable')).toBe('false');
  drag(await card(/Photos/), column ?? document.body);
  expect(sent).toHaveLength(1);
});

it('puts a card before the one it is dropped on, and says why it goes back', async () => {
  const sent = open('/board', { ...working(), '/api/v1/tasks/move': refused('needs_review') });
  drag(await card(/Clean the mats/), await card(/Photos/));
  await waitFor(() => {
    expect(sent[0]?.input).toMatchObject({ task_id: 'tsk_2', state: 'todo', before: 'tsk_1' });
  });
  expect(await alertText()).toBe('Someone else has to look at this task before it is done.');
  expect((await cardsIn('To do'))[0]).toMatch(/^Photos/);
});

it('adds a task with the hours its kind usually takes', async () => {
  const sent = open('/board?person=per_2', {
    ...working({ kinds, lanes }),
    '/api/v1/tasks/create': { task_id: 'tsk_9' },
  });
  await press('Add a task');
  await press('Save');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  await type('Title', 'January letter');
  await type('Kind of task', 'tkd_1');
  expect(await screen.findByText('Such as 1.5. Empty means 1.5 h, as usual.')).toBeTruthy();
  await type('Planned hours', 'long');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('Planned hours', '2.25');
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

it('shows only the tasks of one person or project', async () => {
  open('/board', working({ projects: [spring] }));
  await type('Whose tasks', 'per_1');
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: /Clean the mats/ })).toBeNull();
  });
  expect(await card(/Photos/)).toBeTruthy();
  await type('Project', 'prj_1');
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: /Photos/ })).toBeNull();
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
  fireEvent.click(await card(/Photos/));
  const dialog = within(await screen.findByRole('dialog', { name: 'Photos for the newsletter' }));
  expect(await dialog.findByText('Bring the camera.')).toBeTruthy();
  expect(
    dialog.getAllByRole('listitem').map((item) => item.querySelectorAll('p')[1]?.textContent),
  ).toEqual([
    'Added: Backlog',
    'Where it is: Backlog → To do',
    'Planned hours: 1.75 h',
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
  await type('Row', 'tln_2');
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
    });
  });
  await press('Start it');
  await waitFor(() => {
    expect(sent[2]?.input).toMatchObject({ state: 'in_progress', before: null });
  });
  await press('Close');
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});

const looked = {
  ...photos,
  state: 'in_review' as const,
  plan: { ...plan, review: 'needed' as const },
};

it('lets only who may look over the work of others finish what needs a look', async () => {
  open('/board?task=tsk_1', { ...working({ tasks: [looked] }), ...one(looked) });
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

it('plans what waits in the backlog', async () => {
  const waiting = { ...mats, state: 'backlog' as const };
  const sent = open('/board?view=backlog', {
    ...working({ tasks: [photos, waiting] }),
    '/api/v1/tasks/move': {},
  });
  await press('Plan it: Clean the mats');
  expect(screen.queryByText(/Photos/)).toBeNull();
  await waitFor(() => {
    expect(sent[0]?.input).toMatchObject({ task_id: 'tsk_2', state: 'todo', version: 7 });
  });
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
      plan: { name: 'New floor', led_by: null, starts_on: null, due_on: null, state: 'open' },
    });
  });
  await press('Its tasks: Spring workshop');
  expect(await screen.findByRole('region', { name: 'To do' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: /Photos/ })).toBeNull();
});

it('turns the pages of what is finished', async () => {
  open('/board?view=closed', {
    ...working(),
    '/api/v1/tasks/closed?studio_id=stu_1': {
      items: [{ ...photos, state: 'done' }],
      next: 'tsk_1',
    },
    '/api/v1/tasks/closed?studio_id=stu_1&after=tsk_1': { items: [{ ...mats, state: 'done' }] },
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
  await type('Usual hours of kind 2', '0.5');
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
  const given = { ...photos, plan: { ...plan, person_id: 'per_9' }, person: 'Di Gil' };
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
  expect((await card(/Clean the mats/)).textContent).toContain('1.75 of 2 h');
  fireEvent.click(await card(/Clean the mats/));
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
