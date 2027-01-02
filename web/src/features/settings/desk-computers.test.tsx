// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { bay, manager } from '../../testing/harbour-week.ts';
import { ana, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const COMPUTERS = '/api/v1/auth/desk/computers';
const lead = { ...manager, permissions: [{ permission: 'team.edit' as const }] };
const front = {
  desk_computer_id: 'dkc_1',
  name: 'Front desk',
  lock_minutes: 15,
  added_at: '2027-01-01T12:00:00Z',
  used_at: '2027-01-05T12:00:00Z',
  shut: true,
  at_it: null,
  current: false,
};
const answers = { '/api/v1/me': lead, '/api/v1/places': { items: [bay] } };

it('makes this computer one of the desk', async () => {
  const sent = open('/settings/desks', {
    ...answers,
    [COMPUTERS]: { items: [] },
    [`${COMPUTERS}/register`]: { desk_computer_id: 'dkc_1' },
  });
  await press('Use this computer at the desk');
  await type('Name', 'Back desk');
  await pressLast('Use this computer at the desk');
  await expect.poll(() => sent.length).toBe(1);
  expect(sent[0]?.input).toEqual({ studio_id: 'stu_1', name: 'Back desk', lock_minutes: 15 });
});

it('opens one again after too many wrong PINs, and ends it', async () => {
  const sent = open('/settings/desks', {
    ...answers,
    [COMPUTERS]: { items: [front] },
    [`${COMPUTERS}/open`]: {},
    [`${COMPUTERS}/end`]: {},
  });
  expect(await screen.findByText('Takes no PINs')).toBeTruthy();
  await press('Take PINs again: Front desk');
  await press('End: Front desk');
  await press('End');
  await expect
    .poll(() => sent.map(({ path }) => path))
    .toEqual([`${COMPUTERS}/open`, `${COMPUTERS}/end`]);
  expect(sent[1]?.input).toEqual({ studio_id: 'stu_1', desk_computer_id: 'dkc_1' });
});

it('sets a PIN in the account of whoever works at a desk, and of nobody else', async () => {
  const works = { ...ana, permissions: [{ permission: 'bookings.edit' as const }] };
  const sent = open('/account', { '/api/v1/me': works, '/api/v1/auth/desk/pin/set': {} });
  await type('New PIN', '204918');
  await press('Set the PIN');
  await expect.poll(() => sent.length).toBe(1);
  expect(sent[0]?.input).toEqual({ pin: '204918' });
  cleanup();
  open('/account', { '/api/v1/me': ana });
  await screen.findByRole('heading', { name: 'Password' });
  expect(screen.queryByText('PIN for the front desk')).toBeNull();
});
