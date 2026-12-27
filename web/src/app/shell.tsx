import { Link, Outlet, useLocation, useNavigate } from '@tanstack/react-router';
import { useRead } from '../api/hooks.ts';
import { SEES_SALES } from '../parts/rights.ts';
import { AskAgain } from '../features/sign-in/confirm.tsx';
import { settingsFor } from '../features/settings/parts.ts';
import { useMessages } from '../i18n/context.ts';
import { useOffer } from '../parts/company.ts';
import { can, canFor, useMe } from '../parts/me.ts';
import { useArrival } from './arrival.ts';
import { Branded } from './branded.tsx';
import { useLiveUpdates } from './live-updates.ts';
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

/** Clients, tasks, hours and marketing. */
function ToWork() {
  const { clientsPage, boardPage, timePage, staffPayPage, marketingPage } = useMessages();
  const me = useMe();
  return (
    <>
      {can(me, 'people.view') && <Link to="/clients">{clientsPage.title}</Link>}
      {can(me, 'tasks.edit') && <Link to="/board">{boardPage.title}</Link>}
      {(can(me, 'tasks.edit') || can(me, 'team.view')) && <Link to="/hours">{timePage.title}</Link>}
      {(can(me, 'tasks.edit') || can(me, 'pay.view')) && (
        <Link to="/staff-pay">{staffPayPage.title}</Link>
      )}
      {can(me, 'marketing.edit') && <Link to="/marketing">{marketingPage.title}</Link>}
    </>
  );
}

/** Where this person may go. */
function Menu() {
  const messages = useMessages();
  const me = useMe();
  const { pathname, href } = useLocation();
  // Where one arrives by itself, or already is.
  const isHere = ['/', '/sign-in', '/sign-in/return'].includes(pathname);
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
      <ToSales />
      <ToWork />
      {settingsFor(me).length > 0 && <Link to="/settings">{messages.settingsPage.title}</Link>}
      {me != null && <ToDecide />}
      {me != null && <Link to="/bookings">{messages.bookingPage.title}</Link>}
      <Link to="/prices">{messages.shopPage.title}</Link>
      {me === null && (
        <Link to="/sign-in" search={isHere ? {} : { to: href }}>
          {messages.signIn}
        </Link>
      )}
      {me != null && <Link to="/account">{messages.account}</Link>}
    </>
  );
}

/** What is around every screen. */
export function Shell() {
  const messages = useMessages();
  const navigate = useNavigate();
  useLiveUpdates();
  useArrival();
  // It is read again with everything else, so it speaks for all.
  const { outcome, isOld } = useRead('/api/instance');
  return (
    <Branded color={outcome?.type === 'ok' ? outcome.value.brand.color : undefined}>
      <AskAgain toAccount={() => void navigate({ to: '/account' })}>
        {outcome?.type === 'ok' && (
          <nav className={style['bar']} aria-label={messages.menu}>
            <Link to="/" className={style['home']}>
              {outcome.value.name}
            </Link>
            <Menu />
          </nav>
        )}
        {isOld && <p role="status">{messages.outOfDate}</p>}
        <Outlet />
      </AskAgain>
    </Branded>
  );
}
