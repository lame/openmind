import { Link, Navigate, useLocation } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { under } from '../../parts/destinations.ts';
import { useMe } from '../../parts/me.ts';
import { Page, Tabs } from '../../ui/page.tsx';

export function SettingsPage({ children }: { children?: ReactNode }) {
  const messages = useMessages();
  const { title } = messages.settingsPage;
  const parts = under('settings', useMe());
  const { pathname } = useLocation();
  const open = parts.find(({ to }) => to === pathname);
  return (
    <Page title={title} part={open?.name(messages)}>
      <Tabs label={title} open={open?.name(messages)}>
        {parts.map(({ key, to, name }) => (
          <Link key={key} to={to}>
            {name(messages)}
          </Link>
        ))}
      </Tabs>
      {children}
    </Page>
  );
}

/** Goes on to the first part that they may change. */
export function FirstSettings() {
  const [first] = under('settings', useMe());
  return first === undefined ? null : <Navigate replace to={first.to} />;
}
