import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { nameOfRecord } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { useDeskHead } from '../../parts/desk-tabs.tsx';
import { Failed } from '../../parts/form.tsx';
import { OrderLines } from '../../parts/order-lines.tsx';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { PersonPicker } from '../../parts/person-picker.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Note, Page, Row, Section } from '../../ui/page.tsx';
import { TakePayment } from '../../parts/take-payment.tsx';
import { type Basket, type Extra, type Picked, Wares } from './wares.tsx';

type Order = Schemas['OrderInfo'];
type Client = Schemas['PersonRecord'];

/** Where it is sold, and to whom. */
export interface SellPlace {
  readonly studio?: string | undefined;
  readonly person?: string | undefined;
}

interface Going {
  readonly place: SellPlace;
  readonly onGo: (place: SellPlace) => void;
  readonly onPaid: (order: string) => void;
}

export function SellPage({ place, onGo, onPaid }: Going) {
  const texts = useMessages().salesPage;
  return (
    <Page title={texts.sell} head={useDeskHead()}>
      <OpenStudio
        chosen={place.studio}
        may={['sales.create']}
        onPick={(studio) => {
          onGo({ ...place, studio });
        }}
      >
        {({ studio_id }) => (
          <Counter
            key={studio_id}
            studioId={studio_id}
            person={place.person}
            onPerson={(person) => {
              onGo({ studio: studio_id, person });
            }}
            onPaid={onPaid}
          />
        )}
      </OpenStudio>
    </Page>
  );
}

interface AtCounter {
  readonly studioId: string;
  readonly person: string | undefined;
  readonly onPerson: (person: string | undefined) => void;
  readonly onPaid: (order: string) => void;
}

/** What was picked stays while the total is looked at, so something can still be changed. */
function Counter(facts: AtCounter) {
  const [basket, setBasket] = useState<Basket>([]);
  const [extra, setExtra] = useState<Extra>({ discount: '', tip: '' });
  const [order, setOrder] = useState<Order>();
  return order === undefined ? (
    <Picking
      {...facts}
      basket={basket}
      onBasket={setBasket}
      extra={extra}
      onExtra={setExtra}
      onStarted={setOrder}
    />
  ) : (
    <Paying
      order={order}
      onBack={() => {
        setOrder(undefined);
      }}
      onPaid={facts.onPaid}
    />
  );
}

function Paying({
  order,
  onBack,
  onPaid,
}: {
  order: Order;
  onBack: () => void;
  onPaid: (order: string) => void;
}) {
  const texts = useMessages().salesPage;
  const { act, busy, failure } = useAct('/api/v1/desk/sale/drop');
  const { order_id, buyer_name } = order;
  const back = async () => {
    const outcome = await act({ order_id });
    if (outcome.type === 'ok') {
      onBack();
    }
  };
  return (
    <>
      <p>{buyer_name ?? texts.noName}</p>
      <OrderLines order={order} />
      <TakePayment
        order={order}
        onPaid={() => {
          onPaid(order_id);
        }}
        more={
          <Button quiet busy={busy} onPress={() => void back()}>
            {texts.change}
          </Button>
        }
      />
      <Failed failure={failure} />
    </>
  );
}

function Picking({
  studioId,
  person,
  onPerson,
  ...picked
}: Omit<AtCounter, 'onPaid'> & Omit<Picked, 'client' | 'studioId'>) {
  const texts = useMessages().salesPage;
  if (person === undefined) {
    return (
      <>
        <Section title={texts.who}>
          <Note>{texts.nobody}</Note>
          <PersonPicker
            label={texts.findPerson}
            onPick={({ person_id }) => {
              onPerson(person_id);
            }}
          />
        </Section>
        <Wares {...picked} studioId={studioId} client={null} />
      </>
    );
  }
  return (
    <ForClient
      person={person}
      onOther={() => {
        onPerson(undefined);
      }}
    >
      {(client) => <Wares {...picked} studioId={studioId} client={client} />}
    </ForClient>
  );
}

function ForClient({
  person,
  onOther,
  children,
}: {
  person: string;
  onOther: () => void;
  children: (client: Client) => ReactNode;
}) {
  const texts = useMessages().salesPage;
  const other = (
    <Row>
      <Button quiet onPress={onOther}>
        {texts.other}
      </Button>
    </Row>
  );
  const reading = useRead('/api/v1/people/one', { person_id: person });
  return (
    <>
      <Section title={texts.who}>
        <Shown reading={reading}>{(client) => <strong>{nameOfRecord(client)}</strong>}</Shown>
        {other}
      </Section>
      {reading.outcome?.type === 'ok' && children(reading.outcome.value)}
    </>
  );
}
