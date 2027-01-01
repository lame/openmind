// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { hub } from '../../testing/harbour-posts.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const list = '/api/v1/marketing/experiments';
const at = (step: string) => `${list}/${step}`;

const version = (id: string, name: string, facts: Partial<Schemas['VersionInfo']>) => ({
  version_id: id,
  name,
  is_present: false,
  share_bps: 5000,
  content: { heading: name, text: '', button: '', link: null },
  seen: 0,
  goals: 0,
  ...facts,
});
const running: Schemas['ExperimentInfo'] = {
  experiment_id: 'exp_1',
  name: 'Heading',
  slot: 'home-heading',
  goal: 'clicked',
  goal_days: 7,
  moves: false,
  state: 'running',
  versions: [
    version('ver_1', 'As it is', { is_present: true, seen: 1200, goals: 60 }),
    version('ver_2', 'First class', { seen: 1000, goals: 75 }),
  ],
  verdict: {
    says: 'leaning',
    chances: [
      { version_id: 'ver_1', best_bps: 800 },
      { version_id: 'ver_2', best_bps: 9200 },
    ],
  },
  winner_id: null,
  started_at: '2027-01-01T15:00:00Z',
  ended_at: null,
  version: 3,
};
const show = (tests: readonly Schemas['ExperimentInfo'][], answers = {}) =>
  open('/marketing/tests', { ...hub([]), [list]: { items: tests }, ...answers });

it('says who saw which version, and what that means so far', async () => {
  show([running]);
  expect(await screen.findByText(/In front is “First class”: .* best is 92%/)).toBeTruthy();
  const row = screen.getByRole('row', { name: /First class/ });
  expect(
    within(row)
      .getAllByRole('cell')
      .map(({ textContent }) => textContent),
  ).toEqual(['50%', '1,000', '75', '7.5%']);
  expect(screen.getByText('Running · home-heading · Click the button')).toBeTruthy();
});

it.each([
  [
    { says: 'too_early', more_visitors_needed: 1, more_days_needed: 12 },
    /1 more visitor and 12 more days/,
  ],
  [
    { says: 'too_early', more_visitors_needed: 1500, more_days_needed: 0 },
    /least 1,500 more visitors\.$/,
  ],
  [
    { says: 'winner', chance: { version_id: 'ver_2', best_bps: 9650 } },
    /“First class” works best.*96.5%/,
  ],
  [{ says: 'winner', chance: { version_id: 'ver_2', best_bps: 9998 } }, /is more than 99.9%/],
  [{ says: 'no_real_difference' }, /^No clear difference was found/],
] as const)('puts %o in words', async (verdict, words) => {
  show([{ ...running, verdict }]);
  expect(await screen.findByText(words)).toBeTruthy();
});

it('makes a test of three versions with equal parts', async () => {
  const sent = show([], { [at('create')]: {} });
  await press('Make a test');
  await type('Name of the test', 'Heading');
  await type('Name of the part', 'home-heading');
  fireEvent.click(screen.getByLabelText('Show the better version to more visitors, day by day'));
  await press('Add a version');
  const third = within(screen.getByRole('group', { name: 'Version 3' }));
  fireEvent.input(third.getByLabelText('Heading'), { target: { value: 'Breathe' } });
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({
      name: 'Heading',
      slot: 'home-heading',
      goal: 'clicked',
      goal_days: 7,
      moves: true,
      versions: [
        { is_present: true, share_bps: 3400, content: { heading: '', link: null } },
        { is_present: false, share_bps: 3300 },
        { is_present: false, share_bps: 3300, content: { heading: 'Breathe' } },
      ],
    });
  });
});

it('keeps the parts of a draft, and says what is wrong with new ones', async () => {
  const [present, other] = running.versions;
  if (!present || !other) {
    throw new Error('the test has two versions');
  }
  const versions = [
    { ...present, share_bps: 6667 },
    { ...other, share_bps: 3333 },
  ];
  const wrong = refused('wrong_fields', [{ field: 'versions', code: 'wrong_form' }]);
  const sent = show([{ ...running, state: 'draft', verdict: null, versions }], {
    [at('change')]: wrong,
  });
  await press('Change: Heading');
  await press('Save');
  expect(await screen.findByText(/^Each version needs at least 10 percent/)).toBeTruthy();
  expect(sent.at(-1)?.input).toMatchObject({
    experiment_id: 'exp_1',
    version: 3,
    versions: [{ share_bps: 6667 }, { share_bps: 3333, content: { heading: 'First class' } }],
  });
});

it.each(['running', 'paused'] as const)('ends a %s test with a winner', async (state) => {
  const sent = show([{ ...running, state }], { [at('decide')]: [refused('wrong_moment'), {}] });
  await press('Pick the winner: Heading');
  await press('Pick the winner');
  const id = { experiment_id: 'exp_1', version: 3 };
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ ...id, winner_id: 'ver_2' });
  });
  fireEvent.click(screen.getByLabelText('As it is'));
  await press('Pick the winner');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ ...id, winner_id: 'ver_1' });
  });
});

it('says why a test cannot start where another one goes on', async () => {
  const taken = refused('wrong_fields', [{ field: 'slot', code: 'taken' }]);
  show([{ ...running, state: 'draft', verdict: null }], { [at('start')]: taken });
  await press('Start it: Heading');
  await press('Start it');
  expect(await screen.findByText(/^Another test goes on in this part/)).toBeTruthy();
});

it('says once what is wrong in one of the versions', async () => {
  const wrong = refused('wrong_fields', [{ field: 'versions.name', code: 'missing' }]);
  show([], { [at('create')]: wrong });
  await press('Make a test');
  await type('Name of the part', 'home-heading');
  await type('Name of the test', 'Which heading');
  await press('Save');
  expect(await screen.findAllByText(/^In one of the versions, Name:/)).toHaveLength(1);
});

it('goes on in the last version when one is added or taken away', async () => {
  show([]);
  await press('Make a test');
  const isIn = (name: string) =>
    screen.getByRole('group', { name }).contains(document.activeElement);
  await press('Add a version');
  await press('Add a version');
  expect(isIn('Version 4')).toBe(true);
  await press('Take the last version away');
  await press('Take the last version away');
  expect(isIn('Version 2')).toBe(true);
});

it('shows what each version says', async () => {
  const [present, other] = running.versions;
  const empty = { heading: '', text: '', button: '', link: null };
  const versions = present && other ? [{ ...present, content: empty }, other] : [];
  show([{ ...running, versions }]);
  const details = (await screen.findByText('See the words')).closest('details');
  if (details === null) {
    throw new Error('it does not open');
  }
  details.open = true;
  fireEvent(details, new Event('toggle'));
  expect(await screen.findByText('The page has its own words for it.')).toBeTruthy();
  expect(within(details).getAllByText('First class')).toHaveLength(2);
});

it.each([
  ['draft', 'Start it', 'start'],
  ['paused', 'Go on', 'start'],
  ['running', 'Pause it', 'pause'],
  ['paused', 'Stop it', 'cancel'],
] as const)('a %s test: %s', async (state, label, step) => {
  const sent = show([{ ...running, state }], { [at(step)]: {} });
  await press(`${label}: Heading`);
  await press(label);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ experiment_id: 'exp_1', version: 3 });
  });
});

it.each([
  ['draft', ['How long will it take?', 'Change', 'Stop it']],
  ['running', ['Pause it', 'Stop it']],
  ['paused', ['Stop it']],
] as const)('offers someone who only writes no more for a %s test', async (state, wanted) => {
  const me = { ...ana, permissions: [{ permission: 'marketing.edit' }] };
  show([{ ...running, state }], { '/api/v1/me': me });
  const all = await screen.findAllByRole('button', { name: /: Heading$/ });
  expect(all.map(({ textContent }) => textContent)).toEqual(wanted);
});

it('says how long a test will take, beginning with what an earlier one knows', async () => {
  const outlook = {
    visitors_a_week: 70,
    rate_bps: 250,
    lift_bps: 2000,
    is_worth_it: false,
    is_from_earlier: true,
  };
  const asked = `${at('foresee')}?slot=home-heading&goal=clicked&least_share_bps=5000`;
  show([{ ...running, state: 'draft', verdict: null }], {
    [asked]: { ...outlook, days: null },
    [`${asked}&visitors_a_week=1000&rate_bps=250`]: { ...outlook, days: 51, is_worth_it: true },
  });
  await press('How long will it take?: Heading');
  expect(await screen.findByText(/^Fill in both numbers/)).toBeTruthy();
  expect(screen.getByText(/^An earlier test of this part/)).toBeTruthy();
  expect(screen.getByLabelText<HTMLInputElement>(/^How many of 100/).value).toBe('2.5');
  await type('Visitors to that part in a week', '1000');
  await press('Work it out');
  expect(await screen.findByText(/^About 8 weeks/)).toBeTruthy();
});

it('advises against a test that takes too long, and says when shares move', async () => {
  const days = {
    visitors_a_week: 70,
    rate_bps: 250,
    lift_bps: 2000,
    days: 300,
    is_worth_it: false,
    is_from_earlier: false,
  };
  show([{ ...running, state: 'draft', verdict: null, moves: true }], { [at('foresee')]: days });
  expect(await screen.findByText(/^Once the counts say something/)).toBeTruthy();
  await press('How long will it take?: Heading');
  expect(await screen.findByText(/^About 43 weeks.*not worth it.*can take longer/)).toBeTruthy();
});

it('says what is wrong with a number, and that 0 never shows anything', async () => {
  const asked = `${at('foresee')}?slot=home-heading&goal=clicked&least_share_bps=5000`;
  const nothing = { lift_bps: 2000, days: null, is_worth_it: false, is_from_earlier: false };
  const long = { ...nothing, visitors_a_week: 5, rate_bps: 100, days: 99_999 };
  show([{ ...running, state: 'draft', verdict: null }], {
    [asked]: { ...nothing, visitors_a_week: null, rate_bps: null },
    [`${asked}&visitors_a_week=5&rate_bps=0`]: { ...nothing, visitors_a_week: 5, rate_bps: 0 },
    [`${asked}&visitors_a_week=5&rate_bps=100`]: long,
  });
  await press('How long will it take?: Heading');
  await type('Visitors to that part in a week', '2.5');
  await type('How many of 100 visitors do it today', '120');
  await press('Work it out');
  expect(await screen.findAllByText('This does not fit here.')).toHaveLength(2);
  expect(screen.getByRole('status').textContent).toBe('');
  await type('Visitors to that part in a week', '5');
  await type('How many of 100 visitors do it today', '0');
  await press('Work it out');
  expect(await screen.findByText(/^With a 0/)).toBeTruthy();
  await type('How many of 100 visitors do it today', '1');
  await press('Work it out');
  expect(await screen.findByText(/^More than two years/)).toBeTruthy();
});

it('shows how a test ended, and nothing more to do', async () => {
  show([{ ...running, state: 'decided', winner_id: 'ver_1' }]);
  expect(await screen.findByText(/^“As it is” was picked/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /: Heading$/ })).toBeNull();
});
