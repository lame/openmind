import type { Messages } from '../i18n/messages.ts';
import type { Does } from './asked.ts';
import { can, canFor, isDeskOnly, type Me, type Permission } from './me.ts';
import { SEES_SALES } from './rights.ts';

/** What it is about. One field, so that a page can move to another group by itself. */
export type Group =
  | 'home'
  | 'desk'
  | 'schedule'
  | 'clients'
  | 'money'
  | 'marketing'
  | 'team'
  | 'settings'
  /** For everyone. Its names are among the texts that clients load too. */
  | 'mine';

/**
 * What a studio uses. Nobody is led to a page about something that it does not have. Each is
 * undefined until it is known, and none waits for another.
 */
export interface Has {
  readonly private: boolean | undefined;
  readonly courses: boolean | undefined;
  readonly videos: boolean | undefined;
  readonly webinars: boolean | undefined;
}

/** The headed groups on the first page of the settings and of marketing, each in its order. */
export const BUCKETS = {
  settings: ['business', 'offer', 'paying', 'data', 'technical'],
  marketing: ['plan', 'send', 'offers', 'trying'],
} as const;
/** A page that is a list of its parts. */
export type Hub = keyof typeof BUCKETS;
export type Bucket = (typeof BUCKETS)[Hub][number];
interface InBucket {
  readonly bucket: Bucket;
}

type Who = Me | null | undefined;
/** Whether someone may go there. */
type May = (me: Who, has: Has | undefined) => boolean;

interface Facts {
  /**
   * Kept on the server for the favorites of a person, so it never changes, also when the page moves:
   * small letters, digits and single hyphens, at most 60.
   */
  readonly key: string;
  readonly kind: 'page' | 'action';
  readonly group: Group;
  readonly to: string;
  /** What the address says more, such as what the page opens at once. */
  readonly search?: { readonly do: Does; readonly view?: 'card' };
  readonly name: (messages: Messages) => string;
  /** It only decides what to show. The server asks again. */
  readonly may: May;
  /** The key of the page that leads there, for one that is a detail of another. */
  readonly under?: string;
  /** It has rules of its own about what it may load, and they count from when the page is loaded. */
  readonly isAnew?: boolean;
}

const needs =
  (...any: readonly Permission[]): May =>
  (me) =>
    any.some((one) => can(me, one));
/** Not only in one studio. */
const needsEverywhere =
  (permission: Permission): May =>
  (me) =>
    canFor(me, permission, null);
const everyone: May = () => true;
/** What is their own. At the desk, with a PIN alone, it stays closed. */
const isOwn: May = (me) => me != null && !isDeskOnly(me);

const isOwner = (me: Who): boolean =>
  me?.roles.some(
    ({ role, studio_id }) => studio_id == null && role.type === 'named' && role.role === 'owner',
  ) ?? false;

const SETTINGS = [
  {
    key: 'settings-start',
    bucket: 'business',
    to: '/settings/start',
    name: ({ settingsPage }) => settingsPage.start,
    may: needsEverywhere('company.edit'),
  },
  {
    key: 'settings-company',
    bucket: 'business',
    to: '/settings/company',
    name: ({ settingsPage }) => settingsPage.company,
    may: needs('company.edit'),
  },
  {
    key: 'settings-studios',
    bucket: 'business',
    to: '/settings/studios',
    name: ({ settingsPage }) => settingsPage.studios,
    may: needs('offer.edit'),
  },
  {
    key: 'settings-websites',
    bucket: 'business',
    to: '/settings/websites',
    name: ({ settingsPage }) => settingsPage.websites,
    may: needs('company.edit'),
  },
  {
    key: 'settings-offer',
    bucket: 'offer',
    to: '/settings/offer',
    name: ({ settingsPage }) => settingsPage.offer,
    may: needs('offer.edit'),
  },
  {
    key: 'settings-private',
    bucket: 'offer',
    to: '/settings/private',
    name: ({ settingsPage }) => settingsPage.private,
    may: needs('offer.edit'),
  },
  {
    key: 'settings-rules',
    bucket: 'offer',
    to: '/settings/rules',
    name: ({ settingsPage }) => settingsPage.rules,
    may: needs('offer.edit'),
  },
  {
    key: 'settings-check-in',
    bucket: 'offer',
    to: '/settings/check-in',
    name: ({ ownCheckInPage }) => ownCheckInPage.title,
    may: needs('offer.edit'),
  },
  {
    key: 'settings-forms',
    bucket: 'offer',
    to: '/settings/forms',
    name: ({ settingsPage }) => settingsPage.forms,
    may: needs('offer.edit'),
  },
  {
    key: 'settings-products',
    bucket: 'offer',
    to: '/settings/products',
    name: ({ settingsPage }) => settingsPage.products,
    may: needs('offer.edit', 'money.edit'),
  },
  {
    key: 'settings-payments',
    bucket: 'paying',
    to: '/settings/payments',
    name: ({ settingsPage }) => settingsPage.payments,
    may: needs('connections.edit'),
  },
  {
    key: 'settings-connections',
    bucket: 'paying',
    to: '/settings/connections',
    name: ({ settingsPage }) => settingsPage.connections,
    may: needs('connections.edit'),
  },
  {
    key: 'settings-texts',
    bucket: 'paying',
    to: '/settings/texts',
    name: ({ settingsPage }) => settingsPage.texts,
    may: needs('connections.edit'),
  },
  {
    key: 'settings-import',
    bucket: 'data',
    to: '/settings/import',
    name: ({ settingsPage }) => settingsPage.imports,
    may: needs('company.edit'),
  },
  {
    key: 'settings-export',
    bucket: 'data',
    to: '/settings/export',
    name: ({ settingsPage }) => settingsPage.exports,
    may: needs('company.edit'),
  },
  {
    key: 'settings-backups',
    bucket: 'data',
    to: '/settings/backups',
    name: ({ settingsPage }) => settingsPage.backups,
    may: needs('upkeep.act'),
  },
  {
    key: 'settings-sign-in',
    bucket: 'technical',
    to: '/settings/sign-in',
    name: ({ settingsPage }) => settingsPage.signingIn,
    may: needs('company.edit'),
  },
  {
    key: 'settings-desks',
    bucket: 'technical',
    to: '/settings/desks',
    name: ({ settingsPage }) => settingsPage.desks,
    may: needs('team.edit'),
  },
  {
    key: 'settings-programs',
    bucket: 'technical',
    to: '/settings/programs',
    name: ({ settingsPage }) => settingsPage.programs,
    may: needs('company.edit'),
  },
  {
    key: 'settings-variables',
    bucket: 'technical',
    to: '/settings/variables',
    name: ({ settingsPage }) => settingsPage.variables,
    may: needs('connections.edit'),
  },
  {
    key: 'settings-health',
    bucket: 'technical',
    to: '/settings/health',
    name: ({ settingsPage }) => settingsPage.health,
    may: needs('upkeep.act'),
  },
  {
    key: 'settings-moving',
    bucket: 'technical',
    to: '/settings/moving',
    name: ({ settingsPage }) => settingsPage.moving,
    may: (me) => can(me, 'company.edit') && isOwner(me),
  },
] as const satisfies readonly (Omit<Facts, 'kind' | 'group' | 'under'> & InBucket)[];

const MARKETING = [
  {
    key: 'marketing-posts',
    bucket: 'plan',
    to: '/marketing/posts',
    name: ({ marketingPage }) => marketingPage.calendar,
  },
  {
    key: 'marketing-plans',
    bucket: 'plan',
    to: '/marketing/plans',
    name: ({ marketingPage }) => marketingPage.plans,
  },
  {
    key: 'marketing-ideas',
    bucket: 'plan',
    to: '/marketing/ideas',
    name: ({ marketingPage }) => marketingPage.ideas,
  },
  {
    key: 'marketing-media',
    bucket: 'plan',
    to: '/marketing/media',
    name: ({ marketingPage }) => marketingPage.media,
  },
  {
    key: 'marketing-emails',
    bucket: 'send',
    to: '/marketing/emails',
    name: ({ emailsPage }) => emailsPage.title,
  },
  {
    key: 'marketing-channels',
    bucket: 'send',
    to: '/marketing/channels',
    name: ({ marketingPage }) => marketingPage.channels,
  },
  {
    key: 'marketing-feeds',
    bucket: 'send',
    to: '/marketing/feeds',
    name: ({ feedsPage }) => feedsPage.title,
  },
  {
    key: 'marketing-codes',
    bucket: 'offers',
    to: '/marketing/codes',
    name: ({ codesPage }) => codesPage.title,
  },
  {
    key: 'marketing-friends',
    bucket: 'offers',
    to: '/marketing/friends',
    name: ({ referralsPage }) => referralsPage.heading,
  },
  {
    key: 'marketing-tests',
    bucket: 'trying',
    to: '/marketing/tests',
    name: ({ testsPage }) => testsPage.title,
  },
  {
    key: 'marketing-flags',
    bucket: 'trying',
    to: '/marketing/flags',
    name: ({ flagsPage }) => flagsPage.title,
  },
  {
    key: 'marketing-segments',
    bucket: 'trying',
    to: '/marketing/segments',
    name: ({ flagsPage }) => flagsPage.segments,
  },
  {
    key: 'marketing-metrics',
    bucket: 'trying',
    to: '/marketing/metrics',
    name: ({ flagsPage }) => flagsPage.metrics,
  },
] as const satisfies readonly (Pick<Facts, 'key' | 'to' | 'name'> & InBucket)[];

const isStaff: May = (me) => (me?.permissions.length ?? 0) > 0;

const PAGES = [
  {
    key: 'home',
    group: 'home',
    to: '/home',
    name: ({ staffMenu }) => staffMenu.groups.home,
    may: isStaff,
  },
  {
    key: 'today',
    group: 'desk',
    to: '/today',
    name: ({ deskPage }) => deskPage.title,
    may: needs('schedule.view'),
  },
  {
    key: 'private-sessions',
    group: 'desk',
    to: '/private',
    name: ({ deskPage }) => deskPage.private,
    may: (me, has) => can(me, 'schedule.view') && has?.private === true,
  },
  {
    key: 'calendar',
    group: 'schedule',
    to: '/calendar',
    name: ({ schedulePage }) => schedulePage.title,
    may: needs('schedule.view'),
  },
  {
    key: 'substitutes',
    group: 'schedule',
    to: '/substitutes',
    name: ({ substitutesPage }) => substitutesPage.title,
    may: needs('schedule.view'),
  },
  {
    key: 'courses',
    group: 'schedule',
    to: '/courses',
    name: ({ coursesPage }) => coursesPage.title,
    may: (me, has) => can(me, 'schedule.view') && has?.courses === true,
  },
  {
    key: 'online',
    group: 'schedule',
    to: '/online',
    name: ({ onlinePage }) => onlinePage.title,
    may: needs('schedule.edit'),
  },
  {
    key: 'sell',
    group: 'desk',
    to: '/sell',
    name: ({ salesPage }) => salesPage.sell,
    may: needs('sales.create'),
  },
  {
    key: 'sales',
    group: 'money',
    to: '/sales',
    name: ({ salesPage }) => salesPage.title,
    may: needs(...SEES_SALES),
  },
  {
    key: 'cash-drawer',
    group: 'money',
    under: 'sales',
    to: '/cash',
    name: ({ booksPage }) => booksPage.drawer,
    may: needs(...SEES_SALES),
  },
  {
    key: 'books',
    group: 'money',
    to: '/books',
    name: ({ booksPage }) => booksPage.title,
    may: needsEverywhere('money.view'),
  },
  {
    key: 'clients',
    group: 'clients',
    to: '/clients',
    name: ({ clientsPage }) => clientsPage.title,
    may: needs('people.view'),
  },
  {
    key: 'doubles',
    group: 'clients',
    under: 'clients',
    to: '/clients/doubles',
    name: ({ joiningPage }) => joiningPage.doubles,
    may: needs('people.edit'),
  },
  {
    key: 'accounts',
    group: 'clients',
    under: 'clients',
    to: '/accounts',
    name: ({ accountsPage }) => accountsPage.title,
    may: needs('people.edit'),
  },
  {
    key: 'settings-clients',
    group: 'clients',
    under: 'clients',
    to: '/clients/tags',
    name: ({ settingsPage }) => settingsPage.clients,
    may: needs('people.edit'),
  },
  {
    key: 'tasks',
    group: 'team',
    to: '/board',
    name: ({ boardPage }) => boardPage.title,
    may: needs('tasks.edit'),
  },
  {
    key: 'hours',
    group: 'team',
    to: '/hours',
    name: ({ timePage }) => timePage.title,
    may: needs('tasks.edit', 'team.view'),
  },
  {
    key: 'staff-pay',
    group: 'team',
    to: '/staff-pay',
    name: ({ staffPayPage }) => staffPayPage.title,
    may: (me) => can(me, 'pay.view') || (can(me, 'tasks.edit') && !isDeskOnly(me)),
  },
  {
    key: 'settings-team',
    group: 'team',
    to: '/team',
    name: ({ settingsPage }) => settingsPage.team,
    may: needs('roles.edit'),
  },
  {
    key: 'reports',
    group: 'money',
    to: '/reports',
    name: ({ reportsPage }) => reportsPage.title,
    may: needs('reports.view'),
  },
  {
    key: 'marketing',
    group: 'marketing',
    to: '/marketing',
    name: ({ marketingPage }) => marketingPage.title,
    may: needs('marketing.edit'),
  },
  {
    key: 'settings',
    group: 'settings',
    to: '/settings',
    name: ({ settingsPage }) => settingsPage.title,
    may: (me) => SETTINGS.some(({ may }) => may(me, undefined)),
  },
  {
    // What a program of theirs proposed, so clients have it too.
    key: 'proposals',
    group: 'team',
    to: '/proposals',
    name: ({ proposalsPage }) => proposalsPage.title,
    may: isOwn,
  },
  {
    key: 'bookings',
    group: 'mine',
    to: '/bookings',
    name: ({ bookingPage }) => bookingPage.title,
    may: isOwn,
  },
  {
    key: 'prices',
    group: 'mine',
    to: '/prices',
    name: ({ shopPage }) => shopPage.title,
    may: everyone,
  },
  {
    key: 'videos',
    group: 'mine',
    to: '/videos',
    isAnew: true,
    name: ({ videosPage }) => videosPage.title,
    may: (me, has) => has?.videos === true || canFor(me, 'offer.edit', null),
  },
  {
    key: 'videos-manage',
    group: 'schedule',
    under: 'videos',
    to: '/videos/manage',
    isAnew: true,
    name: ({ videosOfficePage }) => videosOfficePage.title,
    may: needsEverywhere('offer.edit'),
  },
  {
    // The staff have them under "Webinars and meetings".
    key: 'webinars',
    group: 'mine',
    to: '/webinars',
    name: ({ webinarsPage }) => webinarsPage.title,
    may: (me, has) => has?.webinars === true && (me?.permissions.length ?? 0) === 0,
  },
  {
    key: 'account',
    group: 'mine',
    to: '/account',
    name: ({ account }) => account,
    may: isOwn,
  },
] as const satisfies readonly Omit<Facts, 'kind'>[];

/** What someone can begin from anywhere. The page that it is on opens it at once. */
const ACTIONS = [
  {
    key: 'add-client',
    group: 'clients',
    under: 'clients',
    to: '/clients',
    search: { do: 'add' },
    name: ({ clientsPage }) => clientsPage.add,
    may: needs('people.edit'),
  },
  {
    key: 'add-class',
    group: 'schedule',
    under: 'calendar',
    to: '/calendar',
    search: { do: 'add' },
    name: ({ schedulePage }) => schedulePage.plan,
    may: needs('schedule.edit'),
  },
  {
    key: 'add-hours',
    group: 'team',
    under: 'hours',
    to: '/hours',
    search: { view: 'card', do: 'add' },
    name: ({ favorites }) => favorites.addHours,
    may: needs('tasks.edit'),
  },
  {
    key: 'add-task',
    group: 'team',
    under: 'tasks',
    to: '/board',
    search: { do: 'add' },
    name: ({ boardPage }) => boardPage.addTask,
    may: needs('tasks.edit'),
  },
  {
    key: 'add-post',
    group: 'marketing',
    under: 'marketing-posts',
    to: '/marketing/posts',
    search: { do: 'add' },
    name: ({ marketingPage }) => marketingPage.write,
    may: needs('marketing.edit'),
  },
] as const satisfies readonly Omit<Facts, 'kind'>[];

type Listed = (typeof PAGES | typeof ACTIONS | typeof SETTINGS | typeof MARKETING)[number];

export interface Destination extends Facts {
  readonly key: Listed['key'];
  readonly to: Listed['to'];
  readonly under?: Listed['key'];
}

/**
 * Every page that someone goes to by itself, and what they can begin from anywhere, in the order of
 * the menu. What leads to pages is made from it: the menu, the lists of the settings and of marketing,
 * and the favorites. A page that needs to know which one, such as a client or a sale, is not here.
 */
export const DESTINATIONS: readonly Destination[] = [
  ...PAGES.map((one) => ({ kind: 'page' as const, ...one })),
  ...ACTIONS.map((one) => ({ kind: 'action' as const, ...one })),
  ...SETTINGS.map((one) => ({
    kind: 'page' as const,
    group: 'settings' as const,
    under: 'settings' as const,
    ...one,
  })),
  ...MARKETING.map((one) => ({
    kind: 'page' as const,
    group: 'marketing' as const,
    under: 'marketing' as const,
    may: needs('marketing.edit'),
    ...one,
  })),
];

/** Where this person may go. */
export const destinationsFor = (me: Who, has: Has | undefined): readonly Destination[] =>
  DESTINATIONS.filter(({ may }) => may(me, has));

/** The details of a page that this person may see. */
export const under = (key: Destination['key'], me: Who): readonly Destination[] =>
  DESTINATIONS.filter((one) => one.kind === 'page' && one.under === key && one.may(me, undefined));

type Part = (typeof SETTINGS | typeof MARKETING)[number];
/** One part of the settings or of marketing. */
export interface PartOfHub extends Destination {
  readonly key: Part['key'];
  readonly bucket: Bucket;
}

/** The parts of a hub, each in its bucket. */
export const allPartsOf = (hub: Hub): readonly PartOfHub[] =>
  DESTINATIONS.filter((one): one is PartOfHub => 'bucket' in one && one.under === hub);

/** Those that this person may see. */
export const partsOf = (hub: Hub, me: Who): readonly PartOfHub[] =>
  allPartsOf(hub).filter(({ may }) => may(me, undefined));

const isAt = (pathname: string, { to }: Destination): boolean =>
  pathname === to || pathname.startsWith(`${to}/`);

/** Whether the page belongs to the staff, with all that is under its address. */
export const isForStaff = (pathname: string): boolean =>
  DESTINATIONS.some((one) => one.group !== 'mine' && isAt(pathname, one));

/** Whether an address has to be loaded as a new page, because of what it may load itself. */
export const loadsAnew = (address: string): boolean => {
  const pathname = address.split(/[?#]/)[0] ?? '';
  return (
    pathname.startsWith('/pay/') ||
    DESTINATIONS.some((one) => one.isAnew === true && isAt(pathname, one))
  );
};

/** The groups in the order of the menu. A phone shows the first four, and the others behind a button. */
const ORDER = [
  'home',
  'desk',
  'schedule',
  'clients',
  'money',
  'team',
  'marketing',
  'settings',
] as const satisfies readonly Group[];

export interface MenuGroup {
  readonly group: (typeof ORDER)[number];
  /** What one gets to in it, the first one first. Never empty. */
  readonly pages: readonly [Destination, ...Destination[]];
}

/**
 * The menu of this person: groups, and in each the pages that do not belong to another page. What was
 * proposed has a link of its own, which is there only while something waits.
 */
export function menuFor(me: Who, has: Has | undefined): readonly MenuGroup[] {
  const all = destinationsFor(me, has).filter(
    (one) => one.under === undefined && one.key !== 'proposals',
  );
  return ORDER.flatMap((group) => {
    const [first, ...others] = all.filter((one) => one.group === group);
    return first === undefined ? [] : [{ group, pages: [first, ...others] as const }];
  });
}

/** The page of the list that an address belongs to, such as the sales for one sale. */
export function pageAt(pathname: string): Destination | undefined {
  const [best] = DESTINATIONS.filter((one) => one.kind === 'page' && isAt(pathname, one)).toSorted(
    (one, other) => other.to.length - one.to.length,
  );
  return best;
}

/** What someone at work came for: the day at the desk, or what the studio needs from them. */
export function startOf(me: Who): '/' | '/home' | '/today' {
  if (me == null || me.permissions.length === 0) {
    return '/';
  }
  const leads = (['company.edit', 'money.view', 'reports.view', 'marketing.edit'] as const).some(
    (one) => can(me, one),
  );
  return !leads && can(me, 'schedule.view') ? '/today' : '/home';
}
