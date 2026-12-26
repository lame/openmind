import type { ReactNode } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { moneyText } from '../domain/money.ts';
import type { Typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Tick } from '../ui/field.tsx';
import { Note } from '../ui/page.tsx';
import { cardText } from './cards.ts';
import { Shown } from './shown.tsx';

type Terms = Schemas['FeeTerms'];

const YES = 'agrees_to_fees';

/** What they said yes to is what stood there. */
export type ReadYes = (typed: Typed) => Schemas['AgreedFees'] | null;

/** The fees of a studio, for the form in which someone books. */
export function WithFees({
  studioId,
  person,
  hasNoLimit,
  children,
}: {
  studioId: string;
  person: string;
  /** Whether a pass without a limit could pay. `undefined` if nobody knows. */
  hasNoLimit?: boolean;
  children: (line: ReactNode, readYes: ReadYes) => ReactNode;
}) {
  const reading = useRead('/api/v1/bookings/fees', { studio_id: studioId, person_id: person });
  return (
    <Shown reading={reading}>
      {(terms) =>
        canCost(terms, hasNoLimit)
          ? children(<FeeLine terms={terms} />, (typed) => (typed.isOn(YES) ? yesTo(terms) : null))
          : children(null, () => null)
      }
    </Shown>
  );
}

/** Before a late cancel: the fee for it. */
export function LateFee({ studioId, person }: { studioId: string; person: string }) {
  const texts = useMessages().bookingPage;
  const feeText = useFeeText();
  const reading = useRead('/api/v1/bookings/fees', { studio_id: studioId, person_id: person });
  return (
    <Shown reading={reading}>
      {(terms) =>
        terms.late_cancel != null && (
          <p>
            {texts.lateFee(feeText(terms.late_cancel, terms))} {feeFor(terms, texts)}
          </p>
        )
      }
    </Shown>
  );
}

const canCost = ({ late_cancel, no_show, fee_for }: Terms, hasNoLimit = true): boolean =>
  (late_cancel != null || no_show != null) && (fee_for === 'everyone' || hasNoLimit);

const yesTo = ({ late_cancel, no_show }: Terms): Schemas['AgreedFees'] => ({
  late_cancel: late_cancel ?? null,
  no_show: no_show ?? null,
});

const feeFor = ({ fee_for }: Terms, texts: { onlyNoLimit: string }): string =>
  fee_for === 'no_limit' ? texts.onlyNoLimit : '';

function useFeeText() {
  const language = useLanguage();
  return (amount: number, { currency }: Terms) => moneyText(amount, currency, language);
}

function FeeLine({ terms }: { terms: Terms }) {
  const texts = useMessages().bookingPage;
  const feeText = useFeeText();
  const { late_cancel, no_show, card } = terms;
  return (
    <>
      <Note>
        {late_cancel != null && texts.lateFee(feeText(late_cancel, terms))}{' '}
        {no_show != null && texts.missedFee(feeText(no_show, terms))} {feeFor(terms, texts)}{' '}
        {card == null && texts.feeIsBilled}
      </Note>
      {card != null && <Tick name={YES} label={texts.chargeFee(cardText(card))} on={false} />}
    </>
  );
}
