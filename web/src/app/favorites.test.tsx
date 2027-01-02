// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Me, Permission } from '../parts/me.ts';
import { office } from '../testing/harbour-week.ts';
import { ana, open, press, refused } from '../testing/screen.tsx';

afterEach(cleanup);

const working = (...permissions: Permission[]): Me => ({
  ...ana,
  roles: [{ role: { type: 'named', role: 'front_desk' }, studio_id: null }],
  permissions: permissions.map((permission) => ({
    permission,
    studio_id: null,
  })),
});
const desk = working('schedule.view', 'sales.create', 'people.view', 'tasks.edit');
const MINE = '/api/v1/me/favorites';
const answers = {
  ...office,
  '/api/v1/me': desk,
  [MINE]: { keys: ['sell', 'add-task'] },
  [`${MINE}/set`]: {},
};
const tiles = async () => {
  const part = await screen.findByRole('region', { name: 'Favorites' });
  return within(part)
    .queryAllByRole('link')
    .map((one) => [one.textContent, one.getAttribute('href')]);
};
const inDialog = () => within(screen.getByRole('dialog'));
const sentKeys = (sent: ReturnType<typeof open>) =>
  sent.filter(({ path }) => path === `${MINE}/set`).map(({ input }) => input);

it('shows what someone chose, and leads right into a form', async () => {
  open('/home', answers);
  expect(await tiles()).toEqual([
    ['Sell', '/sell'],
    ['Add a task', '/board?do=add'],
  ]);
});

it('shows the start of the role to whoever chose nothing', async () => {
  open('/home', { ...answers, [MINE]: { keys: null } });
  expect((await tiles()).map(([, to]) => to)).toEqual([
    '/today',
    '/sell',
    '/clients',
    '/cash',
    '/calendar',
    '/board',
  ]);
});

it('adds, moves and takes away, and keeps nothing before it is saved', async () => {
  const sent = open('/home', answers);
  await press('Change favorites');
  await press('Add: Clients');
  await press('Up: Clients');
  expect(inDialog().getByRole('status').textContent).toBe('Clients is now 2 of 3.');
  await press('Remove: Sell');
  expect(sentKeys(sent)).toEqual([]);
  await press('Save');
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  expect(sentKeys(sent)).toEqual([{ keys: ['clients', 'add-task'] }]);
});

it('keeps the focus on the button that moved its line', async () => {
  open('/home', answers);
  await press('Change favorites');
  const down = await screen.findByRole('button', { name: 'Down: Sell' });
  down.focus();
  fireEvent.click(down);
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Down: Sell' }));
});

it('goes back to the start of the role once that is saved', async () => {
  const sent = open('/home', answers);
  await press('Change favorites');
  await press('Back to the usual choice for my role');
  expect(inDialog().getByRole('button', { name: 'Remove: Today' })).toBeTruthy();
  expect(sentKeys(sent)).toEqual([]);
  await press('Save');
  await waitFor(() => {
    expect(sentKeys(sent)).toEqual([{ keys: null }]);
  });
});

it('keeps what someone chose from the start of the role, with what is hidden now', async () => {
  // At a desk that is open only with a number, or while the studio has no private sessions.
  const sent = open('/home', { ...answers, [MINE]: { keys: null } });
  await press('Change favorites');
  const back = await screen.findByRole('button', { name: /^Back to/ });
  expect(back.getAttribute('aria-disabled')).toBe('true');
  await press('Remove: Today');
  await press('Save');
  await waitFor(() => {
    expect(sentKeys(sent)).toEqual([
      {
        keys: [
          'sell',
          'add-client',
          'clients',
          'private-sessions',
          'cash-drawer',
          'calendar',
          'tasks',
        ],
      },
    ]);
  });
});

it('asks before it loses a choice that is not saved', async () => {
  open('/home', answers);
  await press('Change favorites');
  await press('Remove: Sell');
  fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }));
  expect(await inDialog().findByRole('alert')).toBeTruthy();
  await press('Close without saving');
  expect(screen.queryByRole('dialog')).toBeNull();
  await press('Change favorites');
  fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }));
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('does not lose what the reader may not use now', async () => {
  const sent = open('/home', {
    ...answers,
    [MINE]: { keys: ['books', 'sell', 'add-task'] },
  });
  expect((await tiles()).map(([name]) => name)).toEqual(['Sell', 'Add a task']);
  await press('Change favorites');
  expect(inDialog().queryByText('Books')).toBeNull();
  await press('Down: Sell');
  await press('Save');
  await waitFor(() => {
    expect(sentKeys(sent)).toEqual([{ keys: ['books', 'add-task', 'sell'] }]);
  });
});

it('says why it was not saved, and keeps the choice on the screen', async () => {
  open('/home', {
    ...answers,
    [`${MINE}/set`]: refused('too_many_requests', [], { minutes: 1 }),
  });
  await press('Change favorites');
  await press('Remove: Sell');
  await press('Save');
  expect(await inDialog().findByRole('alert')).toBeTruthy();
  expect(inDialog().queryByRole('button', { name: 'Up: Sell' })).toBeNull();
});

it('asks for no favorites where nobody works', async () => {
  open('/', { ...answers, '/api/v1/me': ana });
  await screen.findByRole('heading', { level: 1 });
  await screen.findByRole('link', { name: 'Your bookings' });
  expect(screen.queryByText('Favorites')).toBeNull();
});
