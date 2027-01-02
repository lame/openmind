import type { ReactNode } from 'react';
import type { Schemas } from '../api/client.ts';
import { useReadIf } from '../api/hooks.ts';
import { type Cents, cents, ZERO } from '../domain/cents.ts';
import { amountOf, moneyText } from '../domain/money.ts';
import type { Typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from './act.tsx';
import { WithReader } from './card-reader.tsx';
import { creditAt } from './credit.tsx';
import { TextField } from './form.tsx';
import { Note, Row, Section } from '../ui/page.tsx';

type Order = Schemas['OrderInfo'];

const PAY = '/api/v1/desk/sale/pay';
const WAYS = ['cash', 'check', 'external', 'credit'] as const;
type Way = (typeof WAYS)[number];

/** What the buyer has to spend here. */
function useCreditOf({ buyer_id, studio_id }: Order): Cents {
  const person_id = buyer_id ?? '';
  const { outcome } = useReadIf(person_id !== '', '/api/v1/people/credit', { person_id });
  return outcome?.type === 'ok' ? (creditAt(outcome.value.items, studio_id)?.left ?? ZERO) : ZERO;
}

/** Credit is only a way to pay for who has enough of it. */
const waysWith = (credit: Cents, least: Cents): readonly Way[] =>
  WAYS.filter((way) => way !== 'credit' || credit >= least);

/** Takes a card at the reader, or notes how a sale was paid in another way. */
export function TakePayment({
  order,
  more,
  onPaid,
  onAsking,
}: {
  order: Order;
  more?: ReactNode;
  onPaid: (order: Order) => void;
  /** As with `WithReader`. */
  onAsking?: (isAsking: boolean) => void;
}) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const { order_id, total, currency } = order;
  const credit = useCreditOf(order);
  if (total === 0) {
    return (
      <Row>
        <ActButton path={PAY} input={{ order_id, payments: [] }} onDone={onPaid}>
          {texts.giveFree}
        </ActButton>
        {more}
      </Row>
    );
  }
  return (
    <WithReader order={order} onPaid={onPaid} onAsking={onAsking}>
      <Section title={texts.howPaid(moneyText(total, currency, language))}>
        <Row>
          {waysWith(credit, total).map((way) => (
            <ActButton
              key={way}
              path={PAY}
              input={{ order_id, payments: [{ with: way, amount: total }] }}
              onDone={onPaid}
            >
              {texts.waysOf[way]}
            </ActButton>
          ))}
        </Row>
        <Row>
          <InSeveralWays order={order} credit={credit} onPaid={onPaid} />
          {more}
        </Row>
      </Section>
    </WithReader>
  );
}

const paidIn = (typed: Typed, currency: string) =>
  WAYS.filter((way) => typed.text(way) !== '').map((way) => ({
    with: way,
    amount: amountOf(typed.text(way), currency),
  }));

function InSeveralWays({
  order,
  credit,
  onPaid,
}: {
  order: Order;
  credit: Cents;
  onPaid: (order: Order) => void;
}) {
  const messages = useMessages();
  const texts = messages.salesPage;
  const language = useLanguage();
  const ways = waysWith(credit, cents(1));
  const { order_id, total, currency } = order;
  return (
    <OpenForm label={texts.several}>
      {(_, cancel) => (
        <ActForm
          path={PAY}
          submit={texts.took(moneyText(total, currency, language))}
          isEither
          needs={(typed) => (paidIn(typed, currency).length === 0 ? ways : [])}
          misfits={(typed) =>
            paidIn(typed, currency)
              .filter(({ amount }) => amount === null || amount === 0)
              .map((one) => one.with)
          }
          marks={{ 'payments.amount': ways }}
          read={(typed) => ({
            order_id,
            payments: paidIn(typed, currency).map((one) => ({
              ...one,
              amount: one.amount ?? ZERO,
            })),
          })}
          onDone={onPaid}
          more={cancel}
        >
          <Note>{texts.together(moneyText(total, currency, language))}</Note>
          {ways.map((way) => (
            <TextField
              key={way}
              name={way}
              label={texts.waysOf[way]}
              hint={
                way === 'credit'
                  ? messages.creditPage.has(moneyText(credit, currency, language))
                  : undefined
              }
            />
          ))}
        </ActForm>
      )}
    </OpenForm>
  );
}
