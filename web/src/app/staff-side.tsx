import { Link, useLocation, useNavigate } from '@tanstack/react-router';
import { useEffect, useRef } from 'react';
import { useMessages } from '../i18n/context.ts';
import { useMe } from '../parts/me.ts';

/** The first parts of the paths that belong to the staff, and where the app opens the staff side. */
const STAFF_PAGES: ReadonlySet<string> = new Set([
  'today',
  'private',
  'courses',
  'online',
  'calendar',
  'substitutes',
  'clients',
  'sell',
  'sales',
  'books',
  'cash',
  'proposals',
  'accounts',
  'settings',
  'websites',
  'variables',
  'board',
  'hours',
  'reports',
  'staff-pay',
  'marketing',
]);

/** Paying, consent, a link in an email and the account are never left by themselves, because
 * the person came there for something else. */
const leadsThere = (pathname: string): boolean => {
  if (pathname === '/' || pathname === '/videos/manage') {
    return true;
  }
  const first = pathname.split('/')[1] ?? '';
  return STAFF_PAGES.has(first);
};

const exemptFromLine = (pathname: string): boolean =>
  pathname === '/staff-side' ||
  pathname === '/sign-in' ||
  pathname.startsWith('/sign-in/') ||
  pathname === '/set-up';

/** Takes someone held back by a second factor to the staff side, once for each person. */
export function useStaffSide(): void {
  const me = useMe();
  const navigate = useNavigate();
  const { pathname, searchStr } = useLocation();
  const ledFor = useRef(new Set<string>());
  const person = me?.person_id;
  const needs = me?.needs_second_factor === true;
  useEffect(() => {
    if (!needs || person === undefined) {
      return;
    }
    if (pathname === '/staff-side') {
      // Leaving it, such as with Later, must not send them back again.
      ledFor.current.add(person);
      return;
    }
    if (ledFor.current.has(person) || !leadsThere(pathname)) {
      return;
    }
    ledFor.current.add(person);
    void navigate({
      to: '/staff-side',
      search: { to: `${pathname}${searchStr}` },
      replace: true,
    });
  }, [needs, person, pathname, searchStr, navigate]);
}

/** Says that the staff side is one step away, with a way there. */
export function NeedsSecond() {
  const texts = useMessages().accountPage.staffSide;
  const me = useMe();
  const { pathname, searchStr } = useLocation();
  if (me == null || !me.needs_second_factor || exemptFromLine(pathname)) {
    return null;
  }
  return (
    <p role="status">
      {texts.line}{' '}
      <Link to="/staff-side" search={{ to: `${pathname}${searchStr}` }}>
        {texts.open}
      </Link>
    </p>
  );
}
