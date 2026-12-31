// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { alertText, ana, open, press, pressLast, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const owner: Schemas['Me'] = {
  ...ana,
  roles: [{ role: { type: 'named', role: 'owner' } }],
  permissions: [{ permission: 'company.edit', studio_id: null }],
};

const state = (more: Partial<Schemas['MoveState']> = {}): Schemas['MoveState'] => ({
  state: 'open',
  made_by: 'per_1',
  made_at: '2027-01-05T12:00:00Z',
  email_to: 'owner@example.com',
  email_from: 'hello@example.com',
  locale: 'en',
  taken_by: null,
  taken_at: null,
  ends_at: '2027-01-12T12:00:00Z',
  release: null,
  migrations: 1,
  root_key_name: 'root',
  stop: null,
  newest_backup: null,
  is_backing_up: false,
  passkey_only_people: [],
  heard_live: false,
  settings_at_cloudflare: [],
  ...more,
});

it('makes a ticket, shows it once, copies it and keeps it when the state is read again', async () => {
  const ticket = 'openmind-move-1.made-up-secret.https://studio.example';
  const made = { ticket, ends_at: '2027-01-12T12:00:00Z' };
  const copied: string[] = [];
  open(
    '/settings/moving',
    {
      '/api/v1/me': owner,
      '/api/v1/moves': [refused('not_found'), state()],
      '/api/v1/moves/ticket': made,
    },
    {
      copy: (text) => {
        copied.push(text);
        return Promise.resolve(true);
      },
    },
  );
  expect(await screen.findByText(/opens everything/)).toBeTruthy();
  expect(screen.getByRole('alert').textContent).toMatch(/never by email or chat/);
  await press('Make a ticket');
  expect(await screen.findByText(ticket)).toBeTruthy();
  expect(screen.getByText(/not shown again/)).toBeTruthy();
  expect(screen.getByText(/It works until/)).toBeTruthy();
  expect(screen.getByText(/openmind-host move-in/)).toBeTruthy();
  await press('Copy the ticket');
  await waitFor(() => {
    expect(copied).toEqual([ticket]);
  });
  expect(await screen.findByText(/A ticket waits since/)).toBeTruthy();
  expect(screen.getByText(ticket)).toBeTruthy();
  cleanup();
  open('/settings/moving', { '/api/v1/me': owner, '/api/v1/moves': state() });
  expect(await screen.findByText(/A ticket waits since/)).toBeTruthy();
  expect(screen.queryByText(ticket)).toBeNull();
});

it('names who took the ticket, warns, and ends the move after a question', async () => {
  const sent = open('/settings/moving', {
    '/api/v1/me': owner,
    '/api/v1/moves': state({
      state: 'taken',
      taken_by: 'https://new.example',
      taken_at: '2027-01-06T09:00:00Z',
    }),
    '/api/v1/moves/end': {},
  });
  expect(await screen.findByText(/https:\/\/new\.example took the ticket at/)).toBeTruthy();
  expect(await alertText()).toContain('whoever has the ticket also has the root secret');
  expect(screen.queryByRole('link', { name: 'https://new.example' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Make a new ticket' })).toBeNull();
  expect(sent).toEqual([]);
  await press('End the move');
  expect(await screen.findByText(/cannot be undone/)).toBeTruthy();
  expect(sent).toEqual([]);
  await pressLast('End the move');
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({ path: '/api/v1/moves/end', input: {} });
  });
});

it('names people with only a passkey and settings that stay behind, and hides both when empty', async () => {
  open('/settings/moving', {
    '/api/v1/me': owner,
    '/api/v1/moves': state({
      passkey_only_people: ['Bo Lee', 'Cy Moss'],
      settings_at_cloudflare: ['EMAIL_FROM', 'RESEND_KEY'],
    }),
  });
  expect(await screen.findByText('Bo Lee')).toBeTruthy();
  expect(screen.getByText('Cy Moss')).toBeTruthy();
  expect(screen.getByText('EMAIL_FROM')).toBeTruthy();
  expect(screen.getByText('RESEND_KEY')).toBeTruthy();
  expect(screen.getByText(/only with a passkey/)).toBeTruthy();
  expect(screen.getByText(/set at Cloudflare/)).toBeTruthy();
  cleanup();
  open('/settings/moving', { '/api/v1/me': owner, '/api/v1/moves': state() });
  expect(await screen.findByText(/A ticket waits since/)).toBeTruthy();
  expect(screen.queryByText('Bo Lee')).toBeNull();
  expect(screen.queryByText('EMAIL_FROM')).toBeNull();
  expect(screen.queryByText(/only with a passkey/)).toBeNull();
  expect(screen.queryByText(/set at Cloudflare/)).toBeNull();
});

it('shows the link to an owner and not to a manager with company.edit', async () => {
  open('/settings/moving', { '/api/v1/me': owner, '/api/v1/moves': refused('not_found') });
  expect(await screen.findByRole('link', { name: 'Move to another host' })).toBeTruthy();
  cleanup();
  const manager: Schemas['Me'] = {
    ...ana,
    permissions: [{ permission: 'company.edit', studio_id: null }],
  };
  open('/settings/moving', { '/api/v1/me': manager, '/api/v1/moves': refused('not_found') });
  expect(await screen.findByText(/opens everything/)).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Move to another host' })).toBeNull();
});
