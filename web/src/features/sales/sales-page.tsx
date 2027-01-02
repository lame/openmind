import { Link } from '@tanstack/react-router';
import { useRead } from '../../api/hooks.ts';
import { dayIn } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { SEES_SALES } from '../../parts/rights.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Page, Row, Tabs } from '../../ui/page.tsx';
import { AllSales } from './all-sales.tsx';
import type { SalesPlace } from './place.ts';
import { SalesOfDay } from './sales-of-day.tsx';
import { PAGE_OWED, Unpaid } from './unpaid.tsx';

/** What was sold today, what is not paid yet, and everything else by its month or by a search. */
export function SalesPage({
  place,
  onGo,
}: {
  place: SalesPlace;
  onGo: (place: SalesPlace) => void;
}) {
  const messages = useMessages();
  return (
    <Page title={messages.salesPage.title}>
      <OpenStudio
        chosen={place.studio}
        may={SEES_SALES}
        alsoClosed
        onPick={(studio) => {
          onGo({ studio, show: place.show });
        }}
      >
        {({ studio_id, time_zone }) => (
          <OfStudio
            key={studio_id}
            studioId={studio_id}
            zone={time_zone}
            place={place}
            onGo={(more) => {
              onGo({ studio: studio_id, ...more });
            }}
          />
        )}
      </OpenStudio>
    </Page>
  );
}

function OfStudio({
  studioId,
  zone,
  place,
  onGo,
}: {
  studioId: string;
  zone: string;
  place: SalesPlace;
  onGo: (place: SalesPlace) => void;
}) {
  const { salesPage: texts, booksPage } = useMessages();
  const today = dayIn(zone, usePlatform().now());
  const { show, below } = place;
  const unpaid = useUnpaidCount(studioId);
  const tabs = [
    [undefined, texts.today],
    ['unpaid', unpaid === '' ? texts.unpaid : `${texts.unpaid} (${unpaid})`],
    ['all', texts.all],
  ] as const;
  return (
    <>
      <Tabs label={texts.title}>
        {tabs.map(([one, name]) => (
          <Link
            key={one ?? 'today'}
            to="/sales"
            search={{ studio: studioId, ...(one !== undefined && { show: one }) }}
            aria-current={one === show ? 'page' : undefined}
            activeProps={{ 'aria-current': one === show ? 'page' : undefined }}
          >
            {name}
          </Link>
        ))}
      </Tabs>
      {show === undefined && (
        <>
          <SalesOfDay
            studioId={studioId}
            day={today}
            today={today}
            below={below}
            onDay={(day) => {
              onGo({ show: 'all', day });
            }}
            onBelow={(number) => {
              onGo({ below: number });
            }}
          />
          <Row>
            <Link to="/cash" search={{ studio: studioId }}>
              {booksPage.drawer}
            </Link>
          </Row>
        </>
      )}
      {show === 'unpaid' && <Unpaid studioId={studioId} />}
      {show === 'all' && <AllSales studioId={studioId} place={place} today={today} onGo={onGo} />}
    </>
  );
}

/** How many wait to be paid, so that nobody has to look whether there are any. */
function useUnpaidCount(studio_id: string): string {
  const begun = useRead('/api/v1/desk/sales/unfinished', { studio_id });
  const owed = useRead('/api/v1/desk/owed', { studio_id });
  const all = [begun, owed].flatMap(({ outcome }) =>
    outcome?.type === 'ok' ? outcome.value.items : [],
  );
  const isMore = owed.outcome?.type === 'ok' && owed.outcome.value.items.length === PAGE_OWED;
  return all.length === 0 ? '' : `${String(all.length)}${isMore ? '+' : ''}`;
}
