import { Link } from '@tanstack/react-router';
import type { Outcome, Schemas } from '../../api/client.ts';
import { useAside, useRead } from '../../api/hooks.ts';
import { dayIn, timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { Favorites } from '../../parts/favorites.tsx';
import { useHas } from '../../parts/has.ts';
import { can, isDeskOnly, type Permission, useMe } from '../../parts/me.ts';
import { NotLiveYet } from '../../parts/not-live.tsx';
import { StartedList } from '../../parts/started-list.tsx';
import { OwnStudio, type Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Onward, Page, Section } from '../../ui/page.tsx';
import { useState } from 'react';

type Session = Schemas['OfficeSession'];

/** More than that is looked at on the page of the day. */
const MOST_NEXT = 4;

/** The page of one's own: what someone uses most, what waits for them, and what the day brings. */
export function StartPage() {
  const texts = useMessages().staffMenu;
  const me = useMe();
  const [studio, setStudio] = useState<string>();
  return (
    <Page title={texts.groups.home}>
      <NotLiveYet />
      <Favorites />
      {can(me, 'schedule.view') ? (
        <OwnStudio chosen={studio} onPick={setStudio}>
          {(one) => (
            <div key={one.studio_id}>
              <NeedsYou studio={one} />
              <NextToday studio={one} />
            </div>
          )}
        </OwnStudio>
      ) : (
        <NeedsYou />
      )}
      {!isDeskOnly(me) && <StartedList />}
    </Page>
  );
}

/** How many proposals, private sessions and classes wait, each only for who decides about it. */
function useWaiting(studio: Studio | undefined): readonly (number | undefined)[] {
  const me = useMe();
  const has = useHas();
  const studio_id = studio?.studio_id ?? '';
  const at = (permission: Permission) => studio !== undefined && can(me, permission, studio_id);
  const books = at('bookings.edit') && has.private === true;
  const plans = at('schedule.edit');
  const isOwnOpen = !isDeskOnly(me);
  const proposals = useAside(isOwnOpen, '/api/v1/change-sets').outcome;
  const requests = useAside(books, '/api/v1/appointments/requests', { studio_id }).outcome;
  const substitutes = useAside(plans, '/api/v1/substitutes', { studio_id }).outcome;
  return [
    isOwnOpen ? count(proposals, ({ items }) => items.filter(({ state }) => state === 'open')) : 0,
    books ? count(requests, ({ items }) => items) : 0,
    plans ? count(substitutes, ({ items }) => items) : 0,
    ...useToApprove(studio_id, studio !== undefined),
  ];
}

/** The same for what the team has done and someone has to agree to: weeks of hours, and posts. */
function useToApprove(studio_id: string, isHere: boolean): readonly (number | undefined)[] {
  const me = useMe();
  const isOwnOpen = !isDeskOnly(me);
  const hours =
    isOwnOpen && isHere && can(me, 'team.view', studio_id) && can(me, 'team.edit', studio_id);
  const posts = isOwnOpen && can(me, 'marketing.edit') && can(me, 'marketing.approve');
  const weeks = useAside(hours, '/api/v1/time-cards', { studio_id }).outcome;
  const asked = useAside(posts, '/api/v1/marketing/posts', { state: 'waiting_approval' }).outcome;
  return [
    hours ? count(weeks, ({ waiting }) => waiting) : 0,
    posts ? count(asked, ({ items }) => items) : 0,
  ];
}

function NeedsYou({ studio }: { studio?: Studio }) {
  const { staffMenu: texts, proposalsPage } = useMessages();
  const counts = useWaiting(studio);
  const [proposals = 0, requests = 0, substitutes = 0, ...toApprove] = counts;
  const search = studio === undefined ? {} : { studio: studio.studio_id };
  return (
    <Section title={texts.needsYou}>
      <List>
        {proposals > 0 && (
          <Item>
            <Link to="/proposals">{proposalsPage.link(proposals)}</Link>
          </Item>
        )}
        {requests > 0 && (
          <Item>
            <Link to="/private" search={search}>
              {texts.requests(requests)}
            </Link>
          </Item>
        )}
        {substitutes > 0 && (
          <Item>
            <Link to="/substitutes" search={search}>
              {texts.substitutes(substitutes)}
            </Link>
          </Item>
        )}
        <ToApprove counts={toApprove} search={search} />
      </List>
      {counts.every((one) => one === 0) && <Note>{texts.nothingNeeds}</Note>}
    </Section>
  );
}

function ToApprove({
  counts: [weeks = 0, posts = 0],
  search,
}: {
  counts: readonly (number | undefined)[];
  search: { studio?: string };
}) {
  const texts = useMessages().staffMenu;
  return (
    <>
      {weeks > 0 && (
        <Item>
          <Link to="/hours" search={{ ...search, view: 'team' }}>
            {texts.weeks(weeks)}
          </Link>
        </Item>
      )}
      {posts > 0 && (
        <Item>
          <Link to="/marketing/posts">{texts.posts(posts)}</Link>
        </Item>
      )}
    </>
  );
}

/** How many wait, or nothing while it is not known: then the page does not say that nothing waits. */
function count<T>(
  outcome: Outcome<T> | undefined,
  of: (value: T) => readonly unknown[],
): number | undefined {
  return outcome?.type === 'ok' ? of(outcome.value).length : undefined;
}

function NextToday({ studio }: { studio: Studio }) {
  const { staffMenu: texts, deskPage } = useMessages();
  const language = useLanguage();
  const { now } = usePlatform();
  const { nameOf } = useOffer();
  const me = useMe();
  const { studio_id } = studio;
  const seesAll = can(me, 'bookings.edit', studio_id);
  const day = dayIn(studio.time_zone, now());
  const reading = useRead('/api/v1/schedule/office', { studio_id, from: day, to: day });
  // As on the page of the day, where an instructor sees only their own.
  const isNext = ({ state, when, plan }: Session) =>
    state === 'open' &&
    new Date(when.ends_at) > now() &&
    (seesAll || plan.instructor_id === me?.person_id);
  return (
    <Section title={texts.today}>
      <Shown reading={reading}>
        {({ items }) => {
          const next = items.filter(isNext).slice(0, MOST_NEXT);
          return next.length === 0 ? (
            <Note>{seesAll ? deskPage.nothing : deskPage.nothingYours}</Note>
          ) : (
            <List>
              {next.map(({ session_id, when, service_id, booked, kept, plan }) => (
                <Item key={session_id}>
                  <Link to="/today" search={{ studio: studio_id, session: session_id }}>
                    {`${timeText(when.time, language)} ${nameOf(service_id)}`}
                  </Link>
                  <Note>
                    {deskPage.booked(booked - kept, plan.capacity + plan.online_capacity)}
                  </Note>
                </Item>
              ))}
            </List>
          );
        }}
      </Shown>
      <Onward>
        <Link to="/today" search={{ studio: studio_id }}>
          {texts.wholeDay}
        </Link>
      </Onward>
    </Section>
  );
}
