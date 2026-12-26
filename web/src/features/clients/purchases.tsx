import { Link } from '@tanstack/react-router';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { can, useMe } from '../../parts/me.ts';
import { OrderList } from '../../parts/order-item.tsx';
import { SEES_SALES } from '../../parts/rights.ts';
import { Shown } from '../../parts/shown.tsx';
import { Note, Row, Section } from '../../ui/page.tsx';

/** What a client bought, for who may see sales, and a way to sell them more, if they are not
 * archived. */
export function PurchasesOf({ person, isHere }: { person: string; isHere: boolean }) {
  const messages = useMessages();
  const me = useMe();
  if (!SEES_SALES.some((one) => can(me, one))) {
    return null;
  }
  return (
    <Section title={messages.salesPage.bought}>
      <Bought person={person} />
      {isHere && can(me, 'sales.create') && (
        <Row>
          <Link to="/sell" search={{ person }}>
            {messages.heldPage.sellTo}
          </Link>
        </Row>
      )}
    </Section>
  );
}

function Bought({ person }: { person: string }) {
  const texts = useMessages().salesPage;
  return (
    <Shown reading={useRead('/api/v1/people/orders', { person_id: person })}>
      {({ items }) =>
        items.length === 0 ? <Note>{texts.boughtNothing}</Note> : <OrderList orders={items} />
      }
    </Shown>
  );
}
