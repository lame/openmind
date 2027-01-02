import { Link, useLocation, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useRef } from 'react';
import { AtDesk, Lock } from '../features/desk-computer/at-desk.tsx';
import { useMessages } from '../i18n/context.ts';
import { ActButton } from '../parts/act.tsx';
import {
  BUCKETS,
  type Destination,
  destinationsFor,
  type Hub,
  type MenuGroup,
  menuFor,
  pageAt,
  type PartOfHub,
  partsOf,
} from '../parts/destinations.ts';
import { useHas } from '../parts/has.ts';
import { can, type Me } from '../parts/me.ts';
import { ToDestination } from '../parts/to-destination.tsx';
import { Fold, FoldDown, Opens } from '../ui/fold-down.tsx';
import { useRoom } from './menu-room.ts';
import { ToDecide } from './to-decide.tsx';
import style from './staff-bar.module.css';

/** How many groups a phone shows under the page. The others are behind a button. */
const IN_REACH = 4;

interface OfMenu {
  readonly me: Me;
  readonly here: Destination | undefined;
}
interface OfGroup extends OfMenu {
  readonly one: MenuGroup;
}

const isHub = (group: string): group is Hub => group in BUCKETS;

/** Whether there is more to it than the page that its name leads to. */
const hasMore = ({ group, pages }: MenuGroup): boolean => pages.length > 1 || isHub(group);

/** What a group is called. Whoever only teaches has no desk, and finds their own day there. */
function useNameOf(me: Me): (one: MenuGroup) => string {
  const texts = useMessages().staffMenu;
  return ({ group }) =>
    group === 'desk' && !can(me, 'bookings.edit') ? texts.myDay : texts.groups[group];
}

function ToGroup({ one, here, me }: OfGroup) {
  const nameOf = useNameOf(me);
  const { pathname } = useLocation();
  const [first] = one.pages;
  const isHere = one.group === here?.group;
  return (
    <Link
      to={first.to}
      data-group={one.group}
      data-here={isHere || undefined}
      aria-current={isHere ? (pathname === first.to ? 'page' : 'true') : undefined}
    >
      {nameOf(one)}
    </Link>
  );
}

function Pages({ pages }: { pages: readonly Destination[] }) {
  return (
    <ul role="list">
      {pages.map((page) => (
        <li key={page.key}>
          <ToDestination one={page} />
        </li>
      ))}
    </ul>
  );
}

/** Too many for one list, so these stand in the same groups as on their first page. */
function Parts({ parts, hub, here }: { parts: readonly PartOfHub[]; hub: Hub } & Here) {
  const { buckets } = useMessages().partsPage;
  return BUCKETS[hub].map((bucket) => {
    const inside = parts.filter((one) => one.bucket === bucket);
    const isHere = inside.some(({ key }) => key === here?.key);
    return inside.length === 0 ? null : (
      // On another page, another one of them begins open.
      <Fold key={`${bucket} ${isHere}`} label={buckets[bucket]} startsOpen={isHere}>
        <Pages pages={inside} />
      </Fold>
    );
  });
}
type Here = Pick<OfMenu, 'here'>;

/** All that someone gets to in one group. */
function InGroup({ one: { group, pages }, here, me }: OfGroup): ReactNode {
  if (!isHub(group)) {
    return <Pages pages={pages} />;
  }
  const parts = partsOf(group, me);
  const isOne = new Set(parts.map(({ bucket }) => bucket)).size < 2;
  return isOne ? <Pages pages={parts} /> : <Parts parts={parts} hub={group} here={here} />;
}

/** In the line of the menu: its name leads there at once, and what else is in it folds down. */
function Group(facts: OfGroup) {
  const { staffMenu: texts } = useMessages();
  const nameOf = useNameOf(facts.me);
  const head = <ToGroup {...facts} />;
  return hasMore(facts.one) ? (
    <FoldDown head={head} said={texts.pagesOf(nameOf(facts.one))}>
      <InGroup {...facts} />
    </FoldDown>
  ) : (
    head
  );
}

/** The same behind "More", where it folds open in its place. */
function FoldedGroup(facts: OfGroup) {
  const { staffMenu: texts } = useMessages();
  const nameOf = useNameOf(facts.me);
  const head = <ToGroup {...facts} />;
  return hasMore(facts.one) ? (
    <Fold
      head={head}
      label={texts.pagesOf(nameOf(facts.one))}
      startsOpen={facts.one.group === facts.here?.group}
    >
      <InGroup {...facts} />
    </Fold>
  ) : (
    head
  );
}

/** What is about the person, and not about the studio. */
function Own({ me }: { me: Me }) {
  const { staffMenu: texts, accountPage } = useMessages();
  const navigate = useNavigate();
  const own = destinationsFor(me, useHas()).filter(({ group }) => group === 'mine');
  return (
    <Opens label={me.given_name}>
      {me.desk != null && (
        <div className={style['atDesk']}>
          <AtDesk me={me} desk={me.desk} />
        </div>
      )}
      {own.map((one) => (
        <ToDestination key={one.key} one={one} />
      ))}
      <Link to="/">{texts.publicPage}</Link>
      {/* A computer of the desk has its own button for it, always in sight. */}
      {me.desk == null && (
        <ActButton
          path="/api/v1/auth/sign-out"
          input={{}}
          onDone={() => void navigate({ to: '/' })}
        >
          {accountPage.signOut}
        </ActButton>
      )}
    </Opens>
  );
}

/**
 * The menu of whoever works here: a few groups in one line, and the pages of each fold down from it.
 * On a phone and a small tablet it is under the page, in reach of the thumb.
 */
export function StaffBar({ me }: { me: Me }) {
  const messages = useMessages();
  const menu = menuFor(me, useHas());
  const { pathname } = useLocation();
  const here = pageAt(pathname);
  const line = useRef<HTMLElement>(null);
  const room = useRoom(
    line,
    menu.map(({ group }) => group),
  );
  const near = menu.slice(0, room === 'under' ? IN_REACH : room);
  const far = menu.slice(near.length);
  // Under the page there is no room for arrows, so all that they show is behind the button.
  const behind = room === 'under' ? menu.filter((one) => far.includes(one) || hasMore(one)) : far;
  const facts = { me, here };
  return (
    <>
      <nav
        ref={line}
        className={style['groups']}
        data-under={room === 'under' || undefined}
        aria-label={messages.menu}
      >
        {near.map((one) => (
          <div key={one.group} data-item={one.group}>
            {room === 'under' ? <ToGroup {...facts} one={one} /> : <Group {...facts} one={one} />}
          </div>
        ))}
        {behind.length > 0 && (
          <Opens
            key={pathname}
            label={messages.staffMenu.more}
            holdsHere={far.some(({ group }) => group === here?.group)}
          >
            {behind.map((one) => (
              <FoldedGroup key={one.group} {...facts} one={one} />
            ))}
          </Opens>
        )}
      </nav>
      <div className={style['end']}>
        <ToDecide />
        <Own me={me} />
        {me.desk != null && <Lock />}
      </div>
    </>
  );
}
