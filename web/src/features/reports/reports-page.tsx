import { Link } from '@tanstack/react-router';
import { useEffect, useRef } from 'react';
import { useRead } from '../../api/hooks.ts';
import { dayIn } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Select } from '../../ui/field.tsx';
import { Note, Page, Row, Tabs } from '../../ui/page.tsx';
import { AttendanceReport } from './attendance.tsx';
import type { Around } from './facts.ts';
import { InstructorsReport } from './instructors.tsx';
import { People } from './people.tsx';
import { PeriodChoice } from './period.tsx';
import { daysOf, type ReportsPlace, tidy, VIEWS } from './place.ts';
import { StayReport } from './stay.tsx';

interface Facts {
  readonly place: ReportsPlace;
  readonly onGo: (place: ReportsPlace) => void;
}

/** How the studios are doing. */
export function ReportsPage({ place, onGo }: Facts) {
  const texts = useMessages().reportsPage;
  const me = useMe();
  const part =
    place.who === undefined ? texts.views[place.view ?? 'attendance'] : texts.who[place.who];
  // Among many open tabs, this one can be told from the others.
  useEffect(() => {
    const before = document.title;
    document.title = `${part} · ${texts.title}`;
    return () => {
      document.title = before;
    };
  }, [part, texts.title]);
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

function OfStudios({
  studios,
  place,
  onGo,
}: Facts & {
  studios: readonly { readonly studio_id: string; readonly name: string }[];
}) {
  const texts = useMessages().reportsPage;
  const me = useMe();
  const { now, timeZone } = usePlatform();
  const days = daysOf(place, dayIn(timeZone, now()));
  const chosen = studios.find(({ studio_id }) => studio_id === place.studio)?.studio_id;
  const around: Around = {
    place,
    days,
    asked: { ...days, ...(chosen !== undefined && { studio_id: chosen }) },
    seesNames: can(me, 'people.view', chosen),
    missesSome:
      chosen === undefined && !studios.every(({ studio_id }) => can(me, 'people.view', studio_id)),
  };
  const report = useRef<HTMLDivElement>(null);
  const listed = useRef(place.who);
  // Whoever comes back from a list left the link there, and with it the place of the keyboard.
  useEffect(() => {
    if (listed.current !== undefined && place.who === undefined) {
      report.current?.focus();
    }
    listed.current = place.who;
  }, [place.who]);
  if (place.who !== undefined) {
    return <People key={place.who} around={around} who={place.who} />;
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
    </div>
  );
}

function Report({ around }: { around: Around }) {
  const texts = useMessages().reportsPage;
  const { place } = around;
  const { view = 'attendance' } = place;
  return (
    <>
      <Tabs label={texts.which}>
        {VIEWS.map((one) => {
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
      {view === 'instructors' && <InstructorsReport around={around} />}
    </>
  );
}
