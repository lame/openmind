import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { can, useMe } from '../../parts/me.ts';
import { OrderLines } from '../../parts/order-lines.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Page, Section } from '../../ui/page.tsx';
import { Refunds } from './refund.tsx';
import { TakePayment } from './take-payment.tsx';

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
      {order.payments.length > 0 && <Payments order={order} />}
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
        <Link to="/clients/$person" params={{ person: buyer_id }}>
          {texts.toClient(name)}
        </Link>
      )}
    </>
  );
}

function ToPay({ order }: { order: Order }) {
  const texts = useMessages().salesPage;
  const { order_id, state } = order;
  // The bill of a membership is let go of where the membership is.
  const callOff = state === 'open' && (
    <ActButton path="/api/v1/desk/sale/drop" input={{ order_id }}>
      {texts.callOff}
    </ActButton>
  );
  return <TakePayment order={order} onPaid={() => undefined} more={callOff} />;
}

function Payments({ order }: { order: Order }) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  return (
    <Section title={texts.payments}>
      <List>
        {order.payments.map((one) => (
          <Item key={one.payment_id}>
            {`${texts.tenders[one.with]} · ${moneyText(one.amount, order.currency, language)}`}
          </Item>
        ))}
      </List>
    </Section>
  );
}
