import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Cents } from '../../domain/cents.ts';
import { dateText, momentText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';

type Payouts = Schemas['Payouts'];
type Odd = Payouts['to_look_at'][number];

/** What is in the account at Stripe, what it sent to the bank, and what to look at there. */
export function AtStripe({ merchant }: { merchant: string }) {
  const texts = useMessages().booksPage;
  const reading = useRead('/api/v1/money/payouts', { merchant_id: merchant });
  return (
    <Shown reading={reading}>
      {(payouts) => (
        <>
          {payouts.to_look_at.length > 0 && (
            <Section title={texts.look}>
              <Note>{texts.lookWhy}</Note>
              <List>
                {payouts.to_look_at.map((odd) => (
                  <OneOdd key={odd.reference} odd={odd} />
                ))}
              </List>
            </Section>
          )}
          <Section title={texts.stripe}>
            {payouts.read_until == null ? (
              <Note>{texts.noCards}</Note>
            ) : (
              <Balance payouts={payouts} readUntil={payouts.read_until} />
            )}
          </Section>
        </>
      )}
    </Shown>
  );
}

function Balance({ payouts, readUntil }: { payouts: Payouts; readUntil: string }) {
  const texts = useMessages().booksPage;
  const language = useLanguage();
  const priced = (amount: Cents) => moneyText(amount, payouts.currency, language);
  const { waiting, waiting_elsewhere, items, is_behind } = payouts;
  return (
    <>
      <p>{texts.waiting(priced(waiting), momentText(readUntil, language))}</p>
      {is_behind && <Note>{texts.behind}</Note>}
      {waiting_elsewhere !== 0 && <Note>{texts.elsewhere(priced(waiting_elsewhere))}</Note>}
      <h3>{texts.payouts}</h3>
      {items.length === 0 && <Note>{texts.noPayouts}</Note>}
      <List>
        {items.map(({ payout_id, amount, elsewhere, arrives_on, state }) => (
          <Item key={payout_id}>
            {`${priced(amount)} · ${texts.payoutStates[state](dateText(arrives_on, language))}`}
            {elsewhere !== 0 && <Note>{texts.elsewhere(priced(elsewhere))}</Note>}
          </Item>
        ))}
      </List>
    </>
  );
}

function OneOdd({ odd }: { odd: Odd }) {
  const texts = useMessages().booksPage;
  const language = useLanguage();
  const { reference, at, amount, currency, order_id } = odd;
  return (
    <Item>
      {[moneyText(amount, currency, language), momentText(at, language), reference].join(' · ')}
      <Note>{whatItIs(odd, texts.odd)}</Note>
      {order_id != null && (
        <Link to="/sales/$order" params={{ order: order_id }}>
          {texts.toSale}
        </Link>
      )}
    </Item>
  );
}

type OddTexts = ReturnType<typeof useMessages>['booksPage']['odd'];

function whatItIs({ kind, amount }: Odd, texts: OddTexts): string {
  if (kind === 'dispute') {
    return amount > 0 ? texts.disputeWon : texts.dispute;
  }
  if (kind === 'paid_back_there') {
    return amount > 0 ? texts.cameBack : texts.paid_back_there;
  }
  return texts.unknown;
}
