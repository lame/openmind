// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const ADD = '/api/v1/webhooks/add';
const REPLACE = '/api/v1/webhooks/secret/replace';
const RESUME = '/api/v1/webhooks/resume';
const REMOVE = '/api/v1/webhooks/remove';
const ADDRESS = 'https://www.example.com/hooks/openmind';
const input = { webhook_target_id: 'whk_1' };
const server: Schemas['WebhookInfo'] = {
  ...input,
  address: ADDRESS,
  kinds: ['order.paid'],
  last_heard_at: '2027-01-05T14:00:00Z',
  both_sign_until: null,
  failing_since: null,
  paused: false,
};

const show = (...items: Schemas['WebhookInfo'][]) =>
  open('/settings/websites', {
    '/api/v1/me': { ...ana, permissions: [{ permission: 'company.edit', studio_id: null }] },
    '/api/v1/studios': { items: [] },
    '/api/v1/sites': { items: [] },
    '/api/v1/webhooks': { items },
    [ADD]: { ...input, secret: 'ows_made' },
    [REPLACE]: { ...input, secret: 'ows_newer' },
    [RESUME]: {},
    [REMOVE]: {},
  });

const sendForm = async () => {
  fireEvent.submit((await screen.findByRole('dialog')).querySelector('form') ?? document.body);
};

it('adds a server, and shows its secret once', async () => {
  const sent = show();
  await press('Tell a server');
  await type('Address on the server', ADDRESS);
  for (const kind of ['Classes and courses', 'Refunds', /^Prices/]) {
    fireEvent.click(await screen.findByLabelText(kind));
  }
  await sendForm();
  expect(await screen.findByText('ows_made')).toBeTruthy();
  expect(screen.getByText(/It is shown only this once/)).toBeTruthy();
  const kinds = ['booking.changed', 'order.paid', 'person.erased'];
  expect(sent.at(-1)).toMatchObject({ path: ADD, input: { address: ADDRESS, kinds } });
});

it('says how it goes, replaces the secret and removes the server', async () => {
  const sent = show(server);
  expect(await screen.findByText(/^It last said yes Jan 5, 2027/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Go on/ })).toBeNull();
  await press(`Make a new secret for ${ADDRESS}`);
  await sendForm();
  expect(await screen.findByText('ows_newer')).toBeTruthy();
  expect(sent.at(-1)).toMatchObject({ path: REPLACE, input });
  await press(`Remove ${ADDRESS}`);
  await sendForm();
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({ path: REMOVE, input });
  });
});

it('goes on with one that was left alone', async () => {
  const failing_since = '2027-01-05T14:00:00Z';
  const failing = { ...server, webhook_target_id: 'whk_2', failing_since };
  const both_sign_until = '2027-01-10T14:00:00Z';
  const sent = show({ ...server, both_sign_until, failing_since, paused: true }, failing);
  expect(await screen.findByText(/^Both secrets work until Jan 10, 2027/)).toBeTruthy();
  expect(screen.getAllByRole('button', { name: /^Make a new secret/ })).toHaveLength(1);
  expect(await screen.findByText(/did not say yes for a day/)).toBeTruthy();
  expect(screen.getByText(/^It has not said yes since Jan 5, 2027/)).toBeTruthy();
  await press(`Go on telling ${ADDRESS}`);
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({ path: RESUME, input });
  });
});
