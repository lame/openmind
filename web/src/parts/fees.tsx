import type { ReactNode } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import type { Cents } from '../domain/cents.ts';
import { moneyText } from '../domain/money.ts';
import type { Typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Tick } from '../ui/field.tsx';
import { Note } from '../ui/page.tsx';
import { cardText } from './cards.ts';
import { useLateTexts } from './late.ts';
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
  hint = '',
  children,
}: {
  studioId: string;
  person: string;
  /** Whether a pass without a limit could pay. `undefined` if nobody knows. */
  hasNoLimit?: boolean | undefined;
  /** Which bookings it is about, where that is not all of them. */
  hint?: string;
  children: (line: ReactNode, readYes: ReadYes) => ReactNode;
}) {
  const reading = useRead('/api/v1/bookings/fees', {
    studio_id: studioId,
    person_id: person,
    booking_id: null,
  });
  return (
    <Shown reading={reading}>
      {(terms) =>
        canCost(terms, hasNoLimit)
          ? children(<FeeLine terms={terms} hint={hint} />, (typed) =>
              // What is not ticked is a no, and takes an earlier yes back.
              typed.isOn(YES) ? yesTo(terms) : { late_cancel: null, no_show: null },
            )
          : children(null, () => null)
      }
    </Shown>
  );
}

/** Beside a button that asks for no yes, so a fee is always a bill. */
export function FeeNote({ studioId, person }: { studioId: string; person: string }) {
  const reading = useRead('/api/v1/bookings/fees', {
    studio_id: studioId,
    person_id: person,
    booking_id: null,
  });
  return (
    <Shown reading={reading} isQuiet>
      {(terms) => canCost(terms) && <FeeLine terms={{ ...terms, card: null }} hint="" />}
    </Shown>
  );
}

/** Before a late cancel: all that it costs. */
export function LateCancel({
  studioId,
  person,
  booking,
}: {
  studioId: string;
  person: string;
  booking: string;
}) {
  const texts = useMessages().bookingPage;
  const { costs } = useLateTexts();
  const reading = useRead('/api/v1/bookings/fees', {
    studio_id: studioId,
    person_id: person,
    booking_id: booking,
  });
  return (
    <Shown reading={reading}>
      {({ late }) => <p>{late == null ? texts.lateNow : costs(late, texts.lateNow)}</p>}
    </Shown>
  );
}

/** The same for staff, where it is late already. Nothing while it is free. */
export function LateAtDesk({ studioId, booking }: { studioId: string; booking: string }) {
  const texts = useMessages().bookingPage;
  const { costs } = useLateTexts();
  const reading = useRead('/api/v1/desk/late-cost', { studio_id: studioId, booking_id: booking });
  return (
    <Shown reading={reading} isQuiet>
      {({ late }) => late != null && <p>{costs(late, texts.lateNow)}</p>}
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
  return (amount: Cents, { currency }: Terms) => moneyText(amount, currency, language);
}

function FeeLine({ terms, hint }: { terms: Terms; hint: string }) {
  const texts = useMessages().bookingPage;
  const feeText = useFeeText();
  const { late_cancel, no_show, card, is_yours } = terms;
  return (
    <>
      <Note>
        {late_cancel != null && texts.lateFee(feeText(late_cancel, terms))}{' '}
        {no_show != null && texts.missedFee(feeText(no_show, terms))} {feeFor(terms, texts)} {hint}{' '}
        {card == null && (is_yours ? texts.feeIsBilled : texts.feeIsTheirs)}
      </Note>
      {card != null && <Tick name={YES} label={texts.chargeFee(cardText(card))} on={false} />}
    </>
  );
}
