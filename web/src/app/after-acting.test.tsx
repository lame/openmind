// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { manager, office } from '../testing/harbour-week.ts';
import { harbour, NEVER, open, press, type } from '../testing/screen.tsx';

afterEach(cleanup);

const company = (name: string, version: number) => ({
  name,
  default_language: 'en',
  brand: {},
  merchants: [],
  version,
});
/** Made anew for each test, because a list is used up. */
const answers = () => ({
  ...office,
  '/api/v1/me': manager,
  '/api/v1/company/change': {},
  '/api/v1/company': [company('One', 1), company('Two', 2)],
});

const save = async (more: Record<string, unknown>) => {
  const sent = open('/settings/company', { ...answers(), ...more });
  await screen.findByDisplayValue('One');
  await type('Name', 'Two');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.path).toBe('/api/v1/company/change');
  });
  return () => screen.getByRole('button', { name: 'Save' });
};
const isBusy = (button: HTMLElement) => button.getAttribute('aria-busy') === 'true';

it('lets no button wait for what is around the page', async () => {
  const button = await save({
    '/api/v1/outages': [{ items: [] }, NEVER],
    '/api/v1/change-sets': [{ items: [] }, NEVER],
  });
  await waitFor(() => {
    expect(isBusy(button())).toBe(false);
  });
});

it('lets a button wait until the page shows what it did', async () => {
  const button = await save({ '/api/v1/company': [company('One', 1), NEVER] });
  await new Promise((done) => setTimeout(done, 200));
  expect(isBusy(button())).toBe(true);
});

it('reads what is around the page again too', async () => {
  const proposed = { items: [{ state: 'open' }] };
  await save({ '/api/v1/change-sets': [{ items: [] }, proposed] });
  expect(await screen.findByRole('link', { name: /1/ })).toBeTruthy();
});

it('leads to the videos before the rest of the menu is known', async () => {
  open('/prices', {
    ...answers(),
    '/api/v1/me': { ...manager, permissions: [{ permission: 'schedule.view', studio_id: null }] },
    '/api/instance': { ...harbour, features: ['videos'] },
    '/api/v1/appointments/options/office': NEVER,
  });
  await press('Ana');
  expect(await screen.findByRole('link', { name: 'Videos' })).toBeTruthy();
});
