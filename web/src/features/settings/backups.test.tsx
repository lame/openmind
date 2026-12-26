// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const boss: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'upkeep.act', studio_id: null }],
};
const backup: Schemas['BackupInfo'] = {
  backup_id: 'bak_1',
  state: 'checked',
  made_at: '2027-01-05T08:00:00Z',
  size_bytes: 12_000_000,
  trial: 'equal',
  tried_at: '2027-01-05T08:01:00Z',
};
const answers = {
  '/api/v1/me': boss,
  '/api/v1/upkeep/backups': { items: [backup], is_failing: false },
  '/api/v1/upkeep/backups/make': {},
  '/api/v1/upkeep/backups/try': {},
  '/api/v1/upkeep/backups/compare': {
    tables: [
      { table: 'people', rows_then: 90, rows_now: 95 },
      { table: 'person_words', rows_then: 180, rows_now: 190 },
    ],
  },
};

it('shows the backups, tests one, and makes one', async () => {
  const sent = open('/settings/backups', answers);
  expect(await screen.findByText('complete · 12 MB')).toBeTruthy();
  expect(screen.getByText(/nothing was missing/)).toBeTruthy();
  await press('Test it');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ backup_id: 'bak_1' });
  });
  await press('Make one now');
  expect(await screen.findByText(/It is being made/)).toBeTruthy();
});

it('shows what a backup holds, in words a person uses', async () => {
  open('/settings/backups', answers);
  await screen.findByText('complete · 12 MB');
  await press('What is in it');
  expect(await screen.findByText('90 then, 95 now')).toBeTruthy();
  expect(screen.queryByText(/180/)).toBeNull();
});

it('says when none was made', async () => {
  const list = { items: [], is_failing: true };
  open('/settings/backups', { ...answers, '/api/v1/upkeep/backups': list });
  expect(await screen.findByText(/There is no backup yet/)).toBeTruthy();
  expect(screen.getByText(/The last try failed/)).toBeTruthy();
});
