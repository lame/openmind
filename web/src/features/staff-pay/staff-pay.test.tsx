// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import {
  bo,
  candles,
  cy,
  DAYS,
  detail,
  flow,
  hours,
  period,
  withPay,
} from '../../testing/harbour-pay.ts';
import { alertText, open, press, pressLast, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const pick = (label: string, value: string) => {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
};
const ONE = '/staff-pay?view=period&day=2027-01-04&person=per_2';
const withSum = (sum: Partial<Schemas['PaySum']>, more: Partial<Schemas['PayDetail']> = {}) =>
  withPay({ '/api/v1/pay/statement': { ...detail, ...more, sum: { ...bo, ...sum } } });

it('shows everyone who is owed something, and who was passed over before', async () => {
  open('/staff-pay', withPay());
  await screen.findByRole('heading', { name: 'January 4, 2027 to January 17, 2027' });
  const [first, second, before] = within(screen.getByRole('main')).getAllByRole('listitem');
  expect(first?.textContent).toContain('Bo Lin Ready to release$115.00');
  expect(second?.textContent).toContain('Cy Fox Something is missing$0.00');
  expect(before?.textContent).toContain('Cy Fox · December 21, 2026 to January 3, 2027');
  const link = within(before ?? document.body).getByRole('link', { name: 'Cy Fox' });
  expect(link.getAttribute('href')).toContain('day=2026-12-21');
});

it('releases only what is ready, with the totals that were shown', async () => {
  const sent = open('/staff-pay', withPay({ '/api/v1/pay/release': {} }));
  await press('Release: Bo Lin');
  expect(screen.getByRole('dialog').textContent).toContain('never changes');
  expect(sent).toHaveLength(0);
  await press('Release');
  expect(sent).toMatchObject([
    {
      path: '/api/v1/pay/release',
      input: {
        studio_id: 'stu_1',
        day: DAYS.from,
        people: [{ person_id: 'per_2', total: 11_500, to_pay: 11_500 }],
      },
    },
  ]);
});

it('marks everyone who was released as paid at once', async () => {
  const items = [
    { ...bo, state: 'released', statement_id: 'pay_1' },
    { ...cy, state: 'released', statement_id: 'pay_2', gaps: [], to_pay: 1000 },
  ];
  const sent = open(
    '/staff-pay',
    withPay({ '/api/v1/pay': { ...period, items, others: [] }, '/api/v1/pay/mark-paid': {} }),
  );
  await press('Mark all 2 as paid');
  expect(screen.getByRole('dialog').textContent).toContain('$125.00');
  pick('How', 'payroll');
  await type('Paid on', '2027-01-20');
  await press('Mark as paid');
  expect(sent).toMatchObject([
    {
      input: {
        studio_id: 'stu_1',
        statement_ids: ['pay_1', 'pay_2'],
        paid: { on: '2027-01-20', how: 'payroll' },
      },
    },
  ]);
});

it('gives a file for the payroll', async () => {
  const files: [string, string][] = [];
  open('/staff-pay', withPay(), {
    saveText: (text, name) => {
      files.push([text, name]);
    },
  });
  await press('Download for payroll');
  const [[text, name] = ['', '']] = files;
  expect(name).toBe('pay-2027-01-04-2027-01-17.csv');
  expect(text).toContain('Bo Lin,2027-01-04,2027-01-17,Ready to release,115.00,115.00,,');
});

it('says where to set the pay period when there is none', async () => {
  open('/staff-pay', withPay({ '/api/v1/pay': refused('not_found') }));
  const link = await screen.findByRole('link', { name: 'Set it with the hours' });
  expect(link.getAttribute('href')).toContain('view=pay');
});

it('changes nothing for someone who may only look', async () => {
  open('/staff-pay', withPay({}, ['pay.view']));
  await screen.findAllByText('Bo Lin');
  expect(screen.queryByRole('button', { name: /Release|Mark|Add/ })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Download for payroll' })).toBeTruthy();
});

it('shows how each line was worked out', async () => {
  open(ONE, withPay());
  await screen.findByText(/Flow · Monday/);
  const rows = within(screen.getByRole('main')).getAllByRole('listitem');
  expect(rows[0]?.textContent).toContain('Flow · Monday, January 4');
  expect(rows[0]?.textContent).toContain(
    '$50.00 for each class · $5.00 more for each person above 10 · 12 people count · 60 min',
  );
  expect(rows[1]?.textContent).toContain('Hours, week of January 4, 20272.5 h at $20.00$50.00');
  expect(rows[2]?.textContent).toContain('Added by hand');
});

it('shows a share, a salary, what was paid before, and what is gone', async () => {
  const lines: Schemas['OwedLine'][] = [
    {
      ...flow,
      basis: {
        type: 'session',
        terms: {
          type: 'share',
          share: 6000,
          fees: 300,
          costs: cents(500),
          member_visit: cents(1200),
          least: cents(3000),
        },
        people: 8,
        minutes: 60,
        income: { brought_in: cents(9000), member_visits: 2 },
      },
      paid_before: cents(1000),
    },
    {
      ...hours,
      about: { type: 'salary', of: '2027-01-04' },
      basis: { type: 'salary', parts: [{ yearly: cents(5_200_000), days: 7 }] },
    },
    {
      ...candles,
      basis: { type: 'gone' },
      worth: cents(0),
      paid_before: cents(500),
      amount: cents(-500),
    },
  ];
  open(ONE, withSum({ total: cents(-500), carried: cents(-200), to_pay: cents(0) }, { lines }));
  await screen.findByText(/Flow · Monday/);
  const text = screen.getByRole('main').textContent;
  expect(text).toContain(
    '60% of what the class brought in · less 3% for card fees · less $5.00 for costs · a visit with a membership counts as $12.00 · at least $30.00 · 8 people count · 60 min · brought in $90.00 · 2 visits with a membership · $10.00 of it was paid before',
  );
  expect(text).toContain('Salary, week of January 4, 20277 days of $52,000.00 a year');
  expect(text).toContain('does not count any more-$5.00');
  expect(screen.queryByRole('button', { name: 'Take away: Candles' })).toBeNull();
  expect(screen.getByText('$2.00 was paid too much before, so it comes off.')).toBeTruthy();
  expect(screen.getByText('$7.00 is left to come off the next one.')).toBeTruthy();
});

it('leads to what is missing', async () => {
  open(ONE, withSum({ ...cy }));
  const missing = await screen.findByText(/Nobody said what Flow on January 5, 2027 is paid/);
  expect(within(missing).getByRole('link').getAttribute('href')).toContain('view=terms');
  const late = screen.getByText(/The hours in the week of January 11, 2027 are not approved/);
  const href = within(late).getByRole('link').getAttribute('href');
  expect(href).toContain('person=per_3');
  expect(href).toContain('day=2027-01-11');
  expect(screen.queryByRole('button', { name: /Release/ })).toBeNull();
});

it('holds a statement back with a reason, and lets it go on', async () => {
  const sent = open(ONE, { ...withPay(), '/api/v1/pay/hold': {} });
  await press('Hold it back');
  await pressLast('Hold it back');
  await alertText();
  expect(sent).toHaveLength(0);
  await type('Why it waits', 'Is Tuesday right?');
  await pressLast('Hold it back');
  expect(sent).toMatchObject([
    { input: { person_id: 'per_2', day: DAYS.from, because: 'Is Tuesday right?' } },
  ]);
  cleanup();
  const later = open(ONE, {
    ...withSum({ state: 'held', held_because: 'Is Tuesday right?' }),
    '/api/v1/pay/hold': {},
  });
  await screen.findByText('It waits: Is Tuesday right?');
  await press('Let it go on');
  expect(later).toMatchObject([{ input: { person_id: 'per_2', because: null } }]);
});

it('takes back that something was paid', async () => {
  const sent = open(ONE, {
    ...withSum({
      state: 'paid',
      statement_id: 'pay_1',
      paid: { on: '2027-01-20', how: 'bank' },
    }),
    '/api/v1/pay/mark-paid': {},
  });
  await screen.findByText('Paid on January 20, 2027 · Bank transfer');
  await press('It was not paid after all');
  expect(sent).toMatchObject([{ input: { statement_ids: ['pay_1'], paid: null } }]);
});

it('takes an amount off, and takes an extra away', async () => {
  const sent = open(ONE, {
    ...withPay(),
    '/api/v1/pay/extras/add': { pay_extra_id: 'ext_2' },
    '/api/v1/pay/extras/remove': {},
  });
  await press('Take away: Candles');
  await press('Add or take off an amount');
  await type('What it is for', 'A mat');
  await type('Amount, USD', 'ten');
  fireEvent.click(screen.getByLabelText('Take it off'));
  await press('Save');
  await alertText();
  expect(sent).toHaveLength(1);
  await type('Amount, USD', '10.50');
  await press('Save');
  expect(sent).toMatchObject([
    { input: { studio_id: 'stu_1', pay_extra_id: 'ext_1' } },
    { input: { person_id: 'per_2', day: DAYS.until, label: 'A mat', amount: -1050 } },
  ]);
});

it('gives the lines of one person as a file', async () => {
  const files: [string, string][] = [];
  open(ONE, withPay(), {
    saveText: (text, name) => {
      files.push([text, name]);
    },
  });
  await press('Download the lines');
  const [[text, name] = ['', '']] = files;
  expect(name).toBe('pay-Bo-Lin-2027-01-04-2027-01-17.csv');
  expect(text).toContain('"Hours, week of January 4, 2027",2.5 h at $20.00,50.00');
});

it('does not let someone change their own pay', async () => {
  open(ONE, withSum({ may_change: false }));
  await screen.findByText('Someone else has to change your own pay.');
  expect(screen.queryByRole('button', { name: /Release|Hold|Add|Take/ })).toBeNull();
});

it('shows people their own statements, and the older ones', async () => {
  const own: Schemas['MyPayStatement'] = {
    statement_id: 'pay_1',
    studio: 'Bay',
    ...DAYS,
    currency: 'USD',
    total: cents(11_500),
    carried: cents(0),
    to_pay: cents(11_500),
    paid: null,
    lines: [flow],
  };
  open(
    '/staff-pay',
    withPay({ '/api/v1/me/pay': { items: [own], older: '2027-01-04' } }, ['tasks.edit']),
  );
  const one = await screen.findByRole('region', {
    name: 'January 4, 2027 to January 17, 2027 · Bay',
  });
  expect(one.textContent).toContain('To pay$115.00');
  expect(screen.queryByRole('link', { name: 'What was agreed' })).toBeNull();
  await press('Older ones');
  await press('The newest');
  expect(await screen.findByRole('button', { name: 'Older ones' })).toBeTruthy();
});

it('keeps in sight what was released for other days, and marks it as paid', async () => {
  const sent = open('/staff-pay', withPay({ '/api/v1/pay/mark-paid': {} }));
  const other = await screen.findByRole('region', { name: 'Other statements' });
  expect(other.textContent).toContain('Bo Lin · December 14, 2026 to December 20, 2026');
  const link = within(other).getByRole('link').getAttribute('href');
  expect(link).toContain('statement=stm_9');
  await press('Mark as paid: Bo Lin');
  await press('Mark as paid');
  expect(sent).toMatchObject([{ input: { statement_ids: ['stm_9'] } }]);
});

it('adds an amount for someone who has nothing else', async () => {
  const sent = open('/staff-pay', withPay({ '/api/v1/pay/extras/add': { pay_extra_id: 'ext_2' } }));
  await press('Add an amount for someone');
  const whom = await screen.findByLabelText('For whom');
  // Nobody changes their own pay.
  expect(whom.textContent).toBe('Bo Lin');
  await type('What it is for', 'A bonus');
  await type('Amount, USD', '100');
  await press('Save');
  expect(sent).toMatchObject([
    { input: { person_id: 'per_2', day: DAYS.until, label: 'A bonus', amount: 10_000 } },
  ]);
});

it('names what is missing from before, and still lets it be released', async () => {
  open(ONE, withSum({ late: [{ type: 'hours_not_approved', monday: '2026-12-28' }] }));
  await screen.findByText(/It holds nothing up/);
  expect(screen.getByText(/The hours in the week of December 28, 2026/)).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Release: Bo Lin' })).toBeTruthy();
});
