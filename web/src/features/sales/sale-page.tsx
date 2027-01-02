import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Cents } from '../../domain/cents.ts';
import { dateText, momentText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { can, useMe } from '../../parts/me.ts';
import { TextField } from '../../parts/form.tsx';
import { OrderLines } from '../../parts/order-lines.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Onward, Page, Section } from '../../ui/page.tsx';
import { Refunds } from './refund.tsx';
import { TakePayment } from '../../parts/take-payment.tsx';

type Order = Schemas['OrderInfo'];

/** One sale: what it was, how it was paid, and what went back. */
export function SalePage({ orderId }: { orderId: string }) {
  const texts = useMessages().salesPage;
  const reading = useRead('/api/v1/desk/sale', { order_id: orderId });
  const { outcome } = reading;
  return (
    <Page title={outcome?.type === 'ok' ? texts.number(outcome.value.number) : texts.title}>
      <Shown reading={reading}>{(order) => <Sale order={order} />}</Shown>
    </Page>
  );
}

function Sale({ order }: { order: Order }) {
  const me = useMe();
  const { studio_id, state, at_desk } = order;
  const isOpen = state === 'open' || state === 'awaiting_payment';
  return (
    <>
      <About order={order} seesClients={can(me, 'people.view')} />
      <OrderLines order={order} showsCodes={at_desk && can(me, 'sales.create', studio_id)} />
      {isOpen && can(me, 'sales.create', studio_id) && <ToPay order={order} />}
      {order.payments.length > 0 && (
        <Payments order={order} maySettle={can(me, 'money.refund', studio_id)} />
      )}
      <Refunds order={order} mayRefund={can(me, 'money.refund', studio_id)} />
    </>
  );
}

function About({ order, seesClients }: { order: Order; seesClients: boolean }) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const { state, buyer_id } = order;
  const name = order.buyer_name ?? texts.noName;
  const at = momentText(order.paid_at ?? order.created_at, language, order.time_zone);
  return (
    <>
      <p>{[texts.states[state], at, name].join(' · ')}</p>
      {buyer_id != null && seesClients && (
        <Onward>
          <Link to="/clients/$person" params={{ person: buyer_id }} search={{ part: 'purchases' }}>
            {texts.toClient(name)}
          </Link>
        </Onward>
      )}
      {order.brought_by != null && (
        <Brought by={order.brought_by} order={order} seesClients={seesClients} />
      )}
    </>
  );
}

/** Who gets credit for this sale, for when it has to be looked into. */
function Brought({
  by: { person_id, name, reward, state },
  order,
  seesClients,
}: {
  by: NonNullable<Order['brought_by']>;
  order: Order;
  seesClients: boolean;
}) {
  const texts = useMessages().referralsPage;
  const money = moneyText(reward, order.currency, useLanguage());
  const brought = texts.broughtBy(name);
  return (
    <p>
      {seesClients ? (
        <Link to="/clients/$person" params={{ person: person_id }}>
          {brought}
        </Link>
      ) : (
        brought
      )}{' '}
      · {texts.states[state](money)}
    </p>
  );
}

function ToPay({ order }: { order: Order }) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const { order_id, state, pay_by, at_desk } = order;
  // A bill is not called off, but let go of.
  const callOff = (state === 'open' || at_desk) && (
    <ActButton path="/api/v1/desk/sale/drop" input={{ order_id }}>
      {texts.callOff}
    </ActButton>
  );
  return (
    <>
      {pay_by != null && <Note>{texts.payBy(dateText(pay_by, language))}</Note>}
      <TakePayment order={order} onPaid={() => undefined} more={callOff} />
      <LetGo order={order} />
    </>
  );
}

/** For the bill of a session. That of a membership is let go of where the membership is. */
function LetGo({ order }: { order: Order }) {
  const texts = useMessages().salesPage;
  const me = useMe();
  const { order_id, state, session_at, studio_id } = order;
  const isBill = state === 'awaiting_payment' && session_at != null;
  if (!isBill || !can(me, 'passes.adjust', studio_id)) {
    return null;
  }
  return (
    <OpenForm label={texts.letGo} title={texts.letGo}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/desk/bill/let-go"
          submit={texts.letGo}
          read={() => ({ order_id })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.letGoWhy}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

function Payments({ order, maySettle }: { order: Order; maySettle: boolean }) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const money = (amount: Cents) => moneyText(amount, order.currency, language);
  return (
    <Section title={texts.payments}>
      <List>
        {order.payments.map((one) => (
          <Item
            key={one.payment_id}
            actions={one.stopped && maySettle && <Settle order={order} payment={one.payment_id} />}
          >
            {`${texts.tenders[one.with]} · ${money(one.amount)}`}
            {one.taken_back > 0 && <Note>{texts.takenBack(money(one.taken_back))}</Note>}
            {one.paid_back_there > 0 && (
              <Note>{texts.paidBackThere(money(one.paid_back_there))}</Note>
            )}
            {one.stopped && <Note>{texts.standsStill}</Note>}
          </Item>
        ))}
      </List>
      {order.still_booked > 0 && <Note>{texts.stillBooked(order.still_booked)}</Note>}
    </Section>
  );
}

/** For a client who made good what their bank took back. */
function Settle({ order: { order_id }, payment }: { order: Order; payment: string }) {
  const texts = useMessages().salesPage;
  return (
    <OpenForm label={texts.settle} title={texts.settle}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/money/dispute/settle"
          submit={texts.settle}
          needs={() => ['reason']}
          read={(typed) => ({ order_id, payment_id: payment, reason: typed.text('reason') })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.settleWhy}</Note>
          <TextField name="reason" label={texts.reason} />
        </ActForm>
      )}
    </OpenForm>
  );
}
