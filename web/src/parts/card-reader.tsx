import { useQuery, useQueryClient } from '@tanstack/react-query';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useApi } from '../api/context.ts';
import { useRead } from '../api/hooks.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Alert, Note, Section } from '../ui/page.tsx';
import { ActButton, ActForm } from './act.tsx';
import { SelectField } from './form.tsx';

type Order = Schemas['OrderInfo'];
type AtReader = Schemas['AtReader'];
type Try = NonNullable<AtReader['payment']>;

const CHECK = '/api/v1/desk/reader/check';
/** Someone stands at the counter and waits, so this never becomes slower. */
const EVERY = 2_500;

const isAsking = (at: AtReader | undefined): boolean => at?.payment?.is_open === true;

/** The last try to pay this at a reader, asked again for as long as a card may still come. */
function useAtReader(order: Order, onPaid: (order: Order) => void) {
  const api = useApi();
  const queries = useQueryClient();
  const [wasSent, setWasSent] = useState(false);
  const { order_id } = order;
  const key = [CHECK, order_id];
  // Also when the page was opened again while the reader waits.
  const asks = wasSent || order.state === 'awaiting_payment';
  const { data } = useQuery({
    queryKey: key,
    enabled: asks,
    queryFn: async () => {
      const outcome = await api.act(CHECK, { order_id }, crypto.randomUUID());
      if (outcome.type !== 'ok') {
        // What was known stays, and it is asked again.
        throw new Error('Nothing was heard of the reader');
      }
      return outcome.value;
    },
    refetchInterval: ({ state }) =>
      state.data === undefined || isAsking(state.data) ? EVERY : false,
  });
  const latest = useRef(onPaid);
  useEffect(() => {
    latest.current = onPaid;
  });
  const paid = data?.order.state === 'paid' ? data.order : undefined;
  useEffect(() => {
    if (paid !== undefined) {
      void queries.invalidateQueries();
      latest.current(paid);
    }
  }, [paid, queries]);
  const hears = (at: AtReader) => {
    queries.setQueryData(key, at);
    setWasSent(true);
  };
  return { last: data?.payment ?? undefined, isUnknown: asks && data === undefined, hears };
}

/** The card reader of the desk, and below it every other way to pay, unless it asks for a card now. */
export function WithReader({
  order,
  onPaid,
  children,
}: {
  order: Order;
  onPaid: (order: Order) => void;
  children: ReactNode;
}) {
  const { last, isUnknown, hears } = useAtReader(order, onPaid);
  const texts = useMessages().readerPage;
  if (isUnknown) {
    // A card may be on its way, so no other way to pay is offered yet.
    return <Note>{texts.looks}</Note>;
  }
  if (last?.is_open === true) {
    return <Asking order={order} last={last} onStopped={hears} />;
  }
  return (
    <>
      <SendTo order={order} last={last} onSent={hears} />
      {children}
    </>
  );
}

function Asking({
  order: { order_id, total, currency },
  last: { reader_name, state, failure },
  onStopped,
}: {
  order: Order;
  last: Try;
  onStopped: (at: AtReader) => void;
}) {
  const texts = useMessages().readerPage;
  const price = moneyText(total, currency, useLanguage());
  const says: Readonly<Record<Try['state'], string>> = {
    starting: texts.begins(reader_name),
    needs_client: texts.asks(price, reader_name),
    cancelling: failure == null ? texts.stopping : `${texts.failures[failure]} ${texts.stopping}`,
    processing: texts.looks,
    uncertain: texts.looks,
    succeeded: texts.looks,
    failed: texts.looks,
    cancelled: texts.looks,
  };
  const canStop = state === 'starting' || state === 'needs_client';
  return (
    <Section title={texts.title}>
      <p role="status">{says[state]}</p>
      {canStop && (
        <ActButton path="/api/v1/desk/reader/stop" input={{ order_id }} onDone={onStopped}>
          {texts.stop}
        </ActButton>
      )}
    </Section>
  );
}

function SendTo({
  order,
  last,
  onSent,
}: {
  order: Order;
  last: Try | undefined;
  onSent: (at: AtReader) => void;
}) {
  const texts = useMessages().readerPage;
  const language = useLanguage();
  const { order_id, total, currency, studio_id } = order;
  const { outcome } = useRead('/api/v1/desk/readers', { studio_id });
  const readers = outcome?.type === 'ok' ? outcome.value.items : [];
  const [first] = readers;
  if (first === undefined) {
    return null;
  }
  return (
    <Section title={texts.title}>
      {last?.failure != null && <Alert>{texts.failures[last.failure]}</Alert>}
      <ActForm
        path="/api/v1/desk/reader/pay"
        submit={texts.send(moneyText(total, currency, language))}
        read={(typed) => ({
          order_id,
          reader_id: typed.text('reader_id') === '' ? first.reader_id : typed.text('reader_id'),
        })}
        onDone={onSent}
      >
        {readers.length > 1 ? (
          <SelectField
            name="reader_id"
            label={texts.which}
            value={first.reader_id}
            choices={readers.map(({ reader_id, name }) => [reader_id, name])}
          />
        ) : (
          <Note>{first.name}</Note>
        )}
      </ActForm>
    </Section>
  );
}
