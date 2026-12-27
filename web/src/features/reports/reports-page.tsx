import { Link } from '@tanstack/react-router';
import { useEffect, useRef } from 'react';
import { useRead } from '../../api/hooks.ts';
import { dayIn } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { can, type Permission, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Select } from '../../ui/field.tsx';
import { Note, Page, Row, Tabs } from '../../ui/page.tsx';
import { AttendanceReport } from './attendance.tsx';
import { EmailChoice } from './email.tsx';
import type { Around, OneStudio } from './facts.ts';
import { InstructorsReport } from './instructors.tsx';
import { Orders } from './orders.tsx';
import { People } from './people.tsx';
import { PeriodChoice } from './period.tsx';
import { daysOf, type ReportsPlace, tidy, type View, VIEWS } from './place.ts';
import { SalesReport } from './sales.tsx';
import { StayReport } from './stay.tsx';

interface Facts {
  readonly place: ReportsPlace;
  readonly onGo: (place: ReportsPlace) => void;
}

function titleOf(around: Around, texts: Messages['reportsPage']): string {
  const { who, orders } = around.place;
  if (who !== undefined) {
    return texts.who[who];
  }
  return orders === undefined ? texts.views[viewOf(around)] : texts.orders[orders];
}

/** How the studios are doing. */
export function ReportsPage({ place, onGo }: Facts) {
  const texts = useMessages().reportsPage;
  const me = useMe();
  return (
    <Page title={texts.title} wide>
      <Shown reading={useRead('/api/v1/places')}>
        {({ items }) => {
          // What happened in one that has closed still counts.
          const own = items
            .map(({ studio }) => studio)
            .filter(({ studio_id }) => can(me, 'reports.view', studio_id));
          return own.length === 0 ? (
            <Note>{texts.noStudio}</Note>
          ) : (
            <OfStudios studios={own} place={place} onGo={onGo} />
          );
        }}
      </Shown>
    </Page>
  );
}

/** Among many open tabs, this one can be told from the others. */
function useTitle(part: string) {
  const { title } = useMessages().reportsPage;
  useEffect(() => {
    const before = document.title;
    document.title = `${part} · ${title}`;
    return () => {
      document.title = before;
    };
  }, [part, title]);
}

/** Without the money, whoever may not see it gets the first one. */
const viewsFor = ({ seesMoney }: Around) => VIEWS.filter((one) => one !== 'sales' || seesMoney);
const viewOf = (around: Around): View =>
  viewsFor(around).find((one) => one === around.place.view) ?? 'attendance';

function OfStudios({ studios, place, onGo }: Facts & { studios: readonly OneStudio[] }) {
  const texts = useMessages().reportsPage;
  const me = useMe();
  const { now, timeZone } = usePlatform();
  const days = daysOf(place, dayIn(timeZone, now()));
  const chosen = studios.find(({ studio_id }) => studio_id === place.studio)?.studio_id;
  const misses = (permission: Permission): boolean =>
    chosen === undefined && !studios.every(({ studio_id }) => can(me, permission, studio_id));
  const around: Around = {
    place,
    days,
    asked: { ...days, ...(chosen !== undefined && { studio_id: chosen }) },
    seesNames: can(me, 'people.view', chosen),
    missesSome: misses('people.view'),
    seesMoney: can(me, 'money.view', chosen),
    missesMoney: misses('money.view'),
  };
  useTitle(titleOf(around, texts));
  const report = useRef<HTMLDivElement>(null);
  const list = place.who ?? place.orders;
  const listed = useRef(list);
  // Whoever comes back from a list left the link there, and with it the place of the keyboard.
  useEffect(() => {
    if (listed.current !== undefined && list === undefined) {
      report.current?.focus();
    }
    listed.current = list;
  }, [list]);
  if (place.who !== undefined) {
    return <People key={place.who} around={around} who={place.who} />;
  }
  if (place.orders !== undefined) {
    return <Orders key={place.orders} around={around} number={place.orders} />;
  }
  return (
    <div ref={report} role="group" aria-label={texts.title} tabIndex={-1}>
      {place.studio !== undefined && chosen === undefined && <Note>{texts.otherStudio}</Note>}
      <Row>
        {studios.length > 1 && (
          <Select
            key={chosen}
            name="studio"
            label={texts.studio}
            value={chosen ?? ''}
            choices={[
              ['', texts.allStudios],
              ...studios.map(({ studio_id, name }) => [studio_id, name] as const),
            ]}
            onPick={(studio) => {
              onGo(tidy({ ...place, studio: studio === '' ? undefined : studio }));
            }}
          />
        )}
        <PeriodChoice
          place={place}
          days={days}
          onPick={(picked) => {
            onGo(tidy({ ...place, from: undefined, until: undefined, ...picked }));
          }}
        />
      </Row>
      <Report around={around} />
      <EmailChoice studios={studios} />
    </div>
  );
}

function Report({ around }: { around: Around }) {
  const texts = useMessages().reportsPage;
  const { place } = around;
  const view = viewOf(around);
  return (
    <>
      <Tabs label={texts.which}>
        {viewsFor(around).map((one) => {
          const current = one === view ? 'page' : undefined;
          return (
            <Link
              key={one}
              to="/reports"
              search={tidy({ ...place, view: one })}
              aria-current={current}
              activeProps={{ 'aria-current': current }}
            >
              {texts.views[one]}
            </Link>
          );
        })}
      </Tabs>
      {view === 'attendance' && <AttendanceReport around={around} />}
      {view === 'stay' && <StayReport around={around} />}
      {view === 'sales' && <SalesReport around={around} />}
      {view === 'instructors' && <InstructorsReport around={around} />}
    </>
  );
}
