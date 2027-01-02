import { expect, it } from 'vitest';
import { ana } from '../testing/screen.tsx';
import { type Destination, DESTINATIONS, destinationsFor } from '../parts/destinations.ts';
import type { Me, Permission } from '../parts/me.ts';
import { kept, moved, shownOf, startFor, wholeStart } from '../parts/own-favorites.ts';

type Named = Extract<Me['roles'][number]['role'], { type: 'named' }>['role'];
const ALL = { private: true, courses: true, videos: true, webinars: true };
const working = (roles: readonly Named[], permissions: readonly Permission[]): Me => ({
  ...ana,
  roles: roles.map((role) => ({
    role: { type: 'named', role },
    studio_id: null,
  })),
  permissions: permissions.map((permission) => ({
    permission,
    studio_id: null,
  })),
});
const start = (me: Me) => startFor(me, destinationsFor(me, ALL));
const only = (...keys: readonly string[]): readonly Destination[] =>
  DESTINATIONS.filter(({ key }) => keys.includes(key));

/** As in crates/core/src/role.rs. */
const EVERY = [
  'schedule.view',
  'schedule.edit',
  'offer.edit',
  'people.view',
  'people.edit',
  'people.sensitive',
  'bookings.edit',
  'passes.adjust',
  'sales.create',
  'money.refund',
  'money.view',
  'money.edit',
  'reports.view',
  'marketing.edit',
  'marketing.approve',
  'tasks.edit',
  'tasks.approve',
  'team.view',
  'team.edit',
  'pay.view',
] as const;
const WHOLE = [
  ...EVERY,
  'company.edit',
  'connections.edit',
  'roles.edit',
  'upkeep.act',
  'pay.edit',
] as const;

it.each<[Named, readonly Permission[], readonly string[]]>([
  ['owner', WHOLE, ['today', 'sell', 'clients', 'calendar', 'reports', 'books']],
  ['admin', WHOLE, ['today', 'sell', 'clients', 'calendar', 'reports', 'books']],
  ['manager', EVERY, ['today', 'calendar', 'clients', 'sell', 'substitutes', 'hours']],
  [
    'front_desk',
    ['schedule.view', 'people.view', 'people.edit', 'bookings.edit', 'sales.create', 'tasks.edit'],
    ['today', 'sell', 'add-client', 'clients', 'private-sessions', 'cash-drawer'],
  ],
  [
    'instructor',
    ['schedule.view', 'tasks.edit'],
    ['today', 'calendar', 'substitutes', 'add-hours', 'staff-pay', 'tasks'],
  ],
  [
    'bookkeeper',
    [
      'tasks.edit',
      'money.view',
      'money.edit',
      'money.refund',
      'reports.view',
      'team.view',
      'pay.view',
      'pay.edit',
    ],
    ['books', 'sales', 'staff-pay', 'hours', 'reports', 'cash-drawer'],
  ],
  [
    'marketer',
    ['schedule.view', 'marketing.edit', 'tasks.edit'],
    [
      'marketing-posts',
      'add-post',
      'marketing-emails',
      'marketing-media',
      'marketing-plans',
      'tasks',
    ],
  ],
])('begins with six of what the %s does most', (role, permissions, keys) => {
  expect(start(working([role], permissions))).toEqual(keys);
});

it('remembers what the role begins with and someone may not use now', () => {
  const me = working(['manager'], ['schedule.view', 'people.view']);
  const may = destinationsFor(me, ALL);
  expect(startFor(me, may)).not.toContain('sell');
  const all = wholeStart(me, may);
  expect(all).toContain('sell');
  expect(shownOf(all, may).map(({ key }) => key)).toEqual(startFor(me, may));
});

it('begins with something of each role that someone has', () => {
  const both = working(
    ['instructor', 'marketer'],
    ['schedule.view', 'marketing.edit', 'tasks.edit'],
  );
  expect(start(both).slice(0, 4)).toEqual(['today', 'marketing-posts', 'calendar', 'add-post']);
});

it('leaves out of the start what someone may not do, and fills it for roles of its own', () => {
  expect(start(working(['front_desk'], ['people.view']))).toEqual(['clients']);
  expect(start(working([], ['tasks.edit', 'people.view']))).toEqual(['clients', 'tasks', 'hours']);
});

it('never shows a favorite that someone may not use, or that is gone', () => {
  const shown = shownOf(['books', 'today', 'no-such-page'], only('today', 'sell'));
  expect(shown.map(({ key }) => key)).toEqual(['today']);
});

it('moves one up or down, and no further than the ends', () => {
  const keys = ['a', 'b', 'c'];
  expect(moved(keys, 'c', -1)).toEqual(['a', 'c', 'b']);
  expect(moved(keys, 'a', 1)).toEqual(['b', 'a', 'c']);
  expect(moved(keys, 'a', -1)).toEqual(keys);
  expect(moved(keys, 'c', 1)).toEqual(keys);
  expect(moved(keys, 'd', 1)).toEqual(keys);
});

it('keeps what someone could not see while they changed the rest, where it stood', () => {
  const before = ['books', 'today', 'reports', 'sell'];
  expect(kept(before, ['today', 'sell'], ['sell', 'today'])).toEqual([
    'books',
    'sell',
    'today',
    'reports',
  ]);
  expect(kept(before, ['today', 'sell'], ['sell'])).toEqual(['books', 'reports', 'sell']);
  expect(kept(before, ['today', 'sell'], [])).toEqual(['books', 'reports']);
});
