// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { hub } from '../../testing/harbour-posts.ts';
import { ana, type Answers, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const RESULTS = '/api/v1/marketing/referrals';
const SET = `${RESULTS}/set-offer`;
const none = {
  merchant_id: 'mer_1',
  merchant_name: 'Harbour',
  currency: 'USD',
  offer: null,
  friends: 0,
  rewarded: 0,
  income: 0,
  given: 0,
  rewards: 0,
};
const some = {
  ...none,
  offer: { is_on: true, off: { type: 'percent', bps: 1_000 }, reward: 2_000, version: 4 },
  friends: 3,
  rewarded: 1,
  income: 27_000,
  given: 3_000,
  rewards: 2_000,
};
const permissions = ['marketing.edit', 'offer.edit'].map((permission) => ({ permission }));
const page = (more: Answers) => open('/marketing/friends', { ...hub([]), ...more });

it('says what bringing a friend gives, and what came of it', async () => {
  page({ [RESULTS]: { items: [some] } });
  const gives = 'It is on · The friend gets 10% off, the client $20.00 of credit.';
  expect(await screen.findByText(gives)).toBeTruthy();
  const facts =
    '3 friends bought · $270.00 came in · $30.00 given as a discount · $20.00 given as credit, for 1 friend';
  expect(screen.getByText(facts)).toBeTruthy();
  expect(screen.getByText(/^Someone who may change the prices/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Set what it gives/ })).toBeNull();
});

it('turns it on, once both sides get something', async () => {
  const sent = page({
    [RESULTS]: { items: [none] },
    [SET]: {},
    '/api/v1/me': { ...ana, permissions },
  });
  expect(await screen.findByText('It is off. Nobody can bring a friend now.')).toBeTruthy();
  expect(screen.getByText('Nobody has brought a friend yet.')).toBeTruthy();
  await press('Set what it gives: Harbour');
  await type('Off the friend’s first purchase, in % or USD', '10');
  await type('Credit for the client, in USD', '0');
  await press('Save');
  expect(sent).toEqual([]);
  await type('Credit for the client, in USD', '15');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      merchant_id: 'mer_1',
      version: 0,
      is_on: true,
      off: { type: 'amount', amount: 1_000 },
      reward: 1_500,
    });
  });
});

it('says what was given also when the money went back', async () => {
  page({ [RESULTS]: { items: [{ ...some, friends: 0, income: 0, given: 0 }] } });
  expect(await screen.findByText(/\$20.00 given as credit, for 1 friend$/)).toBeTruthy();
  expect(screen.queryByText('Nobody has brought a friend yet.')).toBeNull();
});

it('offers nothing to set to whoever changes prices in one studio only', async () => {
  const one = permissions.map((each) => ({ ...each, studio_id: 'stu_1' }));
  page({ [RESULTS]: { items: [none] }, '/api/v1/me': { ...ana, permissions: one } });
  expect(await screen.findByText(/^Someone who may change the prices/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Set what it gives/ })).toBeNull();
});

it('turns it off and keeps what it gave', async () => {
  const sent = page({
    [RESULTS]: { items: [some] },
    [SET]: {},
    '/api/v1/me': { ...ana, permissions },
  });
  await press('Set what it gives: Harbour');
  screen.getByRole('checkbox', { name: 'Clients can bring friends' }).click();
  await press('Save');
  await waitFor(() => {
    const { offer } = some;
    expect(sent.at(-1)?.input).toEqual({ merchant_id: 'mer_1', ...offer, is_on: false });
  });
});
