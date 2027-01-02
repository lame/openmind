import { Link, useLocation } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import { useMessages } from '../i18n/context.ts';
import type { Destination } from './destinations.ts';

/** Leads to a page of the list, by its name unless something else is said. */
export function ToDestination({
  one: { to, search, name, isAnew = false },
  children,
}: {
  one: Destination;
  children?: ReactNode;
}) {
  const messages = useMessages();
  const { pathname } = useLocation();
  const text = children ?? name(messages);
  return isAnew ? (
    <a href={to} aria-current={pathname === to ? 'page' : undefined}>
      {text}
    </a>
  ) : (
    <Link to={to} {...(search !== undefined && { search })}>
      {text}
    </Link>
  );
}
