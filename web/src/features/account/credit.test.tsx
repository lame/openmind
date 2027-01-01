// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { alertText, ana, open, press, pressLast, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const credit = {
  merchant_id: 'mer_1',
  merchant_name: 'Harbour',
  studio_ids: ['stu_1'],
  currency: 'USD',
  time_zone: 'America/New_York',
  left: 4_500,
  moves: [
    { amount: -500, reason: 'spent', at: '2027-01-05T15:00:00Z' },
    { amount: 5_000, reason: 'gift_card', at: '2027-01-04T15:00:00Z' },
  ],
};
const bought = (id: string, state: string) => ({
  order_line_id: `line_${id}`,
  total: 5_000,
  gift_card: { gift_card_id: id, state, stopped: false, last_day: '2028-01-05' },
});
const home = {
  '/api/v1/me': ana,
  '/api/v1/me/credit': { items: [credit] },
};
const USE = '/api/v1/gift-cards/use';

it('shows what there is to spend, and takes a gift card', async () => {
  const over = refused('gift_card_over');
  const sent = open('/account', {
    ...home,
    [USE]: [over, { merchant_id: 'mer_1', amount: 2_500, currency: 'USD' }],
  });
  const own = within(await screen.findByRole('region', { name: 'Credit' }));
  expect(await own.findByText('$45.00 to spend')).toBeTruthy();
  expect(own.getByText(/-\$5.00 · paid with it/)).toBeTruthy();
  await press('Use a gift card');
  await type('Code of the gift card', 'abcd efgh ijkl mnop');
  await pressLast('Use a gift card');
  expect(await alertText()).toContain('was used or paid back');
  await pressLast('Use a gift card');
  expect(await screen.findByText('$25.00 became credit.')).toBeTruthy();
  expect(sent[0]?.input).toEqual({ code: 'abcd efgh ijkl mnop' });
});

it('shows the code of a gift card that nobody used yet', async () => {
  open('/account', {
    ...home,
    '/api/v1/me/orders': {
      items: [{ currency: 'USD', lines: [bought('gft_1', 'active'), bought('gft_2', 'used')] }],
    },
    '/api/v1/gift-cards/code': { code: 'ABCD-EFGH-IJKL-MNOP' },
  });
  const cards = within(await screen.findByRole('region', { name: 'Gift cards that you bought' }));
  expect(cards.getAllByRole('listitem')).toHaveLength(1);
  expect(cards.getByText('can be used until January 5, 2028')).toBeTruthy();
  await press('Show the code');
  expect(await screen.findByText('ABCD-EFGH-IJKL-MNOP')).toBeTruthy();
  await press('Close');
  await waitFor(() => {
    expect(screen.queryByText('ABCD-EFGH-IJKL-MNOP')).toBeNull();
  });
});
