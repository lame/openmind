// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const label = 'Send me text messages about my bookings and classes';
const mine = { offered: true, phone: null, wanted: false, stopped: false };

it('turns texts on for a number', async () => {
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/me/texts': mine,
    '/api/v1/me/texts/set': {},
  });
  const tick = await screen.findByLabelText<HTMLInputElement>(label);
  expect(tick.checked).toBe(false);
  expect(screen.getByText(/Reply STOP to any of them/)).toBeTruthy();
  expect(screen.queryByLabelText('Mobile number')).toBeNull();
  fireEvent.click(tick);
  await type('Mobile number', '+13055550123');
  fireEvent.submit(tick.closest('form') ?? tick);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ wanted: true, phone: '+13055550123' });
  });
  expect(await screen.findByText('Saved.')).toBeTruthy();
});

it('turns them off without a number', async () => {
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/me/texts': { ...mine, phone: '+13055550123', wanted: true },
    '/api/v1/me/texts/set': {},
  });
  const tick = await screen.findByLabelText<HTMLInputElement>(label);
  expect(screen.getByLabelText('Mobile number')).toBeTruthy();
  fireEvent.click(tick);
  fireEvent.submit(tick.closest('form') ?? tick);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ wanted: false, phone: null });
  });
});

it('says what to do after STOP', async () => {
  open('/account', {
    '/api/v1/me': ana,
    '/api/v1/me/texts': { ...mine, phone: '+13055550123', stopped: true },
  });
  expect(await screen.findByText(/first write START/)).toBeTruthy();
});

it('shows nothing where the studio sends no texts', async () => {
  open('/account', {
    '/api/v1/me': ana,
    '/api/v1/me/texts': { ...mine, offered: false },
  });
  expect(await screen.findByText('News and offers', { exact: false })).toBeTruthy();
  expect(screen.queryByLabelText(label)).toBeNull();
});
