// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { january } from '../../testing/harbour-books.ts';
import { bay } from '../../testing/harbour-week.ts';
import { ana, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const keeper: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'money.view' }, { permission: 'money.edit' }],
};
const amounts = (amount: number, before = 0, year_before = 0): Schemas['Compared'] => ({
  amount: cents(amount),
  before: cents(before),
  year_before: cents(year_before),
});
const december: Schemas['MonthReport'] = {
  merchant_id: 'mer_1',
  currency: 'USD',
  from: '2026-12-01',
  until: '2026-12-31',
  state: 'over',
  today: '2027-01-05',
  studios: [{ studio_id: bay.studio.studio_id, name: 'Bay' }],
  has_before: true,
  has_year_before: false,
  lines: [
    {
      account: 'revenue_classes',
      group: 'income',
      expense: null,
      amounts: amounts(500_000, 400_000),
    },
    { account: 'other_expense', group: 'cost', expense: 'rent', amounts: amounts(0, 180_000) },
    { account: 'other_expense', group: 'cost', expense: null, amounts: amounts(300) },
  ],
  income: amounts(500_000, 400_000),
  costs: amounts(300, 180_000),
  result: amounts(499_700, 220_000),
  tax: amounts(3_500, 2_800),
  to_do: [],
};
const mats: Schemas['ExpenseInfo'] = {
  expense_id: 'xpn_1',
  studio_id: bay.studio.studio_id,
  studio: 'Bay',
  day: '2026-12-04',
  counts_on: '2026-12-04',
  kind: 'supplies',
  payee: 'Mat Maker',
  amount: cents(2_550),
  from: 'drawer',
  note: 'Ten mats',
  is_removed: false,
};
const spent = (...items: Schemas['ExpenseInfo'][]): Schemas['Expenses'] => ({
  merchant_id: 'mer_1',
  currency: 'USD',
  items,
  has_more: false,
});
const entry = (id: string, lines: [string, number][]): Schemas['JournalInfo'] => ({
  entry_id: id,
  day: '2026-12-04',
  kind: 'expense',
  source: 'expense',
  source_id: 'xpn_1',
  studio: 'Bay',
  payee: 'Mat Maker',
  lines: lines.map(([account, amount]) => ({ account, amount: cents(amount) })),
});
const MONTH = '/api/v1/money/month';
const EXPENSES = '/api/v1/money/expenses';
const ADD = '/api/v1/money/expenses/add';
const REMOVE = '/api/v1/money/expenses/remove';
const JOURNAL = '/api/v1/money/journal';
const office = {
  '/api/v1/me': keeper,
  '/api/v1/money/statement': { ...january, closed_through: null, standing: [] },
  '/api/v1/money/payouts': {
    merchant_id: 'mer_1',
    currency: 'USD',
    read_until: null,
    is_behind: false,
    waiting: 0,
    waiting_elsewhere: 0,
    items: [],
    to_look_at: [],
  },
  [MONTH]: december,
  [EXPENSES]: spent(mats),
};
const PLACE = '/books?month=2026-12';
const rows = async () => (await screen.findAllByRole('row')).map((row) => row.textContent);

it('shows a month beside the one before, with bills by what they were for', async () => {
  open(PLACE, office);
  expect(await rows()).toEqual([
    'WhatHow muchMonth before',
    'Classes and sessions$5,000.00$4,000.00',
    'Income$5,000.00$4,000.00',
    'Rent$0.00$1,800.00',
    'Other costs$3.00$0.00',
    'Costs$3.00$1,800.00',
    'Income less costs$4,997.00$2,200.00',
    'Besides: tax that clients paid$35.00$28.00',
  ]);
});

it('says what to look at before the month is closed, with a way there', async () => {
  const at = { studio_id: bay.studio.studio_id, studio: 'Bay' };
  const to_do: Schemas['BeforeClosing'][] = [
    { what: 'pay_not_released', ...at, people: 2, day: '2026-12-21' },
    { what: 'cash_not_counted', ...at },
    { what: 'expense_missing', expense: 'rent' },
    { what: 'stripe_not_read' },
    { what: 'books_off' },
  ];
  open(PLACE, { ...office, [MONTH]: { ...december, to_do } });
  const pay = await screen.findByRole('link', { name: 'Pay for 2 people at Bay is not released' });
  expect(pay.getAttribute('href')).toContain('day=2026-12-21');
  expect(screen.getByRole('link', { name: /The cash at Bay/ })).toBeTruthy();
  for (const said of [
    /^Rent: paid in the two months before/,
    /^Stripe was not read/,
    /See above/,
  ]) {
    expect(screen.getByText(said)).toBeTruthy();
  }
});

it('writes a bill down', async () => {
  const sent = open(PLACE, { ...office, [ADD]: { expense_id: 'xpn_2', counts_on: '2027-01-05' } });
  await press('Write a bill down');
  await screen.findByLabelText(/^Who got the money/);
  await pressLast('Save');
  expect(sent).toEqual([]);
  await type('Who got the money', 'Harbour Properties');
  await type('How much, in USD', '1850.00');
  await pressLast('Save');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([
      {
        merchant_id: 'mer_1',
        studio_id: bay.studio.studio_id,
        day: '2026-12-31',
        kind: 'rent',
        payee: 'Harbour Properties',
        amount: 185_000,
        from: 'bank',
        note: null,
      },
    ]);
  });
});

it('writes the same bill down again, and takes one back', async () => {
  const sent = open(PLACE, {
    ...office,
    [ADD]: { expense_id: 'xpn_2', counts_on: '2027-01-05' },
    [REMOVE]: {},
  });
  await press('Again: Mat Maker, $25.50, December 4, 2026');
  await screen.findByLabelText(/^Who got the money/);
  await pressLast('Save');
  await waitFor(() => {
    expect(sent[0]?.input).toMatchObject({
      kind: 'supplies',
      amount: 2_550,
      from: 'drawer',
      day: '2027-01-05',
    });
  });
  await screen.findByText(/It counts on January 5, 2027/);
  await press('Take back: Mat Maker, $25.50, December 4, 2026');
  await pressLast('Take back');
  await waitFor(() => {
    expect(sent[1]?.input).toEqual({ expense_id: 'xpn_1' });
  });
});

it('leaves a bill alone that was taken back, and for whoever only looks', async () => {
  open(PLACE, {
    ...office,
    [EXPENSES]: spent({ ...mats, is_removed: true, amount: cents(-2_550) }),
  });
  await screen.findByText(/taken back/);
  expect(screen.queryByRole('button', { name: /Mat Maker/ })).toBeNull();
  cleanup();
  const viewer = { ...keeper, permissions: [{ permission: 'money.view' } as const] };
  open(PLACE, { ...office, '/api/v1/me': viewer });
  await screen.findByText(/Mat Maker/);
  expect(screen.queryByRole('button', { name: /bill/ })).toBeNull();
});

it('gives the accountant the sums and every entry, also when they come in parts', async () => {
  const files: [string, string][] = [];
  const saveText = (text: string, name: string) => {
    files.push([name, text]);
  };
  const parts = [
    {
      merchant_id: 'mer_1',
      currency: 'USD',
      next: 'jrn_1',
      items: [
        entry('jrn_1', [
          ['other_expense', 2_550],
          ['cash_on_hand', -2_550],
        ]),
      ],
    },
    {
      merchant_id: 'mer_1',
      currency: 'USD',
      next: null,
      items: [
        entry('jrn_2', [
          ['other_expense', 100],
          ['bank', -100],
        ]),
      ],
    },
  ];
  open(PLACE, { ...office, [JOURNAL]: [...parts, ...parts] }, { saveText });
  await press('Download the sums');
  await waitFor(() => {
    expect(files).toHaveLength(1);
  });
  await press('Download every entry');
  await waitFor(() => {
    expect(files).toHaveLength(2);
  });
  expect(files[0]).toEqual([
    'sums-2026-12.csv',
    '\uFEFFAccount,Debit,Credit\r\nOther costs,26.50,\r\nCash in the drawer,,25.50\r\n"At the bank, as far as it came from here",,1.00\r\n',
  ]);
  const lines = files[1]?.[1].split('\r\n') ?? [];
  expect(lines[1]).toBe('2026-12-04,jrn_1,Bill,Bay,Other costs,25.50,,Mat Maker,xpn_1');
  expect(lines).toHaveLength(6);
});

it('saves no file when a part of it is missing', async () => {
  const files: string[] = [];
  open(PLACE, office, { saveText: (_, name) => void files.push(name) });
  await press('Download the sums');
  await screen.findByRole('alert');
  expect(files).toEqual([]);
});

it('keeps what is owed to each other studio apart in the files', async () => {
  const files: string[] = [];
  const between = (other_merchant_id: string, amount: number) => ({
    account: 'due_between_studios',
    amount,
    other_merchant_id,
  });
  const lines = [between('mer_2', 100), between('mer_3', -100)];
  const merchants = [
    { merchant_id: 'mer_2', name: 'Bay' },
    { merchant_id: 'mer_3', name: 'Cove' },
  ];
  open(
    PLACE,
    {
      ...office,
      '/api/v1/money/statement': { ...january, merchants },
      [JOURNAL]: {
        merchant_id: 'mer_1',
        currency: 'USD',
        next: null,
        items: [{ ...entry('jrn_1', []), lines }],
      },
    },
    { saveText: (text) => void files.push(text) },
  );
  await press('Download the sums');
  await waitFor(() => {
    expect(files).toEqual([
      '\uFEFFAccount,Debit,Credit\r\nBetween studios: Bay,1.00,\r\nBetween studios: Cove,,1.00\r\n',
    ]);
  });
});

it('asks which studio when there are several and the money came from a drawer', async () => {
  const studios = [
    { studio_id: 'stu_1', name: 'Bay' },
    { studio_id: 'stu_2', name: 'Cove' },
  ];
  const sent = open(PLACE, { ...office, [MONTH]: { ...december, studios } });
  await press('Write a bill down');
  await type('Who got the money', 'Mat Maker');
  await type('How much, in USD', '5');
  fireEvent.click(await screen.findByLabelText('The cash drawer'));
  await pressLast('Save');
  await waitFor(() => {
    expect(screen.getByLabelText(/^For which studio/).getAttribute('aria-invalid')).toBe('true');
  });
  expect(sent).toEqual([]);
});
