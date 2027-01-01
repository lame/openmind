import { Link, Outlet, useLocation, useNavigate } from '@tanstack/react-router';
import { Suspense, useEffect, useState } from 'react';
import type { Failure, Instance, Outcome } from '../api/client.ts';
import { useAside, useRead } from '../api/hooks.ts';
import { AskAgain } from '../features/sign-in/confirm.tsx';
import { useMessages } from '../i18n/context.ts';
import { type Destination, destinationsFor } from '../parts/destinations.ts';
import { useHas } from '../parts/has.ts';
import { useMe } from '../parts/me.ts';
import { OutagesAtWork } from '../parts/outages.tsx';
import { ToDestination } from '../parts/to-destination.tsx';
import { TryOut } from '../parts/try-out.tsx';
import { Links } from '../ui/links.tsx';
import { Guard } from '../ui/not-loaded.tsx';
import { AroundPagesProvider } from '../ui/page.tsx';
import { WordsProvider } from '../ui/words.ts';
import { useArrival } from './arrival.ts';
import { Branded } from './branded.tsx';
import { keepFocus, pageTaker, toPage } from './focus.ts';
import { useLiveUpdates } from './live-updates.ts';
import { useMoved } from './moved.ts';
import { MovedPage, MovingPage } from './moved-page.tsx';
import { useCountedBrowser } from './counted-browser.ts';
import { OlderBrowserLine, OlderBrowserPage } from './older-browser.tsx';
import { useStandingStill } from './standing.ts';
import { NeedsSecond, useStaffSide } from './staff-side.tsx';
import style from './shell.module.css';

/** Leads to what someone proposed, while it waits for an answer. */
function ToDecide() {
  const messages = useMessages();
  const { outcome } = useAside(true, '/api/v1/change-sets');
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  const open = items.filter(({ state }) => state === 'open').length;
  return open === 0 ? null : <Link to="/proposals">{messages.proposalsPage.link(open)}</Link>;
}

/** Where only the staff may go. Its words come with their screens, and nobody else loads them. */
function StaffMenu({ all }: { all: readonly Destination[] }) {
  return all
    .filter(({ group, key }) => group !== 'mine' && key !== 'proposals')
    .map((one) => <ToDestination key={one.key} one={one} />);
}

/** Where this person may go. */
function Menu() {
  const messages = useMessages();
  const me = useMe();
  const has = useHas();
  const { pathname, href } = useLocation();
  // The details of a page are on that page.
  const all = destinationsFor(me, has).filter((one) => one.under === undefined);
  const mine = all.filter(({ group }) => group === 'mine');
  // Where one arrives by itself, or already is.
  const isHere = ['/', '/sign-in', '/sign-in/return'].includes(pathname);
  return (
    <>
      {/* Without the texts of the staff, the links of everyone still stand. */}
      <Guard instead={() => null}>
        <Suspense fallback={null}>
          {(me?.permissions.length ?? 0) > 0 && <StaffMenu all={all} />}
          {me != null && <ToDecide />}
        </Suspense>
      </Guard>
      {mine
        .filter(({ key }) => key !== 'account')
        .map((one) => (
          <ToDestination key={one.key} one={one} />
        ))}
      {me === null && (
        <Link to="/sign-in" search={isHere ? {} : { to: href }}>
          {messages.signIn}
        </Link>
      )}
      {mine
        .filter(({ key }) => key === 'account')
        .map((one) => (
          <ToDestination key={one.key} one={one} />
        ))}
    </>
  );
}

/** The first stop of the keyboard, seen only there, so nobody has to go through the menu each time. */
function SkipMenu() {
  const messages = useMessages();
  return (
    <a
      href="#page"
      className={style['skip']}
      onClick={(event) => {
        // The address stays as it is: some pages read what is after the #.
        event.preventDefault();
        const main = document.querySelector('main');
        if (main !== null) {
          toPage(main);
        }
      }}
    >
      {messages.toContent}
    </a>
  );
}

const instanceOf = (outcome: Outcome<Instance> | undefined): Instance | undefined =>
  outcome?.type === 'ok' ? outcome.value : undefined;

const isMovingFailure = (failure: Failure | undefined): boolean =>
  failure?.type === 'problem' && failure.problem.code === 'moving';

function Bar({ instance }: { instance: Instance }) {
  const messages = useMessages();
  return (
    <header>
      <SkipMenu />
      {instance.features.includes('try_out') && <TryOut />}
      <Links
        label={messages.menu}
        folded={messages.menuButton}
        look={style['bar']}
        most={2}
        first={
          <Link to="/" className={style['home']}>
            {instance.name}
          </Link>
        }
      >
        <Menu />
      </Links>
    </header>
  );
}

/** Only for the staff. Without their texts the page goes on as it is. */
function AtWork() {
  const me = useMe();
  return (
    (me?.permissions.length ?? 0) > 0 && (
      <Guard instead={() => null}>
        <Suspense fallback={null}>
          <OutagesAtWork />
        </Suspense>
      </Guard>
    )
  );
}

function OldLine({ isMoving }: { isMoving: boolean }) {
  const messages = useMessages();
  return <p role="status">{isMoving ? messages.problems.moving : messages.outOfDate}</p>;
}

function Frame({
  outcome,
  isOld,
  failure,
  onPage,
}: {
  outcome: Outcome<Instance> | undefined;
  isOld: boolean;
  failure: Failure | undefined;
  onPage: (main: HTMLElement | null) => void;
}) {
  const messages = useMessages();
  const navigate = useNavigate();
  const { pathname, searchStr } = useLocation();
  const instance = instanceOf(outcome);
  return (
    <Branded color={instance?.brand.color}>
      <WordsProvider value={messages.words}>
        <AroundPagesProvider value={{ name: instance?.name ?? '', onPage }}>
          <AskAgain
            toSecond={() => {
              void navigate({
                to: '/staff-side',
                search: { to: `${pathname}${searchStr}` },
              });
            }}
          >
            {instance !== undefined && <Bar instance={instance} />}
            {instance?.connection === 'older' && <OlderBrowserLine />}
            <NeedsSecond />
            <AtWork />
            {isOld && <OldLine isMoving={isMovingFailure(failure)} />}
            <Suspense fallback={<p role="status">{messages.loading}</p>}>
              <Outlet />
            </Suspense>
          </AskAgain>
        </AroundPagesProvider>
      </WordsProvider>
    </Branded>
  );
}

/** Whoever wants no more emails must be able to say so with any browser. */
const isForAnyBrowser = (path: string): boolean => /^\/(stop|pause)\//.test(path);

/** What is around every screen. */
export function Shell() {
  useLiveUpdates();
  useArrival();
  useStaffSide();
  // It is read again with everything else, so it speaks for all.
  const { outcome, isOld, failure, again } = useRead('/api/instance');
  const isRefused = outcome?.type === 'problem' && outcome.problem.code === 'old_connection';
  useCountedBrowser(isRefused || outcome?.type === 'ok');
  const { pathname } = useLocation();
  const moved = useMoved();
  const isStanding = useStandingStill(outcome, again, moved === null);
  const [onPage] = useState(pageTaker);
  useEffect(() => keepFocus(document), []);
  if (moved !== null) {
    return <MovedPage moved={moved} />;
  }
  if (isStanding) {
    return <MovingPage />;
  }
  if (isRefused && !isForAnyBrowser(pathname)) {
    return <OlderBrowserPage />;
  }
  return <Frame outcome={outcome} isOld={isOld} failure={failure} onPage={onPage} />;
}
