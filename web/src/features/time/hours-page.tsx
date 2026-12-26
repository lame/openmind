import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useMessages } from '../../i18n/context.ts';
import { can, useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Page, Tabs } from '../../ui/page.tsx';
import { TimeCard } from './card.tsx';
import { PayHours } from './pay.tsx';
import { type HoursPlace, tidy, type View, VIEWS } from './place.ts';
import { Team } from './team.tsx';

interface Facts {
  readonly place: HoursPlace;
  readonly onGo: (place: HoursPlace) => void;
}

/** What people worked outside of classes and the front desk. */
export function HoursPage({ place, onGo }: Facts) {
  const texts = useMessages().timePage;
  return (
    <Page title={texts.title}>
      <OpenStudio
        chosen={place.studio}
        may={['tasks.edit', 'team.view']}
        onPick={(studio) => {
          onGo(tidy({ studio, view: place.view }));
        }}
      >
        {(studio) => <OfStudio key={studio.studio_id} studio={studio} place={place} onGo={onGo} />}
      </OpenStudio>
    </Page>
  );
}

function OfStudio({
  studio: { studio_id, time_zone },
  place,
  onGo,
}: Facts & { studio: Schemas['StudioInfo'] }) {
  const me = useMe();
  const seesAll = can(me, 'team.view', studio_id);
  const view = seesAll ? (place.view ?? 'card') : 'card';
  const around = {
    studioId: studio_id,
    zone: time_zone,
    day: place.day ?? null,
    leads: can(me, 'team.edit', studio_id),
    go: (more: HoursPlace) => {
      onGo(tidy({ ...place, studio: studio_id, ...more }));
    },
  };
  return (
    <>
      {seesAll && <Views studioId={studio_id} place={place} view={view} />}
      {view === 'card' && <TimeCard {...around} person={place.person ?? null} />}
      {view === 'team' && <Team {...around} />}
      {view === 'pay' && <PayHours {...around} />}
    </>
  );
}

function Views({
  studioId,
  place: { day, person },
  view,
}: {
  studioId: string;
  place: HoursPlace;
  view: View;
}) {
  const texts = useMessages().timePage;
  // The card of someone else is a part of the team's hours.
  const open = view === 'card' && person !== undefined ? 'team' : view;
  return (
    <Tabs label={texts.which}>
      {VIEWS.map((one) => (
        <Link
          key={one}
          to="/hours"
          search={tidy({ studio: studioId, view: one, day })}
          aria-current={one === open ? 'page' : undefined}
          activeProps={{ 'aria-current': one === open ? 'page' : undefined }}
        >
          {texts.views[one]}
        </Link>
      ))}
    </Tabs>
  );
}
