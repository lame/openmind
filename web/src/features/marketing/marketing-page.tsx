import { Link, useLocation } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { Page, Tabs } from '../../ui/page.tsx';

const PARTS = [
  { to: '/marketing', name: 'calendar' },
  { to: '/marketing/plans', name: 'plans' },
  { to: '/marketing/ideas', name: 'ideas' },
  { to: '/marketing/media', name: 'media' },
  { to: '/marketing/emails', name: 'emails' },
  { to: '/marketing/codes', name: 'codes' },
  { to: '/marketing/friends', name: 'friends' },
  { to: '/marketing/channels', name: 'channels' },
  { to: '/marketing/feeds', name: 'feeds' },
  { to: '/marketing/tests', name: 'tests' },
  { to: '/marketing/flags', name: 'flags' },
] as const;

/** Some of the pages about flags have addresses of their own. */
const OF_FLAGS = ['/marketing/flags', '/marketing/segments', '/marketing/metrics'];

/** What the parts of the hub have around them. */
export function MarketingPage({ children }: { children?: ReactNode }) {
  const { marketingPage, emailsPage, feedsPage, codesPage, referralsPage, testsPage, flagsPage } =
    useMessages();
  const texts = {
    ...marketingPage,
    emails: emailsPage.title,
    feeds: feedsPage.title,
    codes: codesPage.title,
    friends: referralsPage.tab,
    tests: testsPage.title,
    flags: flagsPage.title,
  };
  const { pathname } = useLocation();
  const isOfFlags = OF_FLAGS.some((path) => pathname.startsWith(path));
  const open = PARTS.find(({ to, name }) =>
    name === 'flags'
      ? isOfFlags
      : pathname === to || (to !== '/marketing' && pathname.startsWith(`${to}/`)),
  );
  return (
    <Page title={texts.title} part={open && texts[open.name]} wide>
      <Tabs label={texts.title} open={open && texts[open.name]}>
        {PARTS.map(({ to, name }) => (
          <Link
            key={to}
            to={to}
            activeOptions={{ exact: to === '/marketing', includeSearch: false }}
            {...(name === 'flags' && isOfFlags && { 'aria-current': 'page' })}
          >
            {texts[name]}
          </Link>
        ))}
      </Tabs>
      {children}
    </Page>
  );
}
