import { Link, useLocation } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { under } from '../../parts/destinations.ts';
import { useMe } from '../../parts/me.ts';
import { Page, Tabs } from '../../ui/page.tsx';

/** Some of the pages about flags have addresses of their own. */
const OF_FLAGS = ['/marketing/flags', '/marketing/segments', '/marketing/metrics'];

/** What the parts of the hub have around them. */
export function MarketingPage({ children }: { children?: ReactNode }) {
  const messages = useMessages();
  const { title } = messages.marketingPage;
  const parts = under('marketing', useMe());
  const { pathname } = useLocation();
  const isOfFlags = OF_FLAGS.some((path) => pathname.startsWith(path));
  const open = parts.find(({ to, key }) =>
    key === 'marketing-flags'
      ? isOfFlags
      : pathname === to || (to !== '/marketing' && pathname.startsWith(`${to}/`)),
  );
  return (
    <Page title={title} part={open?.name(messages)} wide>
      <Tabs label={title} open={open?.name(messages)}>
        {parts.map(({ key, to, name }) => (
          <Link
            key={key}
            to={to}
            activeOptions={{ exact: to === '/marketing', includeSearch: false }}
            {...(key === 'marketing-flags' && isOfFlags && { 'aria-current': 'page' })}
          >
            {name(messages)}
          </Link>
        ))}
      </Tabs>
      {children}
    </Page>
  );
}
