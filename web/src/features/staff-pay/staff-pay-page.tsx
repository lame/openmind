import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useMessages } from '../../i18n/context.ts';
import { can, useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Page, Tabs } from '../../ui/page.tsx';
import { OwnPay } from './own.tsx';
import { Period } from './period.tsx';
import { type PayPlace, tidy, type View, VIEWS } from './place.ts';
import { OneStatement } from './statement.tsx';
import { TermsOfAll } from './terms.tsx';

interface Facts {
  readonly place: PayPlace;
  readonly onGo: (place: PayPlace) => void;
}

/** What people who work here are paid. Everyone sees their own, and some look after that of all. */
export function StaffPayPage({ place, onGo }: Facts) {
  const texts = useMessages().staffPayPage;
  const seesAll = can(useMe(), 'pay.view');
  const view = seesAll ? (place.view ?? 'period') : 'own';
  return (
    <Page title={texts.title} part={seesAll ? texts.views[view] : undefined}>
      {seesAll && <Views place={place} view={view} />}
      {view === 'own' ? (
        <OwnPay />
      ) : (
        <OpenStudio
          chosen={place.studio}
          may={['pay.view']}
          alsoClosed
          onPick={(studio) => {
            onGo(tidy({ studio, view }));
          }}
        >
          {(studio) => (
            <OfStudio
              key={studio.studio_id}
              studio={studio}
              view={view}
              place={place}
              onGo={onGo}
            />
          )}
        </OpenStudio>
      )}
    </Page>
  );
}

function OfStudio({
  studio: { studio_id, time_zone },
  view,
  place,
  onGo,
}: Facts & { studio: Schemas['StudioInfo']; view: View }) {
  const { day, person, statement } = place;
  const around = {
    studioId: studio_id,
    zone: time_zone,
    edits: can(useMe(), 'pay.edit', studio_id),
    go: (more: PayPlace) => {
      onGo(tidy({ ...place, studio: studio_id, ...more }));
    },
  };
  if (view === 'terms') {
    return <TermsOfAll {...around} />;
  }
  return person === undefined || day === undefined ? (
    <Period {...around} day={day ?? null} />
  ) : (
    <OneStatement {...around} day={day} personId={person} statementId={statement ?? null} />
  );
}

function Views({ place: { studio, day }, view }: { place: PayPlace; view: View }) {
  const texts = useMessages().staffPayPage;
  return (
    <Tabs label={texts.which}>
      {VIEWS.map((one) => (
        <Link
          key={one}
          to="/staff-pay"
          search={tidy({ studio, view: one, day })}
          aria-current={one === view ? 'page' : undefined}
          activeProps={{ 'aria-current': one === view ? 'page' : undefined }}
        >
          {texts.views[one]}
        </Link>
      ))}
    </Tabs>
  );
}
