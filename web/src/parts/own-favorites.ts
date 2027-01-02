import { type Destination, DESTINATIONS } from './destinations.ts';
import type { Me } from './me.ts';

type Key = Destination['key'];
type NamedRole = Extract<Me['roles'][number]['role'], { type: 'named' }>['role'];

/** More the server does not keep. */
export const MOST = 24;
/** So many begin on the page. They fit on the first screen of a phone. */
const FIRST = 6;

const OFFICE: readonly Key[] = ['today', 'sell', 'clients', 'calendar', 'reports', 'books'];

/** What each role begins with, until someone chooses for themselves. */
const START: Readonly<Record<NamedRole, readonly Key[]>> = {
  owner: OFFICE,
  admin: OFFICE,
  manager: ['today', 'calendar', 'clients', 'sell', 'substitutes', 'hours'],
  front_desk: ['today', 'sell', 'add-client', 'clients', 'private-sessions', 'cash-drawer'],
  instructor: ['today', 'calendar', 'substitutes', 'add-hours', 'staff-pay', 'tasks'],
  bookkeeper: ['books', 'sales', 'staff-pay', 'hours', 'reports', 'cash-drawer'],
  marketer: [
    'marketing-posts',
    'add-post',
    'marketing-emails',
    'marketing-media',
    'marketing-plans',
    'tasks',
  ],
};

/** For roles that a studio made itself, and where a role's own are too few. */
const USUAL: readonly Key[] = [
  'today',
  'sell',
  'clients',
  'calendar',
  'private-sessions',
  'marketing-posts',
  'tasks',
  'books',
  'reports',
  'hours',
  'settings',
];

/** The first of each list, then the second of each, so that no role of someone comes short. */
const inTurn = (lists: readonly (readonly Key[])[]): Key[] =>
  Array.from({ length: FIRST }, (_, at) => lists.flatMap((list) => list.slice(at, at + 1))).flat();

const ofRoles = (me: Me): Key[] =>
  inTurn(me.roles.flatMap(({ role }) => (role.type === 'named' ? [START[role.role]] : [])));

/** What someone sees who has chosen nothing, of what they may use. */
export function startFor(me: Me, may: readonly Destination[]): string[] {
  const all = new Set([...ofRoles(me), ...USUAL]);
  return [...all].filter((key) => may.some((one) => one.key === key)).slice(0, FIRST);
}

/** With what the roles also begin with and can't be used now, so that a first change keeps it. */
export function wholeStart(me: Me, may: readonly Destination[]): string[] {
  const shown = startFor(me, may);
  const isHidden = (key: Key) => !may.some((one) => one.key === key);
  const all = new Set<string>([
    ...ofRoles(me).filter((key) => shown.includes(key) || isHidden(key)),
    ...shown,
  ]);
  return [...all];
}

/** Those of them that the reader may use now, in their order. */
export const shownOf = (
  keys: readonly string[],
  may: readonly Destination[],
): readonly Destination[] => keys.flatMap((key) => may.filter((one) => one.key === key));

/** With one of them a place further up or down. */
export function moved(keys: readonly string[], key: string, by: -1 | 1): string[] {
  const at = keys.indexOf(key);
  const to = at + by;
  if (at === -1 || to < 0 || to >= keys.length) {
    return [...keys];
  }
  const rest = keys.filter((one) => one !== key);
  return rest.toSpliced(to, 0, key);
}

/**
 * What is kept after someone changed what they see. What they can't see now stays, each after what it
 * stood behind: a desk that is open only with a number shows less, and a studio may turn something
 * off for a while.
 */
export function kept(
  before: readonly string[],
  seen: readonly string[],
  chosen: readonly string[],
): string[] {
  const all = [...chosen];
  before.forEach((key, at) => {
    if (seen.includes(key) || all.includes(key)) {
      return;
    }
    const behind = before.slice(0, at).findLast((one) => all.includes(one));
    all.splice(behind === undefined ? 0 : all.indexOf(behind) + 1, 0, key);
  });
  return all;
}

/** Of a detail, the page that leads to it. Its name alone would say too little. */
export const pageOf = ({ kind, under }: Destination): Destination | undefined =>
  kind === 'action' ? undefined : DESTINATIONS.find(({ key }) => key === under);
