// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, open } from '../../testing/screen.tsx';

afterEach(cleanup);

const well: Schemas['Health'] = {
  troubles: [],
  backup_at: '2027-01-05T08:00:00Z',
  work: [],
  sending_waits: 0,
  sending_late_minutes: 0,
  sending_failed: 0,
  database_bytes: 48_000_000,
  database_percent: 0,
};
const show = (health: Schemas['Health']) =>
  open('/settings/health', {
    '/api/v1/me': { ...ana, permissions: [{ permission: 'upkeep.act', studio_id: null }] },
    '/api/v1/upkeep/health': health,
  });

it('says that nothing needs anybody', async () => {
  show(well);
  expect(await screen.findByText(/All is well/)).toBeTruthy();
  expect(screen.getByText('48 MB, 0% full')).toBeTruthy();
  expect(screen.queryByRole('alert')).toBeNull();
  expect(screen.queryByText(/another company/)).toBeNull();
});

it('says what is wrong, what to do, and which work it is', async () => {
  show({
    ...well,
    troubles: ['backup_old', 'work_fails'],
    backup_at: null,
    work: [{ name: 'back_up', late_minutes: 20, faults_in_a_row: 3 }],
  });
  const alerts = await screen.findAllByRole('alert');
  expect(alerts.map((alert) => alert.textContent)).toEqual([
    expect.stringContaining('make one now'),
    expect.stringContaining('keeps failing'),
  ]);
  expect(screen.getByText('none yet')).toBeTruthy();
  expect(screen.getByText('back_up')).toBeTruthy();
  expect(screen.getByText('failed the last 3 times')).toBeTruthy();
  expect(screen.queryByText(/All is well/)).toBeNull();
});

it('says when a change last reached the other company', async () => {
  show({ ...well, ledger_at: '2027-01-05T14:03:00Z', troubles: ['ledger_late'] });
  expect((await screen.findByRole('alert')).textContent).toContain('Nothing is lost');
  expect(screen.getByText('Copy with another company, newest part')).toBeTruthy();
});
