import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { client } from '../i18n/client.ts';
import { staff } from '../i18n/staff.ts';
import { ana } from '../testing/screen.tsx';
import {
  DESTINATIONS,
  menuFor,
  pageAt,
  startOf,
  destinationsFor,
  isForStaff,
  loadsAnew,
  under,
} from '../parts/destinations.ts';
import type { Me, Permission } from '../parts/me.ts';

const holding = (...permissions: Permission[]): Me => ({
  ...ana,
  permissions: permissions.map((permission) => ({ permission, studio_id: null })),
});
const keysFor = (...all: Parameters<typeof destinationsFor>) =>
  destinationsFor(...all).map(({ key }) => key);
const NOTHING = { private: false, courses: false, videos: false, webinars: false };

it('has keys that the server can keep, each once', () => {
  const keys = DESTINATIONS.map(({ key }) => key);
  expect(new Set(keys).size).toBe(keys.length);
  expect(keys.filter((key) => !/^[a-z\d]+(-[a-z\d]+)*$/.test(key) || key.length > 60)).toEqual([]);
});

it('names every page in both languages, and those for everyone without the texts of the staff', () => {
  for (const language of ['en', 'es'] as const) {
    const all = { ...client(language), ...staff(language) };
    expect(DESTINATIONS.filter(({ name }) => name(all) === '')).toEqual([]);
  }
  // As in the browser of a client, where the other texts never come.
  const onlyTheirs = { ...client('en'), ...staff('en') };
  for (const page of Object.keys(staff('en'))) {
    Object.defineProperty(onlyTheirs, page, {
      get: () => {
        throw new Error(`${page} is only for the staff`);
      },
    });
  }
  const mine = DESTINATIONS.filter(({ group }) => group === 'mine');
  expect(mine.map(({ name }) => name(onlyTheirs))).toContain('Prices');
});

it('leads a visitor only to what is for everyone', () => {
  expect(keysFor(null, { ...NOTHING, videos: true, webinars: true })).toEqual([
    'prices',
    'videos',
    'webinars',
  ]);
});

it('has the menu of each kind of work in its order', () => {
  const all = { private: true, courses: true, videos: true, webinars: true };
  const menuOf = (...permissions: Permission[]) =>
    menuFor(holding(...permissions), all)
      .filter(({ group }) => group !== 'home')
      .flatMap(({ pages }) => pages.map(({ key }) => key));
  expect(menuOf('schedule.view', 'people.view', 'sales.create')).toEqual([
    'today',
    'private-sessions',
    'sell',
    'calendar',
    'substitutes',
    'courses',
    'clients',
    'sales',
  ]);
  expect(menuOf('schedule.view', 'tasks.edit')).toEqual([
    'today',
    'private-sessions',
    'calendar',
    'substitutes',
    'courses',
    'tasks',
    'hours',
    'staff-pay',
  ]);
  expect(menuOf('marketing.edit', 'reports.view')).toEqual(['reports', 'marketing']);
  expect(menuOf('money.view', 'pay.view', 'schedule.edit', 'offer.edit')).toEqual([
    'online',
    'sales',
    'books',
    'staff-pay',
    'settings',
  ]);
});

it('shows a few groups, each only with something in it', () => {
  const groupsOf = (...permissions: Permission[]) =>
    menuFor(holding(...permissions), NOTHING).map(({ group }) => group);
  expect(groupsOf('schedule.view', 'bookings.edit', 'people.view', 'sales.create')).toEqual([
    'home',
    'desk',
    'schedule',
    'clients',
    'money',
  ]);
  expect(groupsOf('marketing.edit')).toEqual(['home', 'marketing']);
  expect(menuFor(holding(), NOTHING)).toEqual([]);
  expect(menuFor(null, NOTHING)).toEqual([]);
});

it('knows which page an address belongs to', () => {
  expect(pageAt('/clients/per_1')?.key).toBe('clients');
  expect(pageAt('/videos/manage')?.key).toBe('videos-manage');
  expect(pageAt('/nowhere')).toBeUndefined();
});

it('begins at the desk for who works there, and at home for who leads', () => {
  expect(startOf(holding('schedule.view', 'bookings.edit'))).toBe('/today');
  expect(startOf(holding('schedule.view', 'reports.view'))).toBe('/home');
  expect(startOf(holding('tasks.edit'))).toBe('/home');
  expect(startOf(holding())).toBe('/');
  expect(startOf(null)).toBe('/');
});

it('leads to what a studio has only once that is known', () => {
  const desk = holding('schedule.view');
  expect(keysFor(desk, undefined)).not.toContain('courses');
  expect(keysFor(desk, NOTHING)).not.toContain('private-sessions');
  const all = keysFor(desk, { ...NOTHING, courses: true, private: true });
  expect(all).toEqual(expect.arrayContaining(['courses', 'private-sessions']));
});

it('shows the move to another place only to an owner', () => {
  const office = holding('company.edit');
  const role = { role: { type: 'named', role: 'owner' }, studio_id: null } as const;
  expect(under('settings', office).map(({ key }) => key)).not.toContain('settings-moving');
  const owner = { ...office, roles: [role] };
  expect(under('settings', owner).map(({ key }) => key)).toContain('settings-moving');
});

it('knows the pages of the staff, with all that is under them', () => {
  expect(['/today', '/clients/per_1', '/videos/manage', '/sales/ord_1'].every(isForStaff)).toBe(
    true,
  );
  expect(['/', '/videos', '/prices', '/privately', '/account'].some(isForStaff)).toBe(false);
});

it('loads each page anew that has rules of its own', () => {
  const lines = readFileSync('web/public/_headers', 'utf8').split('\n');
  const own = lines.filter(
    (line, at) =>
      line.startsWith('/') &&
      lines
        .slice(at + 1, lines.findIndex((next, place) => place > at && next.startsWith('/')) >>> 0)
        .some((rule) => rule.includes('frame-src')),
  );
  // The live room is no page of this app.
  const ofApp = own.filter((path) => path !== '/live');
  expect(ofApp).toEqual(expect.arrayContaining(['/pay/*', '/videos', '/videos/*']));
  expect(ofApp.filter((path) => !loadsAnew(path.replace('*', 'x')))).toEqual([]);
  expect(loadsAnew('/videos?video=1')).toBe(true);
  expect(loadsAnew('/today')).toBe(false);
});
