import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { OrderList } from '../../parts/order-item.tsx';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Note, Page, Row, Section } from '../../ui/page.tsx';
import { SEES_SALES } from '../../parts/rights.ts';

/** As many as the server sends at once. */
const PAGE = 50;
const PAGE_OWED = 100;

export interface SalesPlace {
  readonly studio?: string | undefined;
  /** Only sales with a lower number than this. */
  readonly below?: number | undefined;
}

/** What clients owe, and what was sold, the newest first. */
export function SalesPage({
  place,
  onGo,
}: {
  place: SalesPlace;
  onGo: (place: SalesPlace) => void;
}) {
  const messages = useMessages();
  const texts = messages.salesPage;
  const { drawer } = messages.booksPage;
  return (
    <Page title={texts.title}>
      <OpenStudio
        chosen={place.studio}
        may={SEES_SALES}
        alsoClosed
        onPick={(studio) => {
          onGo({ studio });
        }}
      >
        {({ studio_id }) => (
          <>
            <Row>
              <Link to="/cash" search={{ studio: studio_id }}>
                {drawer}
              </Link>
            </Row>
            {place.below === undefined && <Owed key={studio_id} studioId={studio_id} />}
            <Sold
              studioId={studio_id}
              below={place.below}
              onBelow={(below) => {
                onGo({ studio: studio_id, below });
              }}
            />
          </>
        )}
      </OpenStudio>
    </Page>
  );
}

function Owed({ studioId }: { studioId: string }) {
  const texts = useMessages().salesPage;
  const [above, setAbove] = useState<number>();
  const asked = { studio_id: studioId, ...(above !== undefined && { above }) };
  const reading = useRead('/api/v1/desk/owed', asked);
  return (
    <Shown isQuiet reading={reading}>
      {({ items }) =>
        (items.length > 0 || above !== undefined) && (
          <Section title={texts.owed}>
            <OrderList orders={items} />
            <Row>
              {above !== undefined && (
                <Button
                  quiet
                  onPress={() => {
                    setAbove(undefined);
                  }}
                >
                  {texts.oldest}
                </Button>
              )}
              {items.length === PAGE_OWED && (
                <Button
                  quiet
                  onPress={() => {
                    setAbove(items.at(-1)?.number);
                  }}
                >
                  {texts.newer}
                </Button>
              )}
            </Row>
          </Section>
        )
      }
    </Shown>
  );
}

function Sold({
  studioId,
  below,
  onBelow,
}: {
  studioId: string;
  below: number | undefined;
  onBelow: (below: number | undefined) => void;
}) {
  const texts = useMessages().salesPage;
  const asked = { studio_id: studioId, ...(below !== undefined && { below }) };
  const reading = useRead('/api/v1/desk/sales', asked);
  return (
    <Section title={texts.sold}>
      <Shown reading={reading}>
        {({ items }) => {
          const last = items.at(-1);
          return (
            <>
              {items.length === 0 ? <Note>{texts.nothingSold}</Note> : <OrderList orders={items} />}
              <Row>
                {below !== undefined && (
                  <Button
                    quiet
                    onPress={() => {
                      onBelow(undefined);
                    }}
                  >
                    {texts.newest}
                  </Button>
                )}
                {last !== undefined && items.length === PAGE && (
                  <Button
                    quiet
                    onPress={() => {
                      onBelow(last.number);
                    }}
                  >
                    {texts.older}
                  </Button>
                )}
              </Row>
            </>
          );
        }}
      </Shown>
    </Section>
  );
}
