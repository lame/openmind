import { Link } from '@tanstack/react-router';
import type { Schemas } from '../api/client.ts';
import { dateText, momentText } from '../domain/days.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Item, List, Note } from '../ui/page.tsx';
import { useLineName } from './order-lines.tsx';

type Order = Schemas['OrderInfo'];

/** Sales in short, each with a way to all of it. */
export function OrderList({ orders }: { orders: readonly Order[] }) {
  return (
    <List>
      {orders.map((order) => (
        <OneOrder key={order.order_id} order={order} />
      ))}
    </List>
  );
}

function OneOrder({ order }: { order: Order }) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const nameOf = useLineName();
  const { order_id, number, buyer_name, lines, total, currency, state, pay_by } = order;
  return (
    <Item>
      <Link to="/sales/$order" params={{ order: order_id }}>
        {texts.number(number)}
      </Link>
      {` · ${moneyText(total, currency, language)} · ${texts.states[state]}`}
      <Note>
        {[
          momentText(order.paid_at ?? order.created_at, language, order.time_zone),
          buyer_name ?? texts.noName,
          lines.map(nameOf).join(', '),
          ...(state === 'awaiting_payment' && pay_by != null
            ? [texts.payBy(dateText(pay_by, language))]
            : []),
        ].join(' · ')}
      </Note>
    </Item>
  );
}
