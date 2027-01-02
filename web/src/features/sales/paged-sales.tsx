import type { Schemas } from '../../api/client.ts';
import type { Reading } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { OrderList } from '../../parts/order-item.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Note, Row } from '../../ui/page.tsx';

/** As many as the server sends at once. */
const PAGE = 50;

/** Sales, and a way to those after them. */
export function PagedSales({
  reading,
  nothing,
  below,
  onBelow,
}: {
  reading: Reading<Schemas['Orders']>;
  /** Said when there are none. */
  nothing: string;
  below: number | undefined;
  onBelow: (below: number | undefined) => void;
}) {
  const texts = useMessages().salesPage;
  return (
    <Shown reading={reading}>
      {({ items }) => {
        const last = items.at(-1);
        return (
          <>
            {items.length === 0 ? <Note>{nothing}</Note> : <OrderList orders={items} />}
            <Row>
              {below !== undefined && (
                <Button
                  quiet
                  onPress={() => {
                    onBelow(undefined);
                  }}
                >
                  {texts.newest}
                </Button>
              )}
              {last !== undefined && items.length === PAGE && (
                <Button
                  quiet
                  onPress={() => {
                    onBelow(last.number);
                  }}
                >
                  {texts.older}
                </Button>
              )}
            </Row>
          </>
        );
      }}
    </Shown>
  );
}
