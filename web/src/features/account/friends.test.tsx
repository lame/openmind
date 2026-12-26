// @vitest-environment happy-dom
import { cleanup, screen, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const MINE = '/api/v1/me/referrals';
const harbour = {
  merchant_id: 'mer_1',
  merchant_name: 'Harbour',
  studio_ids: ['stu_1'],
  currency: 'USD',
  offer: { off: { type: 'percent', bps: 1_000 }, reward: 2_000 },
  waiting: 0,
  rewarded: 0,
  rewards: 0,
};
const link = 'https://harbour.example/prices?discount=K7MR2QXB';
const own = async () => within(await screen.findByRole('region', { name: 'Bring a friend' }));

it('gives a client their link once they ask for it', async () => {
  const before = { code: null, link: null, items: [harbour] };
  const answers = [before, { ...before, code: 'K7MR2QXB', link }];
  const sent = open('/account', {
    '/api/v1/me': ana,
    [MINE]: answers,
    [`${MINE}/start`]: { code: 'K7MR2QXB', link },
  });
  const part = await own();
  expect(
    part.getByText(/^Your friend gets 10% off the first purchase. You get \$20.00 of credit/),
  ).toBeTruthy();
  await press('Get my link');
  expect(await screen.findByText(link)).toBeTruthy();
  expect(screen.getByText('Your code: K7MR2QXB')).toBeTruthy();
  expect(sent.map(({ input }) => input)).toEqual([{}]);
});

it('says how many friends came, also where the offer is over', async () => {
  const bay = { ...harbour, merchant_id: 'mer_2', merchant_name: 'Bay', offer: null };
  const items = [
    { ...harbour, waiting: 2 },
    { ...bay, rewarded: 1, rewards: 2_000 },
  ];
  open('/account', { '/api/v1/me': ana, [MINE]: { code: 'K7MR2QXB', link, items } });
  const part = await own();
  expect(part.getByText(/^Harbour: Your friend gets/)).toBeTruthy();
  expect(part.getByText('2 friends have bought and not come yet')).toBeTruthy();
  expect(part.getByText(/^Bay: There is no new offer/)).toBeTruthy();
  expect(part.getByText('1 friend came · $20.00 of credit for you')).toBeTruthy();
});

it('shows nothing where no studio offers it', async () => {
  open('/account', { '/api/v1/me': ana, [MINE]: { code: null, link: null, items: [] } });
  expect(await screen.findByRole('region', { name: 'Credit' })).toBeTruthy();
  expect(screen.queryByText('Bring a friend')).toBeNull();
});
