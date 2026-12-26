import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { amountOf, moneyText } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { Note, Row, Section } from '../../ui/page.tsx';

type Order = Schemas['OrderInfo'];

const PAY = '/api/v1/desk/sale/pay';
const WAYS = ['cash', 'check', 'external'] as const;

/** Notes how a sale was paid. Nothing is charged here. */
export function TakePayment({
  order,
  more,
  onPaid,
}: {
  order: Order;
  more?: ReactNode;
  onPaid: (order: Order) => void;
}) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const { order_id, total, currency } = order;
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
    <Section title={texts.toPay}>
      <ActForm
        path={PAY}
        submit={texts.took(moneyText(total, currency, language))}
        read={(typed) => ({
          order_id,
          payments: [{ with: wayOf(typed.text('with')), amount: total }],
        })}
        onDone={onPaid}
      >
        <SelectField
          name="with"
          label={texts.with}
          value="cash"
          choices={WAYS.map((way) => [way, texts.waysOf[way]])}
        />
      </ActForm>
      <Row>
        <InSeveralWays order={order} onPaid={onPaid} />
        {more}
      </Row>
    </Section>
  );
}

const wayOf = (text: string): Schemas['DeskTender'] => WAYS.find((way) => way === text) ?? 'cash';

const paidIn = (typed: Typed, currency: string) =>
  WAYS.filter((way) => typed.text(way) !== '').map((way) => ({
    with: way,
    amount: amountOf(typed.text(way), currency),
  }));

function InSeveralWays({ order, onPaid }: { order: Order; onPaid: (order: Order) => void }) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const { order_id, total, currency } = order;
  return (
    <OpenForm label={texts.several}>
      {(_, cancel) => (
        <ActForm
          path={PAY}
          submit={texts.took(moneyText(total, currency, language))}
          needs={(typed) => (paidIn(typed, currency).length === 0 ? WAYS : [])}
          misfits={(typed) =>
            paidIn(typed, currency)
              .filter(({ amount }) => amount === null || amount === 0)
              .map((one) => one.with)
          }
          marks={{ 'payments.amount': WAYS }}
          read={(typed) => ({
            order_id,
            payments: paidIn(typed, currency).map((one) => ({ ...one, amount: one.amount ?? 0 })),
          })}
          onDone={onPaid}
          more={cancel}
        >
          <Note>{texts.together(moneyText(total, currency, language))}</Note>
          {WAYS.map((way) => (
            <TextField key={way} name={way} label={texts.waysOf[way]} />
          ))}
        </ActForm>
      )}
    </OpenForm>
  );
}
