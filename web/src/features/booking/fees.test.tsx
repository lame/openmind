// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { client, noFees, tenVisits, usesPass, visit } from '../../testing/harbour-visits.ts';
import { open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const OPTIONS = '/api/v1/bookings/options';
const CREATE = '/api/v1/bookings/create';
const FEES = '/api/v1/bookings/fees';
const card: Schemas['SavedCard'] = {
  card_id: 'pmt_1',
  merchant_id: 'mer_1',
  brand: 'visa',
  last4: '4242',
  expires: '2028-04',
  is_in_use: true,
};
const fees: Schemas['FeeTerms'] = {
  ...noFees,
  late_cancel: cents(1_500),
  no_show: cents(2_000),
  fee_for: 'everyone',
  card,
};
const made = { booking_id: 'bok_1', state: 'booked', kept_until: null };
const YES = /Charge a fee to my card \(Visa •••• 4242\)/;

const openTheClass = async () => {
  fireEvent.click(await screen.findByRole('button', { name: /Slow Flow/ }));
};

it('asks before a card may be charged, and sends the fees that stood there', async () => {
  const sent = open('/', { ...client, [OPTIONS]: usesPass, [FEES]: fees, [CREATE]: made });
  await openTheClass();
  expect(
    await screen.findByText(/late cancel costs \$15.00.*Not coming costs \$20.00/),
  ).toBeTruthy();
  const yes = await screen.findByRole<HTMLInputElement>('checkbox', { name: YES });
  expect(yes.checked).toBe(false);
  fireEvent.click(yes);
  await press('Book');
  expect(sent[0]?.input).toMatchObject({ agrees_to_fees: { late_cancel: 1_500, no_show: 2_000 } });
});

it('books without a yes, and then a fee is a bill', async () => {
  const sent = open('/', { ...client, [OPTIONS]: usesPass, [FEES]: fees, [CREATE]: made });
  await openTheClass();
  await screen.findByRole('checkbox', { name: YES });
  await press('Book');
  expect(sent[0]?.input).toMatchObject({
    agrees_to_fees: { late_cancel: null, no_show: null },
  });
});

it('says that a bill would come where no card is saved', async () => {
  open('/', { ...client, [OPTIONS]: usesPass, [FEES]: { ...fees, card: null } });
  await openTheClass();
  expect(await screen.findByText(/You would get a bill for it/)).toBeTruthy();
  expect(screen.queryByRole('checkbox')).toBeNull();
});

it('speaks of a fee for a pass without a limit only to who has one', async () => {
  const forNoLimit = { ...fees, fee_for: 'no_limit' };
  open('/', { ...client, [OPTIONS]: usesPass, [FEES]: forNoLimit });
  await openTheClass();
  expect(await screen.findByRole('button', { name: 'Book' })).toBeTruthy();
  expect(screen.queryByText(/costs \$15.00/)).toBeNull();
  cleanup();
  const unlimited = {
    ...usesPass,
    passes: [{ pass: { ...tenVisits, left: null }, problem: null }],
  };
  open('/', { ...client, [OPTIONS]: unlimited, [FEES]: forNoLimit });
  await openTheClass();
  expect(await screen.findByText(/costs \$15.00.*only for a pass that has no limit/)).toBeTruthy();
});

it('says who gets the bill where someone else pays', async () => {
  const others = { ...fees, card: null, is_yours: false };
  open('/', { ...client, [OPTIONS]: usesPass, [FEES]: others });
  await openTheClass();
  expect(await screen.findByText(/Whoever pays for them would get a bill/)).toBeTruthy();
});

it('says all that a late cancel costs, before it is done', async () => {
  const visitOf = { ...visit, cancel_until: '2027-01-05T13:00:00Z' };
  const fee = { amount: cents(1_605), currency: 'USD', due_at: '2027-01-08T05:00:00Z' };
  const says = async (late: Schemas['LateCost'], text: RegExp) => {
    open('/bookings', {
      ...client,
      '/api/v1/me/bookings': { coming: [visitOf], past: [] },
      [FEES]: { ...fees, late },
    });
    await press('Cancel it: Slow Flow');
    expect(await screen.findByText(text)).toBeTruthy();
    cleanup();
  };
  await says({ loss: 'visit', fee: null }, /too late to cancel for free. The visit is used up/);
  await says({ loss: 'fee', fee }, /costs a fee of \$16.05. The visit itself is not used/);
  await says({ loss: 'nothing', fee: null }, /^It costs nothing\.$/);
  await says({ loss: 'deposit', fee: null }, /It costs the deposit/);
  await says({ loss: 'price', fee: null }, /The whole price is billed/);
});
