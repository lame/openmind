// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Me, Permission } from '../parts/me.ts';
import { office } from '../testing/harbour-week.ts';
import { ana, open } from '../testing/screen.tsx';

afterEach(() => {
  vi.restoreAllMocks();
  cleanup();
});

const working = (...permissions: Permission[]): Me => ({
  ...ana,
  roles: [{ role: { type: 'named', role: 'manager' }, studio_id: null }],
  permissions: permissions.map((permission) => ({ permission, studio_id: null })),
});
const manager = working(
  'bookings.edit',
  'schedule.view',
  'sales.create',
  'money.view',
  'people.view',
  'tasks.edit',
  'reports.view',
  'marketing.edit',
  'company.edit',
  'offer.edit',
);
const answers = { ...office, '/api/v1/me': manager, '/api/v1/me/favorites': { keys: [] } };
const textsOf = (links: readonly HTMLElement[]) => links.map((one) => one.textContent);
const line = async () => within(await screen.findByRole('navigation', { name: 'Main menu' }));
/** What stands behind a button. */
const listOf = (button: HTMLElement) => {
  if (button.hasAttribute('popovertarget')) {
    fireEvent.click(button);
  }
  const list = document.getElementById(
    button.getAttribute('popovertarget') ?? button.getAttribute('aria-controls') ?? '',
  );
  if (list === null) {
    throw new Error('Nothing is behind it.');
  }
  return list;
};
const onSmallScreen = () => {
  const real = window.matchMedia.bind(window);
  vi.spyOn(window, 'matchMedia').mockImplementation((query) => {
    const list = real(query);
    if (query.startsWith('not all')) {
      vi.spyOn(list, 'matches', 'get').mockReturnValue(true);
    }
    return list;
  });
};

it('has the pages of a group behind the arrow beside its name', async () => {
  open('/home', answers);
  const menu = await line();
  expect(menu.getByRole('link', { name: 'Money' }).getAttribute('href')).toBe('/sales');
  const money = listOf(menu.getByRole('button', { name: 'Money: pages' }));
  expect(textsOf(within(money).getAllByRole('link'))).toEqual(['Sales', 'Books', 'Reports']);
  expect(menu.queryByRole('button', { name: 'Clients: pages' }), 'one page only').toBeNull();
  expect(menu.queryByRole('button', { name: 'More' })).toBeNull();
});

it('has the parts of the settings in the groups of their first page', async () => {
  open('/settings/studios', answers);
  const menu = await line();
  const settings = within(listOf(menu.getByRole('button', { name: 'Settings: pages' })));
  const business = settings.getByRole('button', { name: 'Your business' });
  expect(business.getAttribute('aria-expanded'), 'the open page is in it').toBe('true');
  const offer = settings.getByRole('button', { name: 'Classes and prices' });
  expect(offer.getAttribute('aria-expanded')).toBe('false');
  expect(listOf(offer).hidden).toBe(true);
  fireEvent.click(offer);
  expect(offer.getAttribute('aria-expanded')).toBe('true');
  expect(listOf(offer).hidden).toBe(false);
});

it('has all that folds down behind one button on a small screen', async () => {
  onSmallScreen();
  open('/sales', answers);
  const menu = await line();
  const more = menu.getByRole('button', { name: 'More' });
  const inLine = menu.getAllByRole('link');
  expect(textsOf(inLine)).toEqual(['Home', 'Desk', 'Schedule', 'Clients']);
  const behind = within(listOf(more));
  const money = behind.getByRole('button', { name: 'Money: pages' });
  expect(money.getAttribute('aria-expanded'), 'the open group').toBe('true');
  const schedule = behind.getByRole('button', { name: 'Schedule: pages' });
  expect(schedule.getAttribute('aria-expanded')).toBe('false');
  expect(behind.queryByRole('link', { name: 'Clients' }), 'it stands in the line').toBeNull();
});

it('leads from one page of the desk to another in the line of the title', async () => {
  open('/today', answers);
  const beside = within(await screen.findByRole('navigation', { name: 'Desk' }));
  expect(beside.getByRole('link', { name: 'Today' }).getAttribute('aria-current')).toBe('page');
  fireEvent.click(beside.getByRole('link', { name: 'Sell' }));
  expect(await screen.findByRole('heading', { level: 1, name: 'Sell' })).toBeTruthy();
});
