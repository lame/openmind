import { Link, Navigate, useLocation } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { useMe } from '../../parts/me.ts';
import { Page, Tabs } from '../../ui/page.tsx';
import { settingsFor } from './parts.ts';

export function SettingsPage({ children }: { children?: ReactNode }) {
  const texts = useMessages().settingsPage;
  const parts = settingsFor(useMe());
  const { pathname } = useLocation();
  const open = parts.find(({ to }) => to === pathname);
  return (
    <Page title={texts.title} part={open && texts[open.name]}>
      <Tabs label={texts.title} open={open && texts[open.name]}>
        {parts.map(({ to, name }) => (
          <Link key={to} to={to}>
            {texts[name]}
          </Link>
        ))}
      </Tabs>
      {children}
    </Page>
  );
}

/** Goes on to the first part that they may change. */
export function FirstSettings() {
  const [first] = settingsFor(useMe());
  return first === undefined ? null : <Navigate replace to={first.to} />;
}
