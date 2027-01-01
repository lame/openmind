import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { OrderList } from '../../parts/order-item.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Note, Row, Section } from '../../ui/page.tsx';

/** As many as the server sends at once. */
export const PAGE_OWED = 100;

type Order = Schemas['OrderInfo'];

/** Sales that someone began and left, and what clients owe. */
export function Unpaid({ studioId }: { studioId: string }) {
  const texts = useMessages().salesPage;
  const [above, setAbove] = useState<number>();
  const begun = useRead('/api/v1/desk/sales/unfinished', { studio_id: studioId });
  const owed = useRead('/api/v1/desk/owed', {
    studio_id: studioId,
    ...(above !== undefined && { above }),
  });
  const isNothingBegun = begun.outcome?.type === 'ok' && begun.outcome.value.items.length === 0;
  return (
    <>
      <Shown reading={begun}>
        {({ items }) =>
          items.length > 0 && (
            <Section title={texts.unfinished}>
              <Note>{texts.unfinishedWhy}</Note>
              <OrderList orders={items} />
            </Section>
          )
        }
      </Shown>
      <Shown reading={owed}>
        {({ items }) =>
          items.length === 0 && above === undefined ? (
            isNothingBegun && <p>{texts.nothingUnpaid}</p>
          ) : (
            <Owed orders={items} above={above} onAbove={setAbove} />
          )
        }
      </Shown>
    </>
  );
}

function Owed({
  orders,
  above,
  onAbove,
}: {
  orders: readonly Order[];
  above: number | undefined;
  onAbove: (above: number | undefined) => void;
}) {
  const texts = useMessages().salesPage;
  return (
    <Section title={texts.owed}>
      <OrderList orders={orders} />
      <Row>
        {above !== undefined && (
          <Button
            quiet
            onPress={() => {
              onAbove(undefined);
            }}
          >
            {texts.oldest}
          </Button>
        )}
        {orders.length === PAGE_OWED && (
          <Button
            quiet
            onPress={() => {
              onAbove(orders.at(-1)?.number);
            }}
          >
            {texts.newer}
          </Button>
        )}
      </Row>
    </Section>
  );
}
