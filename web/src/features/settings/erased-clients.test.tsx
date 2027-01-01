// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, open } from '../../testing/screen.tsx';

afterEach(cleanup);

const owner: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'company.edit', studio_id: null }],
};

const page = (items: Schemas['ErasureInfo'][]) =>
  open('/settings/clients', {
    '/api/v1/me': owner,
    '/api/v1/tags': { items: [] },
    '/api/v1/client-levels': { items: [] },
    '/api/v1/erasures': { items },
  });

const erased = (open_at: string[], is_kept: boolean): Schemas['ErasureInfo'] => ({
  person_id: 'per_5',
  // Still the 5th in New York.
  erased_at: '2027-01-06T02:00:00Z',
  open_at,
  is_kept,
});

it('names the services that still hold someone, and says it tries again', async () => {
  page([erased(['files', 'stripe', 'mailchimp', 'twilio', 'old_service'], true)]);
  expect(await screen.findByText('January 5, 2027')).toBeTruthy();
  expect(
    screen.getByText(
      'Still to be deleted at: stored files, Stripe, Mailchimp, Twilio, old_service.',
    ),
  ).toBeTruthy();
  expect(
    screen.getByText('It is tried again each day. Check that the service is connected.'),
  ).toBeTruthy();
  expect(screen.queryByText('Not yet noted beside the backups.')).toBeNull();
});

it('says when the backups do not note the erasing yet', async () => {
  page([erased([], false)]);
  expect(await screen.findByText('January 5, 2027')).toBeTruthy();
  expect(screen.getByText('Not yet noted beside the backups.')).toBeTruthy();
  expect(screen.queryByText(/Still to be deleted at/)).toBeNull();
});

it('says when nobody was deleted', async () => {
  page([]);
  expect(await screen.findByText('No client has been deleted yet.')).toBeTruthy();
});
