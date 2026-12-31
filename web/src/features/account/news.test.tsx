// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const said = (
  marketing_email: string,
  comes_back_since: string | null = null,
  no_we_miss_you = false,
) => ({
  marketing_email,
  evidence: null,
  at: null,
  comes_back_since,
  no_we_miss_you,
});

it.each([
  ['unknown', false, true],
  ['granted', true, false],
] as const)('turns news by email from %s to the other', async (now, isOn, wanted) => {
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/me/consents': [said(now), said(wanted ? 'granted' : 'refused')],
    '/api/v1/me/consents/set': {},
  });
  const tick = await screen.findByLabelText<HTMLInputElement>('Send me news and offers by email');
  expect(tick.checked).toBe(isOn);
  fireEvent.click(tick);
  const form = tick.closest('form');
  if (form === null) {
    throw new Error('the tick is in a form');
  }
  fireEvent.submit(form);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ marketing_email: wanted });
  });
  expect(await screen.findByText('Saved.')).toBeTruthy();
});

it.each([
  ['2027-01-04T16:00:00Z', true],
  [null, false],
] as const)('says that nothing arrives at the address: %s', async (since, isThere) => {
  open('/account', { '/api/v1/me': ana, '/api/v1/me/consents': said('granted', since) });
  await screen.findByLabelText('Send me news and offers by email');
  const alert = screen.queryByText(/^News and offers do not arrive at this address/);
  expect(alert !== null).toBe(isThere);
});

it('gives back the emails that someone had ended', async () => {
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/me/consents': [said('granted', null, true), said('granted')],
    '/api/v1/me/we-miss-you/set': {},
  });
  await press('Get them again');
  await waitFor(() => {
    expect(screen.queryByText(/^You get no emails when you have not come/)).toBeNull();
  });
  expect(sent.map(({ input }) => input)).toEqual([{ is_wanted: true }]);
});
