// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const seller = {
  merchant_id: 'mer_1',
  name: 'Harbour LLC',
  currency: 'USD',
  time_zone: 'America/New_York',
};
const summer = {
  discount_id: 'dsc_1',
  merchant_id: 'mer_1',
  currency: 'USD',
  plan: {
    code: 'SUMMER',
    off: { type: 'percent', bps: 1_000 },
    // Not at the start of a day, as when it was made without a first day.
    from: '2026-01-02T15:30:00Z',
    until: '2099-02-01T05:00:00Z',
    most_uses: 50,
    most_each: 1,
  },
  used: 3,
  version: 4,
};
const old = {
  ...summer,
  discount_id: 'dsc_2',
  plan: {
    code: 'OLD',
    off: { type: 'amount', amount: 500 },
    from: null,
    until: '2020-01-01T05:00:00Z',
    most_uses: null,
    most_each: null,
  },
  used: 1,
};
const LIST = '/api/v1/discounts';
const CHANGE = '/api/v1/discounts/change';
const office = {
  '/api/v1/me': { ...ana, permissions: [{ permission: 'offer.edit', studio_id: null }] },
  '/api/v1/products/office': { items: [], sellers: [seller] },
  '/api/v1/tax-rates': { items: [] },
  '/api/v1/services': { items: [] },
  '/api/v1/client-levels': { items: [] },
  '/api/v1/tags': { items: [] },
  [LIST]: { items: [summer, old] },
  [CHANGE]: {},
};
const last = (sent: ReturnType<typeof open>, path: string) =>
  sent.filter((one) => one.path === path).at(-1)?.input;

it('shows what a code does and how often it was used', async () => {
  open('/settings/products', office);
  const line = (await screen.findByText('SUMMER')).closest('li')?.textContent;
  expect(line).toContain('10% off');
  expect(line).toContain('used 3 of 50 times · once for each client');
  expect(line).toContain('January 31, 2099');
  const over = screen.getByText('OLD').closest('li')?.textContent;
  expect(over).toContain('$5.00 off');
  expect(over).toContain('over · used once');
  expect(screen.queryByRole('button', { name: 'End OLD' })).toBeNull();
});

it('makes a code for days of the seller', async () => {
  const sent = open('/settings/products', { ...office, '/api/v1/discounts/create': {} });
  await press('Make a code');
  await type('Code', '100');
  await type('How much is off, in USD or percent', '12.5%');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await type('Code', 'spring-5');
  await type('First day', '2027-03-01');
  await type('Last day', '2027-03-31');
  await type('For how many sales of each client', '2');
  await press('Save');
  await waitFor(() => {
    expect(last(sent, '/api/v1/discounts/create')).toEqual({
      merchant_id: 'mer_1',
      plan: {
        code: 'spring-5',
        off: { type: 'percent', bps: 1_250 },
        from: '2027-03-01T05:00:00.000Z',
        until: '2027-04-01T04:00:00.000Z',
        most_uses: null,
        most_each: 2,
      },
    });
  });
});

it('changes only what was touched', async () => {
  const sent = open('/settings/products', office);
  await press('Change SUMMER');
  await type('For how many sales', '');
  await press('Save');
  await waitFor(() => {
    expect(last(sent, CHANGE)).toEqual({
      discount_id: 'dsc_1',
      version: 4,
      plan: { ...summer.plan, most_uses: null },
    });
  });
});

it('ends a code now', async () => {
  const sent = open('/settings/products', office);
  await press('End it: SUMMER');
  await waitFor(() => {
    expect(last(sent, CHANGE)).toMatchObject({ discount_id: 'dsc_1', version: 4 });
  });
  expect(last(sent, CHANGE)).not.toMatchObject({ plan: { until: summer.plan.until } });
});

it('does not bring a code back that was ended in the middle of a day', async () => {
  const ended = { ...old, plan: { ...old.plan, until: '2026-01-05T20:12:00Z' } };
  const sent = open('/settings/products', { ...office, [LIST]: { items: [ended] } });
  await press('Change OLD');
  await type('Code', 'OLDER');
  await press('Save');
  await waitFor(() => {
    expect(last(sent, CHANGE)).toMatchObject({ plan: { ...ended.plan, code: 'OLDER' } });
  });
});

it('calls a planned code off at its beginning', async () => {
  const from = '2099-01-01T05:00:00Z';
  const planned = { ...summer, plan: { ...summer.plan, from, until: null } };
  const sent = open('/settings/products', { ...office, [LIST]: { items: [planned] } });
  await press('End it: SUMMER');
  await waitFor(() => {
    expect(last(sent, CHANGE)).toMatchObject({ plan: { from, until: from } });
  });
});

it('asks for the money of the business that is picked', async () => {
  const other = { ...seller, merchant_id: 'mer_2', name: 'Hill Inc', currency: 'CAD' };
  const sellers = [seller, other];
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/products/office': { items: [], sellers },
    '/api/v1/discounts/create': {},
  });
  await press('Make a code');
  fireEvent.change(await screen.findByLabelText('Who sells it'), { target: { value: 'mer_2' } });
  await type('Code', 'five');
  await type('How much is off, in CAD or percent', '5');
  await press('Save');
  await waitFor(() => {
    expect(last(sent, '/api/v1/discounts/create')).toMatchObject({
      merchant_id: 'mer_2',
      plan: { off: { type: 'amount', amount: 500 } },
    });
  });
});

it('speaks Spanish', async () => {
  open('/settings/products', office, { language: 'es' });
  const line = (await screen.findByText('SUMMER')).closest('li')?.textContent;
  expect(line).toContain('10% de descuento');
  expect(line).toContain('usado 3 de 50 veces · una vez por cliente');
});
