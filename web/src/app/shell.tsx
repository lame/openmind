import { Link, Outlet, useLocation, useNavigate } from '@tanstack/react-router';
import { Suspense, useEffect, useState } from 'react';
import type { Failure, Instance, Outcome } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { SEES_SALES } from '../parts/rights.ts';
import { AskAgain } from '../features/sign-in/confirm.tsx';
import { settingsFor } from '../features/settings/parts.ts';
import { useMessages } from '../i18n/context.ts';
import { useOffer } from '../parts/company.ts';
import { can, canFor, isDeskOnly, useMe } from '../parts/me.ts';
import { OutagesAtWork } from '../parts/outages.tsx';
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
import { AtDesk, DeskGate } from './desk-gate.tsx';
import { useCountedBrowser } from './counted-browser.ts';
import { OlderBrowserLine, OlderBrowserPage } from './older-browser.tsx';
import { useStandingStill } from './standing.ts';
import { NeedsSecond, useStaffSide } from './staff-side.tsx';
import style from './shell.module.css';

/** Leads to what someone proposed, while it waits for an answer. */
function ToDecide() {
  const messages = useMessages();
  const { outcome } = useRead('/api/v1/change-sets');
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  const open = items.filter(({ state }) => state === 'open').length;
  return open === 0 ? null : <Link to="/proposals">{messages.proposalsPage.link(open)}</Link>;
}

/** Not shown where nobody gives private sessions. */
function ToPrivate() {
  const messages = useMessages();
  const { outcome } = useRead('/api/v1/appointments/options/office');
  const hasSome = outcome?.type === 'ok' && outcome.value.items.length > 0;
  return hasSome ? <Link to="/private">{messages.deskPage.private}</Link> : null;
}

/** Not shown where nothing is joined as a whole. */
function ToCourses() {
  const messages = useMessages();
  const { services } = useOffer();
  const hasSome = services.some(({ kind }) => kind === 'course' || kind === 'workshop');
  return hasSome ? <Link to="/courses">{messages.coursesPage.title}</Link> : null;
}

/**
 * A page that shows what comes from another address has rules of its own for that. They count from
 * when it is loaded, so the way there is a plain link.
 */
function ToAnew({ to, children }: { to: string; children: string }) {
  const { pathname } = useLocation();
  return (
    <a href={to} aria-current={pathname === to ? 'page' : undefined}>
      {children}
    </a>
  );
}

/** Videos and webinars, where the account for them is set up. */
function ToWatch() {
  const { videosPage, webinarsPage } = useMessages();
  const me = useMe();
  const { outcome } = useRead('/api/instance');
  const features = outcome?.type === 'ok' ? outcome.value.features : [];
  const isStaff = (me?.permissions.length ?? 0) > 0;
  return (
    <>
      {(features.includes('videos') || canFor(me, 'offer.edit', null)) && (
        <ToAnew to="/videos">{videosPage.title}</ToAnew>
      )}
      {features.includes('webinars') && !isStaff && (
        <Link to="/webinars">{webinarsPage.title}</Link>
      )}
    </>
  );
}

/** Selling at the desk, and what was sold. */
function ToSales() {
  const messages = useMessages();
  const texts = messages.salesPage;
  const me = useMe();
  return (
    <>
      {can(me, 'sales.create') && <Link to="/sell">{texts.sell}</Link>}
      {SEES_SALES.some((one) => can(me, one)) && <Link to="/sales">{texts.title}</Link>}
      {canFor(me, 'money.view', null) && <Link to="/books">{messages.booksPage.title}</Link>}
    </>
  );
}

/** Clients, tasks, hours, pay, reports and marketing. */
function ToWork() {
  const { clientsPage, boardPage, timePage, staffPayPage, marketingPage, reportsPage } =
    useMessages();
  const me = useMe();
  return (
    <>
      {can(me, 'people.view') && <Link to="/clients">{clientsPage.title}</Link>}
      {can(me, 'tasks.edit') && <Link to="/board">{boardPage.title}</Link>}
      {(can(me, 'tasks.edit') || can(me, 'team.view')) && <Link to="/hours">{timePage.title}</Link>}
      {((can(me, 'tasks.edit') && !isDeskOnly(me)) || can(me, 'pay.view')) && (
        <Link to="/staff-pay">{staffPayPage.title}</Link>
      )}
      {can(me, 'reports.view') && <Link to="/reports">{reportsPage.title}</Link>}
      {can(me, 'marketing.edit') && <Link to="/marketing">{marketingPage.title}</Link>}
    </>
  );
}

/** Where only the staff may go. Its words come with their screens, and nobody else loads them. */
function StaffMenu() {
  const messages = useMessages();
  const me = useMe();
  return (
    <>
      {can(me, 'schedule.view') && (
        <>
          <Link to="/today">{messages.deskPage.title}</Link>
          <ToPrivate />
          <Link to="/calendar">{messages.schedulePage.title}</Link>
          <Link to="/substitutes">{messages.substitutesPage.title}</Link>
          <ToCourses />
        </>
      )}
      {can(me, 'schedule.edit') && <Link to="/online">{messages.onlinePage.title}</Link>}
      <ToSales />
      <ToWork />
      {settingsFor(me).length > 0 && <Link to="/settings">{messages.settingsPage.title}</Link>}
    </>
  );
}

/** Where this person may go. */
function Menu() {
  const messages = useMessages();
  const me = useMe();
  const { pathname, href } = useLocation();
  // Where one arrives by itself, or already is.
  // At the desk, with a PIN alone, what is their own stays closed.
  const isOwnOpen = me != null && !isDeskOnly(me);
  const isHere = ['/', '/sign-in', '/sign-in/return'].includes(pathname);
  return (
    <>
      {/* Without the texts of the staff, the links of everyone still stand. */}
      <Guard instead={() => null}>
        <Suspense fallback={null}>
          {(me?.permissions.length ?? 0) > 0 && <StaffMenu />}
          {isOwnOpen && <ToDecide />}
        </Suspense>
      </Guard>
      {isOwnOpen && <Link to="/bookings">{messages.bookingPage.title}</Link>}
      <Link to="/prices">{messages.shopPage.title}</Link>
      <ToWatch />
      {me === null && (
        <Link to="/sign-in" search={isHere ? {} : { to: href }}>
          {messages.signIn}
        </Link>
      )}
      {isOwnOpen && <Link to="/account">{messages.account}</Link>}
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

/** Whoever wants no more emails must be able to say so with any browser. */
const isForAnyBrowser = (path: string): boolean => /^\/(stop|pause)\//.test(path);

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
          <DeskGate isOpen={instance?.desk_computer !== true || isForAnyBrowser(pathname)}>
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
              <AtDesk />
              <AtWork />
              {isOld && <OldLine isMoving={isMovingFailure(failure)} />}
              <Suspense fallback={<p role="status">{messages.loading}</p>}>
                <Outlet />
              </Suspense>
            </AskAgain>
          </DeskGate>
        </AroundPagesProvider>
      </WordsProvider>
    </Branded>
  );
}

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
