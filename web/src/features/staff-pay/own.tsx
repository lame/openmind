import { useState } from 'react';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Note, Row, Section } from '../../ui/page.tsx';
import { Lines, Sums } from './lines.tsx';

/** The reader's own statements, once they are released. */
export function OwnPay() {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  const [before, setBefore] = useState<string | null>(null);
  return (
    <Shown reading={useRead('/api/v1/me/pay', { before })}>
      {({ items, older }) => (
        <>
          {items.length === 0 && <p>{texts.ownNothing}</p>}
          {items.map(({ statement_id, studio, from, until, currency, lines, ...sum }) => (
            <Section
              key={statement_id}
              title={`${texts.span(dateText(from, language), dateText(until, language))} · ${studio}`}
            >
              <Lines lines={lines} currency={currency} />
              <Sums sum={sum} currency={currency} />
            </Section>
          ))}
          {items.length > 0 && <Note>{texts.beforeTaxes}</Note>}
          <Row>
            {before !== null && (
              <Button
                quiet
                onPress={() => {
                  setBefore(null);
                }}
              >
                {texts.newest}
              </Button>
            )}
            {older != null && (
              <Button
                quiet
                onPress={() => {
                  setBefore(older);
                }}
              >
                {texts.older}
              </Button>
            )}
          </Row>
        </>
      )}
    </Shown>
  );
}
