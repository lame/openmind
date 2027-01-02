import { Link, useLocation } from '@tanstack/react-router';
import { type ReactNode, useId } from 'react';
import { useAside } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import {
  type Destination,
  destinationsFor,
  type MenuGroup,
  menuFor,
  pageAt,
} from '../parts/destinations.ts';
import { useHas } from '../parts/has.ts';
import { can, type Me } from '../parts/me.ts';
import { ToDestination } from '../parts/to-destination.tsx';
import { Links } from '../ui/links.tsx';
import style from './staff-bar.module.css';

/** How many groups a phone shows under the page. The others are behind a button. */
const IN_REACH = 4;

/**
 * A button, and the links that it shows over the page. They stay links, not choices of a menu. It is
 * given the address as its key: on the next page it is a new one, and closed.
 */
function Opens({
  label,
  look,
  holdsHere = false,
  children,
}: {
  label: string;
  /** Whether the open page is behind it. */
  holdsHere?: boolean;
  look: string | undefined;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <div className={look}>
      <button
        type="button"
        className={style['opens']}
        popoverTarget={id}
        data-here={holdsHere || undefined}
      >
        {label}
      </button>
      <div id={id} popover="auto" className={style['over']}>
        {children}
      </div>
    </div>
  );
}

function ToGroup({ one, isHere, me }: { one: MenuGroup; isHere: boolean; me: Me }) {
  const texts = useMessages().staffMenu;
  const { pathname } = useLocation();
  const [first] = one.pages;
  // Whoever only teaches has no desk, and finds their own day there.
  const isOwnDay = one.group === 'desk' && !can(me, 'bookings.edit');
  return (
    <Link
      to={first.to}
      data-here={isHere || undefined}
      aria-current={isHere ? (pathname === first.to ? 'page' : 'true') : undefined}
    >
      {isOwnDay ? texts.myDay : texts.groups[one.group]}
    </Link>
  );
}

/** What is about the person, and not about the studio. */
function Own({ me }: { me: Me }) {
  const texts = useMessages().staffMenu;
  const own = destinationsFor(me, useHas()).filter(({ group }) => group === 'mine');
  return (
    <Opens key={useLocation().pathname} label={me.given_name} look={undefined}>
      {own.map((one) => (
        <ToDestination key={one.key} one={one} />
      ))}
      <Link to="/">{texts.publicPage}</Link>
    </Opens>
  );
}

/** Leads to what someone proposed, while it waits for an answer. */
export function ToDecide() {
  const messages = useMessages();
  const { outcome } = useAside(true, '/api/v1/change-sets');
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  const open = items.filter(({ state }) => state === 'open').length;
  return open === 0 ? null : <Link to="/proposals">{messages.proposalsPage.link(open)}</Link>;
}

/** The pages of the group that is open. One alone needs no line of its own. */
function Pages({ one, here }: { one: MenuGroup; here: Destination }) {
  const messages = useMessages();
  return one.pages.length < 2 ? null : (
    <Links
      label={messages.staffMenu.groups[one.group]}
      folded={here.name(messages)}
      look={style['pages']}
      most={1}
    >
      {one.pages.map((page) => (
        <ToDestination key={page.key} one={page} />
      ))}
    </Links>
  );
}

/**
 * The menu of whoever works here: a few groups, and the pages of a group only once it is open. On a
 * phone and a small tablet it is under the page, in reach of the thumb.
 */
export function StaffBar({ me }: { me: Me }) {
  const messages = useMessages();
  const menu = menuFor(me, useHas());
  const { pathname } = useLocation();
  const here = pageAt(pathname);
  const open = menu.find(({ group }) => group === here?.group);
  const [near, far] = [menu.slice(0, IN_REACH), menu.slice(IN_REACH)];
  const links = (groups: readonly MenuGroup[]) =>
    groups.map((one) => <ToGroup key={one.group} one={one} isHere={one === open} me={me} />);
  return (
    <>
      <nav className={style['groups']} aria-label={messages.menu}>
        {links(near)}
        {/* Where there is room for all, these stand beside the others, and the button is gone. */}
        {far.length > 0 && (
          <Opens
            key={pathname}
            label={messages.staffMenu.more}
            look={style['more']}
            holdsHere={open !== undefined && far.includes(open)}
          >
            {links(far)}
          </Opens>
        )}
      </nav>
      <div className={style['end']}>
        <ToDecide />
        <Own me={me} />
      </div>
      {open !== undefined && here !== undefined && <Pages one={open} here={here} />}
    </>
  );
}
