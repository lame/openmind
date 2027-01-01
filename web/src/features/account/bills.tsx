import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, momentText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { useLineName } from '../../parts/order-lines.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';

/** Private sessions and classes that were had and are not paid yet, and fees. */
export function Bills() {
  const texts = useMessages().ownedPage;
  return (
    <Shown isQuiet reading={useRead('/api/v1/me/bills')}>
      {({ items }) =>
        items.length > 0 && (
          <Section title={texts.bills}>
            <List>
              {items.map((bill) => (
                <Bill key={bill.order.order_id} bill={bill} />
              ))}
            </List>
          </Section>
        )
      }
    </Shown>
  );
}

function Bill({ bill }: { bill: Schemas['Bill'] }) {
  const texts = useMessages().ownedPage;
  const language = useLanguage();
  const nameOf = useLineName();
  const { order_id, lines, total, currency, session_at, pay_by, time_zone } = bill.order;
  const facts = [
    session_at == null ? '' : texts.billOf(momentText(session_at, language, time_zone)),
    pay_by == null ? '' : texts.payBy(dateText(pay_by, language)),
    bill.by_card ? '' : texts.atStudio,
  ];
  return (
    <Item actions={bill.by_card && <PayNow order={order_id} />}>
      {`${lines.map(nameOf).join(', ')} · ${moneyText(total, currency, language)}`}
      <Note>{facts.filter((fact) => fact !== '').join(' · ')}</Note>
    </Item>
  );
}

/** Opens the bill for a card, and goes to where one pays. */
export function PayNow({ order }: { order: string }) {
  const texts = useMessages().ownedPage;
  const { leave } = usePlatform();
  return (
    <ActButton
      path="/api/v1/me/memberships/pay"
      input={{ order_id: order }}
      onDone={() => {
        leave(`/pay/${order}`);
      }}
    >
      {texts.payNow}
    </ActButton>
  );
}
