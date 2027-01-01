// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import tools from '../../../../generated/mcp-tools.json' with { type: 'json' };
import type { Schemas } from '../../api/client.ts';
import { messagesIn } from '../../i18n/messages.ts';
import { alertText, ana, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const line: Schemas['ChangeSetLine'] = {
  change_set_id: 'chg_1',
  title: 'Classes for January',
  state: 'open',
  needs_person: true,
  person_id: 'per_1',
  person_name: 'Ana Diaz',
  program: 'Helper',
  proposed_at: '2027-01-05T14:00:00Z',
  expires_at: '2027-01-19T14:00:00Z',
};
const change = (action: string, input: Record<string, unknown>, sessions = 0) => ({
  action,
  input,
  sessions,
  happens: {},
  problem: null,
});
const info: Schemas['ChangeSetInfo'] = {
  ...line,
  address: 'https://studio.example/proposals/chg_1',
  changes: [
    change('create_service', {
      kind: 'class',
      copy: { en: { name: 'Slow Flow', summary: '', description: '' } },
      minutes: 60,
    }),
    change(
      'create_series',
      {
        studio_id: 'stu_1',
        service_id: { made_by: 1, field: 'service_id' },
        from: '2027-01-08',
        repeats: { days: ['monday', 'friday'], every_weeks: 1, until: null },
        plan: { time: '09:30', room_id: 'roo_1' },
      },
      17,
    ),
  ],
  names: { '1.service_id': 'Slow Flow', stu_1: 'Bay', roo_1: 'Blue room' },
  currency: 'USD',
  preview_hash: 'hash-1',
};
const answers = {
  '/api/v1/me': ana,
  '/api/v1/change-sets': { items: [line] },
  '/api/v1/change-sets/one': info,
};

it('leads to what waits for an answer', async () => {
  open('/proposals', answers);
  expect(await screen.findByRole('link', { name: 'To decide (1)' })).toBeTruthy();
  expect(await screen.findByRole('link', { name: 'Classes for January' })).toBeTruthy();
  expect(screen.getByText(/by Helper, for Ana Diaz/)).toBeTruthy();
});

it('says in words what each change does, and makes them all', async () => {
  const sent = open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/apply': {} });
  const series = within(
    await screen.findByRole('region', { name: '2. Plan something that repeats' }),
  );
  const facts = series.getAllByRole('definition').map((fact) => fact.textContent);
  expect(facts.slice(0, 5)).toEqual(['Bay', 'Slow Flow', 'January 8, 2027', 'Monday, Friday', '1']);
  expect(facts.at(-1)).toBe('Blue room');
  expect(series.getByText('Adds 17 planned times')).toBeTruthy();
  await press('Make these changes');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ change_set_id: 'chg_1', preview_hash: 'hash-1' });
  });
});

it('says everything a change holds, also what has no name', async () => {
  const gone = `stu_${'0'.repeat(26)}`;
  const changes = [
    change('add_contact', { person_id: 'per_1', contact_point_id: 'con_1' }),
    change('plan_post', {
      post_id: gone,
      at: { type: 'next_free_time' },
      until: '2027-01-08T14:30:00Z',
      room_id: null,
      tags: [],
      variants: [{ name: 'First' }, { name: 'Second', made: { made_by: 1, field: 'x' } }],
    }),
  ];
  const moved = {
    ...change('change_series', {}),
    happens: { SessionChanged: 3, SessionNotMade: 2 },
  };
  changes.push(moved, { ...change('archive_channel', {}), happens: { PostChanged: 2 } });
  const names = { per_1: 'Bo', con_1: 'bo@example.com' };
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes, names } });
  await screen.findByRole('button', { name: 'Make these changes' });
  const facts = screen.getAllByRole('definition').map((fact) => fact.textContent);
  expect(facts.slice(0, 2)).toEqual(['Bo', 'bo@example.com']);
  const [post, at, until, ...others] = facts.slice(2);
  expect([post, at]).toEqual([
    'Something that is not there any more',
    'The next free time of the channel',
  ]);
  expect(until).toMatch(/^January 8, 2027.*\d:30/);
  expect(others.slice(0, 4)).toEqual(['None', 'None', 'First', 'Second']);
  expect(others).toHaveLength(5);
  expect(screen.getByText('Changes 3 planned times')).toBeTruthy();
  expect(screen.getByText(/^Cancels 2 posts/)).toBeTruthy();
  expect(screen.getByText(/^Leaves out 2 days/)).toBeTruthy();
});

it('is not led astray by what looks like something made before', async () => {
  const address = { type: 'email', email: 'x@example.com', made_by: 1, field: 'service_id' };
  const changes = [
    change('add_contact', { address, tags: ['constructor'] }),
    change('approve_post', { post_id: 'pst_1', when: null }),
  ];
  const names = { ...info.names, pst_1: 'Hello' };
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes, names } });
  expect(await screen.findByText('x@example.com')).toBeTruthy();
  expect(screen.getByText('constructor')).toBeTruthy();
  expect(screen.getByText('The time that was asked for')).toBeTruthy();
});

it('shows it again when something changed meanwhile', async () => {
  open('/proposals/chg_1', {
    ...answers,
    '/api/v1/change-sets/apply': refused('changed_meanwhile'),
  });
  await press('Make these changes');
  expect(await alertText()).toContain('Something has changed since.');
});

it('says what stands in the way, and can only be dropped then', async () => {
  const { code, status, reference } = { code: 'room_taken', status: 409, reference: 'r' } as const;
  const problem = { code, status, reference, params: { day: '2027-01-08' } };
  const [service, series] = info.changes;
  const sent = open('/proposals/chg_1', {
    ...answers,
    '/api/v1/change-sets/one': {
      ...info,
      changes: [service, { ...series, problem }],
      preview_hash: null,
    },
    '/api/v1/change-sets/refuse': {},
  });
  expect(await screen.findByText(/The room is taken/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Make these changes' })).toBeNull();
  await press('Drop them');
  await waitFor(() => {
    expect(sent.at(-1)?.path).toBe('/api/v1/change-sets/refuse');
  });
});

/** What one change says, line by line. */
const region = async (name: string) => {
  const part = within(await screen.findByRole('region', { name }));
  const labels = part.getAllByRole('term').map((term) => term.textContent);
  const values = part.getAllByRole('definition').map((fact) => fact.textContent);
  return Object.fromEntries(labels.map((label, at) => [label, values[at]]));
};

it('says what would be sold, for how much and to whom', async () => {
  const [tag, product] = [`tag_${'0'.repeat(26)}`, `prd_${'0'.repeat(26)}`];
  const changes = [
    change('create_product', {
      merchant_id: null,
      terms: {
        type: 'pack',
        uses: 10,
        valid: { starts: 'first_use', lasts: { type: 'months', count: 6 } },
      },
      coverage: [{ service_id: null, service_tag_id: tag, includes_video: false }],
      price: 15_000,
      on_sale: true,
    }),
    change('set_price', {
      product_id: product,
      amount: 9_000,
      from: null,
      until: '2027-02-01T05:00:00Z',
      audience: { type: 'new_clients' },
    }),
  ];
  const names = { [tag]: 'Gentle', [product]: '10 classes' };
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes, names } });
  expect(await region('1. Add something to sell')).toEqual({
    'Who sells it': 'The only one',
    'What it is': 'A pack of visits',
    Visits: '10',
    'Counts from': 'The first visit',
    'Good for': '6 months',
    'What is offered (1)': 'Any',
    'Services with the tag (1)': 'Gentle',
    'Also the videos (1)': 'No',
    Price: '$150.00',
    'Clients can buy it': 'Yes',
  });
  expect(await region('2. Set a price')).toMatchObject({
    'What is sold': '10 classes',
    Price: '$90.00',
    'Holds from': 'Now',
    'For whom': 'New clients',
  });
});

it('says only what is asked of the clients an email is for', async () => {
  const service = `svc_${'0'.repeat(26)}`;
  const audience = {
    of: 'studio',
    tag_ids: [],
    service_ids: [service],
    max_visits: 0,
    holds: null,
  };
  const changes = [change('create_campaign', { name: 'Come back', audience })];
  const names = { [service]: 'Gentle' };
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes, names } });
  expect(await region('1. Write an email to clients')).toEqual({
    Name: 'Come back',
    Clients: 'Who has booked at this studio',
    'Only who came to one of these': 'Gentle',
    'Came at most so many times': '0',
  });
});

it('says what a discount code does', async () => {
  const plan = { from: null, until: null, most_uses: null, most_each: 1 };
  const changes = [
    change('create_discount', {
      merchant_id: null,
      plan: { ...plan, code: 'SUMMER', off: { type: 'percent', bps: 1_250 } },
    }),
    change('create_discount', {
      merchant_id: null,
      plan: { ...plan, code: 'FIVE', off: { type: 'amount', amount: 500 } },
    }),
  ];
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes } });
  expect(await region('1. Make a discount code')).toMatchObject({
    Code: 'SUMMER',
    'What is off': 'A part of the price',
    'How much': '12.5%',
    'Holds from': 'Now',
    'For how many sales': 'No limit',
    'For how many sales of each client': '1',
  });
  expect(await region('2. Make a discount code')).toMatchObject({ 'How much': '$5.00' });
});

it('says when someone can be booked and how', async () => {
  const anyone = 'per_00000000010000000000000000';
  const changes = [
    change('set_bookable_hours', {
      person_id: anyone,
      hours: [
        { on: { type: 'every', weekday: 'monday' }, from: '09:30', until: '12:00', open: true },
        { on: { type: 'only', day: '2027-01-05' }, from: '10:00', until: '11:00', open: false },
      ],
    }),
    change('change_appointment_option', { way: 'ask_first', paid: 'after', held_at: 'online' }),
  ];
  const names = { [anyone]: 'Cy' };
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes, names } });
  const hours = within(await screen.findByRole('region', { name: /^1\./ }));
  const texts = (of: typeof hours) => of.getAllByRole('definition').map((one) => one.textContent);
  expect(texts(hours)).toEqual([
    'Cy',
    'Every week',
    'Monday',
    '9:30 AM',
    '12:00 PM',
    'Yes',
    'One day',
    'January 5, 2027',
    '10:00 AM',
    '11:00 AM',
    'No',
  ]);
  expect(hours.getAllByRole('term').map((term) => term.textContent)).toContain('From (1)');
  const option = within(screen.getByRole('region', { name: /^2\./ }));
  expect(texts(option)).toEqual(['Asks first', 'The day after', 'Online']);
});

it('says what a form asks, in each language', async () => {
  const ask = { en: 'Do you smoke?', es: '¿Fumas?' };
  const question = { key: 'smokes', ask, kind: { type: 'yes_no' }, required: true };
  const options = [{ en: 'Never' }, { en: 'Often' }];
  const choice = { key: 'how', ask: { en: 'How?' }, kind: { type: 'one_of', options } };
  const copy = { en: { title: 'Before you come' }, es: { title: 'Antes de venir' } };
  const changes = [
    change('create_form', { kind: 'intake', content: { copy, questions: [question] } }),
    change('set_form_services', { asked_for: { type: 'everything' } }),
    change('publish_form', {
      sign_again: 'nobody',
      content: { copy, questions: [choice, choice] },
    }),
  ];
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes } });
  expect(await region('1. Add a form for clients')).toMatchObject({
    'What it is': 'Questions',
    'Title (en)': 'Before you come',
    'Title (es)': 'Antes de venir',
    'Question (1) (en)': 'Do you smoke?',
    'Question (1) (es)': '¿Fumas?',
    'What it is (1)': 'Yes or no',
    'Has to be answered (1)': 'Yes',
  });
  expect(await region('2. Choose when a form is asked')).toEqual({
    'Is asked before': 'Every visit',
  });
  expect(await region('3. Publish a form')).toMatchObject({
    'Who signs it again': 'Nobody',
    'Title (en)': 'Before you come',
    'Option (1) (2) (en)': 'Often',
    'Option (2) (1) (en)': 'Never',
  });
});

it('says what becomes of a flag', async () => {
  const steps = [
    { type: 'turn_on' },
    {
      type: 'set_otherwise',
      serve: { type: 'split', shares: [{ variation: 'on', share_bps: 2_500 }] },
    },
  ];
  const changes = [change('set_flag', { key: 'new-heading', environment: 'live', steps })];
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes } });
  await screen.findByRole('button', { name: 'Make these changes' });
  const facts = screen.getAllByRole('definition').map((fact) => fact.textContent);
  expect(facts).toEqual([
    'new-heading',
    'On the live site',
    'Turn it on',
    'What those get whom no rule fits',
    'A split',
    'on',
    '25%',
  ]);
});

it('says when a planned change to a flag is made', async () => {
  const steps = [{ type: 'turn_off' }];
  const input = { key: 'new-heading', environment: 'live', steps, at: null };
  const changes = [change('plan_flag_change', input)];
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes } });
  expect(await region('1. Plan a change to a feature flag')).toMatchObject({
    Where: 'On the live site',
    When: 'Once it is approved',
  });
});

it('says who gets what after a test on a flag', async () => {
  const input = { flag_test_id: `fts_${'0'.repeat(26)}`, keep: 'on', version: 2 };
  const plan = { when_worse: 'go_back', judging: { method: 'fixed', sure_at_bps: 9500 } };
  const changes = [change('stop_flag_test', input), change('create_flag_test', { plan })];
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes } });
  expect(await region('1. End a test on a feature flag')).toMatchObject({ 'Everyone gets': 'on' });
  expect(await region('2. Make a test on a feature flag')).toMatchObject({
    By: 'One look at the end',
    'Sure enough at': '95%',
    'When a measure gets worse': 'Everyone gets what is there today again',
  });
});

it('shows the data of a flag as it is', async () => {
  const value = { type: 'banner', version: 2 };
  const changes = [change('change_flag', { variations: [{ key: 'big', value }] })];
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes } });
  await screen.findByRole('button', { name: 'Make these changes' });
  const facts = screen.getAllByRole('definition').map((fact) => fact.textContent);
  expect(facts).toEqual(['big', '{"type":"banner","version":2}']);
});

it('says what a task is about', async () => {
  const task = `tsk_${'0'.repeat(26)}`;
  const changes = [
    change('create_task', {
      studio_id: 'stu_1',
      state: 'todo',
      plan: { title: 'Photos', priority: 'high', review: 'needed', due_on: '2027-01-20' },
    }),
    change('move_task', { task_id: task, state: 'in_review', task_lane_id: null, version: 1 }),
    change('postpone_task', {
      task_id: task,
      to: 'next_week',
      reason: 'Two photo days',
      version: 1,
    }),
  ];
  const named = { ...info, changes, names: { ...info.names, [task]: 'Photos' } };
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': named });
  expect(await region('3. Put off a task')).toMatchObject({
    'Where it goes': 'Next week',
    Why: 'Two photo days',
  });
  expect(await region('1. Add a task')).toMatchObject({
    Title: 'Photos',
    'Where it is': 'To do',
    Priority: 'High',
    'Someone has to look at it': 'Yes, before it is done',
    Due: 'January 20, 2027',
  });
  expect(await region('2. Move a task')).toMatchObject({
    Tasks: 'Photos',
    'Where it is': 'In review',
    Row: 'None',
  });
});

it('has words for every change that can be proposed', () => {
  const named = Object.keys(messagesIn('en').proposalsPage.actions);
  const own = ['propose_changes', 'preview_changes', 'apply_changes', 'refuse_changes'];
  const changes = tools.filter(({ annotations }) => !annotations.readOnlyHint);
  const names = changes.map(({ name }) => name).filter((name) => !own.includes(name));
  expect(named.toSorted()).toEqual(names.toSorted());
});

it('shows an amount as money, and a count under the same name as a count', async () => {
  const changes = [
    change('set_referral_offer', { reward: 2_550 }),
    change('set_booking_rules', { late_fee: 1_500, no_show_fee: 1_999 }),
    change('create_feed', { most: 1_200 }),
  ];
  open('/proposals/chg_1', { ...answers, '/api/v1/change-sets/one': { ...info, changes } });
  await screen.findByRole('region', { name: /^1\. / });
  const said = screen.getAllByRole('definition').map((fact) => fact.textContent);
  expect(said).toEqual(['$25.50', '$15.00', '$19.99', '1200']);
});
