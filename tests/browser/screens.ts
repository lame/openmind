/** One screen of the staff, and how one knows that it came. */
export interface Screen {
  /** As `web/src/app/routes.tsx` has it. `furnished.ts` knows what stands for a part with `$`. */
  readonly path: string;
  /** What comes after the path, with the same parts. */
  readonly search?: string;
  /** What the window is called, before the name of the business. */
  readonly title: string;
  /** Which tab is open, where the name of the window does not say it. */
  readonly tab?: string;
}

const settings = (path: string, part: string): Screen => ({
  path: `/settings/${path}`,
  title: `${part} · Settings`,
});
const marketing = (path: string, part: string): Screen => ({
  path: `/marketing/${path}`,
  title: `${part} · Marketing`,
});
const board = (view: string, tab: string): Screen => ({
  path: '/board',
  search: `?view=${view}`,
  title: 'Tasks',
  tab,
});
const hours = (view: string, tab: string): Screen => ({
  path: '/hours',
  search: `?view=${view}`,
  title: 'Hours',
  tab,
});
const client = (part: string, tab: string): Screen => ({
  path: '/clients/$person',
  search: `?part=${part}`,
  title: `${tab} · Nell Stone`,
  tab,
});
const reports = (view: string, part: string): Screen => ({
  path: '/reports',
  search: `?view=${view}`,
  title: `${part} · Reports`,
});

/** Every screen that only the staff open. `tools/gates/screens.test.ts` fails when one is missing. */
export const AREAS: Readonly<Record<string, readonly Screen[]>> = {
  'of the day': [
    { path: '/home', title: 'Home' },
    { path: '/today', search: '?day=$day', title: 'Today' },
    { path: '/calendar', search: '?day=$day', title: 'Calendar' },
    { path: '/calendar', search: '?view=day&day=$day', title: 'Calendar' },
    { path: '/calendar', search: '?view=week&day=$day', title: 'Calendar' },
    { path: '/calendar', search: '?view=month&day=$day', title: 'Calendar' },
    { path: '/calendar', search: '?view=list&day=$day', title: 'Calendar' },
    { path: '/calendar', search: '?hours=$teacher&day=$day', title: 'Calendar' },
    { path: '/substitutes', title: 'Substitutes' },
    { path: '/private', search: '?day=$day', title: 'Private sessions' },
    { path: '/courses', title: 'Courses' },
    { path: '/online', title: 'Webinars and meetings' },
    { path: '/videos/manage', title: 'Manage the videos' },
    { path: '/proposals', title: 'Proposed changes' },
    { path: '/proposals/$set', title: 'One more class' },
  ],
  'of clients and money': [
    { path: '/clients', title: 'Clients' },
    { path: '/clients', search: '?team=only', title: 'Clients', tab: 'Team' },
    { path: '/clients/$person', title: 'Visits · Nell Stone', tab: 'Visits' },
    client('purchases', 'Purchases'),
    client('notes', 'Notes'),
    client('about', 'About'),
    client('account', 'Account'),
    { path: '/clients/doubles', title: 'Possible duplicates' },
    { path: '/clients/tags', title: 'Tags and levels' },
    { path: '/accounts', title: 'Sign-in accounts' },
    { path: '/accounts', search: '?show=blocked', title: 'Sign-in accounts' },
    { path: '/sell', search: '?person=$person', title: 'Sell' },
    { path: '/sales', title: 'Sales' },
    { path: '/sales', search: '?show=unpaid', title: 'Sales' },
    { path: '/sales', search: '?show=all', title: 'Sales' },
    { path: '/sales/$order', title: 'Sale 1' },
    { path: '/cash', title: 'Cash drawer' },
    { path: '/books', title: 'Books' },
  ],
  'of the team': [
    { path: '/team', title: 'People and roles' },
    board('board', 'Board'),
    board('week', 'This week'),
    board('backlog', 'Backlog'),
    board('projects', 'Projects'),
    board('timeline', 'Timeline'),
    board('closed', 'Finished'),
    board('lists', 'Rows and kinds'),
    hours('card', 'My hours'),
    hours('team', 'Team'),
    hours('pay', 'For payroll'),
    { path: '/staff-pay', title: 'Pay periods · Pay' },
    { path: '/staff-pay', search: '?view=terms', title: 'What was agreed · Pay' },
    { path: '/staff-pay', search: '?view=own', title: 'My pay · Pay' },
    { path: '/staff-pay', search: '?day=$day&person=$teacher', title: 'Pay periods · Pay' },
  ],
  'of marketing': [
    { path: '/marketing/', title: 'Marketing' },
    { path: '/marketing/posts', search: '?day=$day', title: 'Posts · Marketing' },
    marketing('plans', 'Plans'),
    marketing('plans/$plan', 'May · Plans'),
    marketing('ideas', 'Ideas'),
    marketing('media', 'Pictures and videos'),
    marketing('emails', 'Emails'),
    marketing('codes', 'What codes brought in'),
    marketing('friends', 'Clients who bring a friend'),
    marketing('channels', 'Channels'),
  ],
  'of reports and tests': [
    reports('attendance', 'Attendance'),
    reports('stay', 'Clients who stay'),
    reports('sales', 'Sales'),
    reports('instructors', 'Instructors'),
    marketing('feeds', 'Website feed'),
    marketing('tests', 'A/B tests'),
    marketing('flags', 'Flags'),
    marketing('flags/$flag', 'New page · Flags'),
    marketing('segments', 'Segments'),
    marketing('metrics', 'Metrics'),
  ],
  'of the offer': [
    { path: '/settings/', title: 'Settings' },
    settings('start', 'Set up your studio'),
    settings('company', 'Business'),
    settings('studios', 'Studios and rooms'),
    settings('offer', 'What you offer'),
    settings('private', 'How private sessions are booked'),
    settings('rules', 'Booking rules'),
    settings('check-in', 'Check-in by phone'),
    settings('forms', 'Forms and waivers'),
    settings('products', 'What is sold'),
    settings('payments', 'Payments'),
    settings('texts', 'Text messages'),
  ],
  'of the settings': [
    settings('connections', 'Connected apps'),
    settings('sign-in', 'Signing in'),
    settings('desks', 'Desk computers'),
    settings('websites', 'Websites'),
    settings('programs', 'Assistants'),
    settings('import', 'Move here'),
    settings('export', 'Take along'),
    settings('variables', 'Variables and secrets'),
    settings('backups', 'Backups'),
    settings('health', 'System health'),
  ],
};

/** What `routes.tsx` has besides, and why nobody opens it here. */
export const NOT_HERE: Readonly<Record<string, string>> = {
  '/settings/moving': 'A try-out studio cannot move, so there it only says so',
  '/': 'For clients',
  '/bookings': 'For clients',
  '/here': 'For clients',
  '/book': 'For clients',
  '/prices': 'For clients',
  '/videos': 'For clients',
  '/webinars': 'For clients',
  '/account': 'For clients',
  '/pay/$order': 'For clients',
  '/pay/card/$studio': 'For clients',
  '/sign-in': 'For clients',
  '/sign-in/return': 'For clients',
  '/sign-in/for-site': 'For clients',
  '/oidc/authorize': 'For clients',
  '/oidc/sign-out': 'For clients',
  '/stop/$token': 'For clients',
  '/pause/$token': 'For clients',
  '/hello/$token': 'For clients',
  '/staff-side': 'In staff.test.ts',
  '/connections/return': 'Passed on the way back from another app',
  '/set-up': 'Only before there is a studio',
  '/oauth/authorize': 'Opened by an assistant that asks for access',
  '/oauth/code': 'Opened by an assistant that asks for access',
};
