// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { hub, planned, summer } from '../../testing/harbour-posts.ts';
import { ana, type Answers, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const CODES = '/api/v1/marketing/codes';
const SET_PLAN = `${CODES}/set-plan`;
const old = {
  ...summer,
  discount_id: 'dis_2',
  code: 'OLD-5',
  off: { type: 'amount', amount: 500 },
  until: null,
  works: false,
  plan_id: 'pla_1',
};
const sold = {
  discount_id: 'dis_1',
  currency: 'USD',
  sales: 12,
  new_clients: 1,
  income: 108_000,
  given: 12_000,
};
const codes = { [CODES]: { items: [summer, old] }, [`${CODES}/results`]: { items: [sold] } };

const planPage = (more: Answers) =>
  open('/marketing/plans/pla_1', {
    ...hub([]),
    '/api/v1/marketing/links': { items: [] },
    '/api/v1/marketing/plans/result': {
      all: { visits: 0, sign_ups: 0, bookings: 0, sales: 0, new_clients: 0 },
      income: [],
      by_source: [],
    },
    '/api/v1/marketing/posts?plan_id=pla_1': { items: [planned] },
    ...codes,
    ...more,
  });

it('lists what each code brought in, and puts one in a plan', async () => {
  const sent = open('/marketing/codes', { ...hub([]), ...codes, [SET_PLAN]: {} });
  expect(await screen.findByText('SUMMER-10 · 10% off · until January 31, 2027')).toBeTruthy();
  const facts = '12 sales · 1 new client · $1,080.00 came in · $120.00 given as a discount';
  expect(await screen.findByText(facts)).toBeTruthy();
  expect(screen.getByText('Nobody has used it yet.')).toBeTruthy();
  expect(screen.getByText(/does not work now/)).toBeTruthy();
  expect(await screen.findByText('Plan: January launch')).toBeTruthy();
  expect(screen.getByText(/^Someone who may change the prices/)).toBeTruthy();
  await press('Choose a plan: SUMMER-10');
  await type('Plan', 'pla_1');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ discount_id: 'dis_1', plan_id: 'pla_1' });
  });
});

it('leads whoever may make codes to where they are made', async () => {
  const permissions = ['marketing.edit', 'offer.edit'].map((permission) => ({ permission }));
  open('/marketing/codes', { ...hub([]), '/api/v1/me': { ...ana, permissions } });
  const link = await screen.findByRole('link', { name: 'Make or change codes' });
  expect(link.getAttribute('href')).toBe('/settings/products');
  expect(await screen.findByText('There are no discount codes yet.')).toBeTruthy();
});

it('shows the codes of a plan, and adds one', async () => {
  const sent = planPage({ [SET_PLAN]: {} });
  expect(await screen.findByText(/^OLD-5 · \$5.00 off/)).toBeTruthy();
  expect(screen.queryByText(/^SUMMER-10/)).toBeNull();
  await press('Add a code');
  await press('Save');
  expect(sent).toEqual([]);
  await type('Discount code', 'dis_1');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ discount_id: 'dis_1', plan_id: 'pla_1' });
  });
});

it('makes a link that brings a code along', async () => {
  const sent = planPage({ '/api/v1/marketing/links/create': {} });
  await press('Make a link');
  await type('Discount code', 'dis_1');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ plan_id: 'pla_1', discount_id: 'dis_1' });
  });
});

it('gives whoever writes a post the codes that work, to copy', async () => {
  const copied: string[] = [];
  const copy = (text: string) => {
    copied.push(text);
    return Promise.resolve(true);
  };
  open('/marketing/posts', { ...hub([]), ...codes }, { copy });
  await press('Write a post');
  await type('A discount code to mention', 'dis_1');
  expect(screen.queryByRole('option', { name: /OLD-5/ })).toBeNull();
  await press('Copy the code: SUMMER-10');
  expect(await screen.findByText('Copied.')).toBeTruthy();
  expect(copied).toEqual(['SUMMER-10']);
});

it('says whose code it is where several sell, and which plan would lose it', async () => {
  const theirs = { ...old, merchant_name: 'Bay', plan_id: 'pla_2', works: true };
  planPage({ [CODES]: { items: [summer, theirs] } });
  await press('Add a code');
  const names = screen.getAllByRole('option').map(({ textContent }) => textContent);
  expect(names).toEqual([
    'No code',
    'SUMMER-10 · 10% off · Harbour · until January 31, 2027',
    'OLD-5 · $5.00 off · Bay · Plan: A plan that was removed',
  ]);
});
