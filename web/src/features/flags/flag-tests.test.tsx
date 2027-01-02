// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { flagHub, gradual, having, heading } from '../../testing/harbour-flags.ts';
import { goOn, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const TESTS = '/api/v1/flags/tests';
const changing = having({ otherwise: gradual });
const running: Schemas['FlagTestInfo'] = {
  flag_test_id: 'fte_1',
  key: 'new-heading',
  environment: 'live',
  rule_id: null,
  plan: {
    name: 'Heading',
    hypothesis: 'More people book',
    present: 'old',
    metrics: ['booked', 'paid'],
    judging: {
      method: 'chances',
      sure_at_bps: 9500,
      correction: 'none',
      uses_before: false,
    },
    days: 14,
    visitors: 300,
    groups_by: [{ kind: 'visitor', attribute: 'country' }],
    when_worse: 'go_back',
  },
  compared: [
    { variation: 'old', share_bps: 1000 },
    { variation: 'new', share_bps: 1000 },
  ],
  state: 'running',
  why_ended: null,
  worse_metric: null,
  started_at: '2027-01-05T02:00:00Z',
  ended_at: null,
  version: 3,
};
const versus = (facts: Partial<Schemas['Versus']>): Schemas['Versus'] => ({
  variation: 'new',
  difference: 0,
  low: 0,
  high: 0,
  lift: null,
  better_bps: 5000,
  by_chance: null,
  is_better: false,
  is_worse: false,
  ...facts,
});
const metrics: Schemas['MetricFound'][] = [
  {
    key: 'booked',
    readings: [
      { variation: 'old', value: 0.1, counted: 1200 },
      { variation: 'new', value: 0.15, counted: 1200 },
    ],
    versus: [versus({ low: 0.02, high: 0.08, lift: 0.5, better_bps: 9990, is_better: true })],
  },
  {
    key: 'paid',
    readings: [
      { variation: 'old', value: 2050, counted: 1200 },
      { variation: 'new', value: null, counted: 1200 },
    ],
    versus: [],
  },
];
const found: Schemas['FlagTestFound'] = {
  days: 15,
  seen: [1200, 1180],
  shares_fit: 0.7,
  says: { type: 'better', variation: 'new' },
  metrics,
  groups: [{ by: 'visitor.country', group: 'es', seen: [40, 41], metrics }],
};
const show = (
  flag: Schemas['FlagInfo'],
  tests: readonly Schemas['FlagTestInfo'][],
  answers = {},
  platform = {},
) =>
  open(
    '/marketing/flags/new-heading',
    {
      ...flagHub([flag], ['marketing.edit', 'marketing.approve', 'people.view', 'money.view']),
      [TESTS]: { items: tests },
      ...answers,
    },
    platform,
  );

it('says what a flag needs before it can be tested', async () => {
  show(heading, []);
  expect(await screen.findByText(/^To test it, first give some/)).toBeTruthy();
  cleanup();
  show({ ...changing, for_sites: false }, []);
  expect(await screen.findByText(/web pages must be able to ask/)).toBeTruthy();
});

it('makes a test that goes back by itself', async () => {
  const sent = show(changing, [], { [`${TESTS}/create`]: {} });
  await press('Make a test');
  await type('Name', 'Heading');
  await goOn(2);
  await type('Also says it for each', 'visitor.country, level');
  fireEvent.click(await screen.findByLabelText('Paid'));
  await goOn(3);
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      key: 'new-heading',
      environment: 'live',
      rule_id: null,
      plan: {
        ...running.plan,
        hypothesis: '',
        groups_by: [
          { kind: 'visitor', attribute: 'country' },
          { kind: 'visitor', attribute: 'level' },
        ],
      },
    });
  });
});

it('shows the results, in percent and in money, and by group', async () => {
  show(changing, [running], { [`${TESTS}/results`]: { found } });
  await press('Results: Heading');
  expect(await screen.findByText('“Breathe” is better.')).toBeTruthy();
  expect(screen.getByText('After 15 days. Seen by As it is: 1,200 · Breathe: 1,180')).toBeTruthy();
  const cells = (name: RegExp, at: number) =>
    within(screen.getAllByRole('row', { name })[at] ?? document.body)
      .getAllByRole('cell')
      .map(({ textContent }) => textContent);
  expect(cells(/^Breathe/, 0)).toEqual(['15%', '2% … 8%', '50%', '99.9% · Better']);
  expect(cells(/^As it is/, 1)[0]).toBe('20.50');
  fireEvent.click(screen.getByText('By visitor.country'));
  expect(await screen.findByText('As it is: 40 · Breathe: 41')).toBeTruthy();
});

it('saves a line for each visitor, from every page of them', async () => {
  const visitor = { visitor: 'v1', variation: 'new', seen_on: '2027-01-05' };
  const pages = [
    { items: [{ ...visitor, knows: { 'visitor.country': 'es' }, did: { booked: 1 } }], next: 'v1' },
    {
      items: [{ ...visitor, visitor: 'v2', knows: {}, did: { booked: 0, paid: 2050 } }],
      next: null,
    },
  ];
  const saved: string[][] = [];
  show(
    changing,
    [running],
    { [`${TESTS}/results`]: { found }, [`${TESTS}/visitors`]: pages },
    { saveText: (text: string, name: string) => saved.push([name, text]) },
  );
  await press('Results: Heading');
  await press('Save a line for each visitor');
  await waitFor(() => {
    expect(saved).toHaveLength(1);
  });
  expect(saved[0]?.[0]).toBe('new-heading.csv');
  const lines = (saved[0]?.[1] ?? '').split(/\r?\n/);
  expect(lines[0]).toContain('visitor,variation,seen_on,visitor.country,booked,paid');
  expect(lines[1]).toBe('v1,new,2027-01-05,es,1,');
  expect(lines[2]).toBe('v2,new,2027-01-05,,0,2050');
});

it('stops a test and keeps the better one for everyone', async () => {
  const sent = show(changing, [running], { [`${TESTS}/stop`]: {} });
  await press('Stop: Heading');
  await type('Everyone gets', 'new');
  await pressLast('Stop');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ flag_test_id: 'fte_1', keep: 'new', version: 3 });
  });
});

it('says why a test ended, and starts a draft', async () => {
  const ended = {
    ...running,
    state: 'ended',
    why_ended: 'got_worse',
    worse_metric: 'paid',
    ended_at: '2027-01-05T12:00:00Z',
  } as const;
  const draft = {
    ...running,
    flag_test_id: 'fte_2',
    state: 'draft',
    started_at: null,
    plan: { ...running.plan, name: 'Again' },
  } as const;
  const sent = show(changing, [draft, ended], { [`${TESTS}/start`]: {} });
  expect(await screen.findByText(/A metric got worse · paid$/)).toBeTruthy();
  await press('Start: Again');
  await pressLast('Start');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ flag_test_id: 'fte_2', version: 3 });
  });
});
