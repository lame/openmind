// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { bay } from '../../testing/harbour-week.ts';
import { ana, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const desk: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'people.view' }, { permission: 'sales.create' }],
};
const manager: Schemas['Me'] = {
  ...desk,
  permissions: [...desk.permissions, { permission: 'passes.adjust' }],
};
const dee: Schemas['PersonRecord'] = {
  person_id: 'per_5',
  details: { given_name: 'Dee', family_name: 'Moss', pronouns: '', born_on: null, language: 'en' },
  archived: false,
  is_staff: false,
  contacts: [],
  guardians: [],
  dependents: [],
  tag_ids: [],
  levels: [],
  version: 5,
};
const pass: Schemas['PassInfo'] = {
  pass_id: 'pas_1',
  name: { en: 'Ten visits' },
  state: 'active',
  left: 4,
  granted: 10,
  until: '2027-03-01',
  of_membership: false,
  followed: false,
  stopped: false,
};
const membership: Schemas['MembershipInfo'] = {
  membership_id: 'mem_1',
  product_id: 'prd_1',
  person_id: 'per_5',
  payer_id: 'per_5',
  name: { en: 'Every day' },
  state: 'active',
  every: { type: 'months', count: 1 },
  freeze_policy: { type: 'never' },
  started_on: '2026-12-05',
  next_bill_on: '2027-02-05',
  is_on_hold: false,
  owed: [],
};
const PASSES = '/api/v1/people/passes';
const MEMBERSHIPS = '/api/v1/people/memberships';
const answers = {
  '/api/v1/me': manager,
  '/api/v1/people/one': dee,
  '/api/v1/people/orders': { items: [] },
  '/api/v1/people/bookings': { coming: [], past: [] },
  '/api/v1/places': { items: [bay] },
  '/api/v1/tags': { items: [] },
  '/api/v1/client-levels': { items: [] },
  [PASSES]: { items: [pass] },
  [MEMBERSHIPS]: { items: [membership] },
};
const AT = '/clients/per_5?part=purchases';
const isClosed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
const buttons = () =>
  within(screen.getByRole('main'))
    .queryAllByRole('button')
    .map((one) => one.getAttribute('aria-label') ?? one.textContent)
    .filter((name) => name !== 'Show what happened');

it('shows what a client has to someone who may not change it', async () => {
  open(AT, { ...answers, '/api/v1/me': desk });
  expect(await screen.findByText(/since December 5, 2026 · next bill on/)).toBeTruthy();
  expect(await screen.findByText(/Ten visits · 4 visits left/)).toBeTruthy();
  const link = await screen.findByRole('link', { name: 'Sell them something' });
  expect(link.getAttribute('href')).toBe('/sell?person=per_5');
  // Whoever is at the desk may take a gift card.
  expect(buttons()).toEqual(['Use a gift card']);
});

it('says which pass and credit stand still because a bank took the money back', async () => {
  const credit = {
    merchant_id: 'mer_1',
    merchant_name: 'Harbour',
    studio_ids: ['stu_1'],
    currency: 'USD',
    time_zone: 'America/New_York',
    left: 1_000,
    stopped: 4_000,
    followed: false,
    moves: [],
  };
  open(AT, {
    ...answers,
    [PASSES]: { items: [{ ...pass, state: 'paused', stopped: true }] },
    '/api/v1/people/credit': { items: [credit] },
  });
  expect(await screen.findByText(/On hold, because a bank took the money/)).toBeTruthy();
  expect(await screen.findByText(/\$40.00 stands still/)).toBeTruthy();
  // It goes on once that is settled, and not by itself.
  expect(buttons()).not.toContain('Let it go on');
});

it('changes the visits and the last day of a pass, and takes it away', async () => {
  const done = {
    '/api/v1/passes/visits': {},
    '/api/v1/passes/end-day': {},
    '/api/v1/passes/end': {},
  };
  const sent = open(AT, { ...answers, ...done });
  await press('Change the visits: Ten visits');
  await type('How many more', '0');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await type('How many more', '-2');
  await press('Save');
  await isClosed();
  await press('Change the last day: Ten visits');
  await type('Last day', '2027-04-01');
  await press('Save');
  await isClosed();
  await press('Take it away: Ten visits');
  await press('Take it away');
  await isClosed();
  expect(sent.map(({ input }) => input)).toEqual([
    { pass_id: 'pas_1', more: -2 },
    { pass_id: 'pas_1', until: '2027-04-01' },
    { pass_id: 'pas_1' },
  ]);
});

it('leaves the pass of a membership to the membership', async () => {
  const others = [
    { ...pass, of_membership: true, from: '2027-02-01' },
    { ...pass, pass_id: 'pas_2', state: 'void' },
    { ...pass, pass_id: 'pas_3', state: 'paused' },
  ];
  open(AT, { ...answers, [MEMBERSHIPS]: { items: [] }, [PASSES]: { items: others } });
  expect(await screen.findByRole('button', { name: 'Let it go on' })).toBeTruthy();
  expect(screen.getByText(/from February 1, 2027 · until March 1, 2027/)).toBeTruthy();
  expect(buttons()).toEqual([
    'Change the visits: Ten visits',
    'Let it go on',
    'Take it away: Ten visits',
    'Give a pass',
    'Use a gift card',
  ]);
});

it('gives a pack, and nothing that is no pass', async () => {
  const offer = (product_id: string, type: string) => ({
    product_id,
    terms: { type },
    copy: { en: { name: `The ${type}` } },
  });
  const sent = open(AT, {
    ...answers,
    '/api/v1/desk/products': { items: [offer('prd_9', 'retail'), offer('prd_3', 'pack')] },
    '/api/v1/passes/give': { pass_id: 'pas_9' },
  });
  await press('Give a pass');
  expect(await screen.findByRole('option', { name: 'The pack' })).toBeTruthy();
  expect(screen.queryByRole('option', { name: 'The retail' })).toBeNull();
  await pressLast('Give a pass');
  await isClosed();
  expect(sent.map(({ input }) => input)).toEqual([{ person_id: 'per_5', product_id: 'prd_3' }]);
});

it('gives a break, and ends a membership when it was asked for', async () => {
  const done = { '/api/v1/memberships/freeze': {}, '/api/v1/memberships/end': {} };
  const sent = open(AT, { ...answers, ...done });
  await press('Give them a break');
  await type('First day of the break', '2027-01-10');
  await type('The day it continues', '2027-01-20');
  await pressLast('Give them a break');
  await isClosed();
  await press('End it: Every day');
  fireEvent.click(await screen.findByLabelText('After the paid days'));
  await press('End it');
  await isClosed();
  expect(sent.map(({ input }) => input)).toEqual([
    { membership_id: 'mem_1', from: '2027-01-10', until: '2027-01-20' },
    { membership_id: 'mem_1', when: 'paid_days_over' },
  ]);
});

it('shows what is owed, lets go of it, and goes on charging after a look', async () => {
  const owed = { order_id: 'ord_4', from: '2027-01-05', total: 12_000, currency: 'USD' };
  const held = { ...membership, state: 'past_due', is_on_hold: true, owed: [owed] };
  const sent = open(AT, {
    ...answers,
    [MEMBERSHIPS]: { items: [held] },
    '/api/v1/memberships/waive': {},
    '/api/v1/memberships/resume-billing': {},
  });
  const link = await screen.findByRole('link', { name: 'Take the money' });
  expect(link.getAttribute('href')).toBe('/sales/ord_4');
  await press('Let go of it: $120.00');
  await press('Let go of it');
  await isClosed();
  await press('Go on charging');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([
      { order_id: 'ord_4' },
      { membership_id: 'mem_1' },
    ]);
  });
});

it('ends a break, and keeps a membership after all', async () => {
  const away = {
    ...membership,
    state: 'frozen',
    freeze: { from: '2027-01-01', until: '2027-01-20' },
  };
  const leaving = { ...membership, membership_id: 'mem_2', state: 'ending', end_on: '2027-02-05' };
  const sent = open(AT, {
    ...answers,
    [MEMBERSHIPS]: { items: [away, leaving] },
    '/api/v1/memberships/unfreeze': {},
    '/api/v1/memberships/keep': {},
  });
  await press('End the break');
  await press('Keep it after all');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([
      { membership_id: 'mem_1' },
      { membership_id: 'mem_2' },
    ]);
  });
});

it('offers only the ends that the server takes', async () => {
  const owed = { order_id: 'ord_4', from: '2027-01-05', total: 12_000, currency: 'USD' };
  const choices = async (one: object) => {
    open(AT, { ...answers, [MEMBERSHIPS]: { items: [{ ...membership, ...one }] } });
    await press('End it: Every day');
    const found = (await screen.findAllByRole('radio')).map((radio) => radio.getAttribute('value'));
    const said = screen.queryByText(/still owed for it is let go of/)?.textContent;
    cleanup();
    return [found, said];
  };
  expect(await choices({ owed: [owed] })).toEqual([
    ['as_agreed', 'paid_days_over', 'today'],
    'If it ends today, what is still owed for it is let go of.',
  ]);
  // Without a paid day left it ends today, whatever was agreed.
  expect(await choices({ state: 'past_due', owed: [owed] })).toEqual([
    ['today'],
    'What is still owed for it is let go of.',
  ]);
  const leaving = { state: 'ending', next_bill_on: '2027-02-05' };
  expect(await choices({ ...leaving, end_on: '2027-02-05' })).toEqual([['today'], undefined]);
  expect(await choices({ ...leaving, end_on: '2027-05-05' })).toEqual([
    ['paid_days_over', 'today'],
    undefined,
  ]);
});

it('sells and gives nothing to someone who is archived', async () => {
  open(AT, { ...answers, '/api/v1/people/one': { ...dee, archived: true } });
  expect(await screen.findByRole('button', { name: 'Take it away: Ten visits' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Give a pass' })).toBeNull();
  expect(screen.queryByRole('link', { name: 'Sell them something' })).toBeNull();
});

it('gives and takes credit, and turns a gift card into it', async () => {
  const boss = { ...desk, permissions: [...desk.permissions, { permission: 'money.refund' }] };
  const done = { '/api/v1/money/credit': {}, '/api/v1/desk/gift-card/use': {} };
  const drawer = { currency: 'USD', expected: 0, items: [] };
  const sent = open(AT, { ...answers, ...done, '/api/v1/me': boss, '/api/v1/money/cash': drawer });
  await press('Give or take credit');
  await type('How much, in USD', '0');
  await type('Why, for staff only', 'A cold day');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await type('How much, in USD', '-5.50');
  await press('Save');
  await isClosed();
  await press('Use a gift card');
  await type('Code of the gift card', 'ABCD');
  await pressLast('Use a gift card');
  await isClosed();
  const at = { studio_id: 'stu_1', person_id: 'per_5' };
  expect(sent.map(({ input }) => input)).toEqual([
    { ...at, amount: -550, note: 'A cold day' },
    { ...at, code: 'ABCD' },
  ]);
});
