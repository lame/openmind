import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useAct, useRead } from '../api/hooks.ts';
import { ZERO } from '../domain/cents.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Button, List, Item, Note, Row, Stack } from '../ui/page.tsx';
import { ActButton, OpenForm } from './act.tsx';
import { Failed } from './form.tsx';
import { can, useMe } from './me.ts';
import { useOfferName } from './offers.tsx';
import { OrderLines } from './order-lines.tsx';
import { Shown } from './shown.tsx';
import { TakePayment } from './take-payment.tsx';

type Order = Schemas['OrderInfo'];
type Offer = Schemas['Offer'];

interface For {
  readonly studio: string;
  readonly person: string;
  readonly name: string;
  /** What it pays for. Once it is sold, a visit of it is used for this. */
  readonly booking?: string | undefined;
  /** They have a pass that may pay for it. */
  readonly hasPass?: boolean;
}

/** What lets someone into a class. */
const LETS_IN: readonly Offer['terms']['type'][] = ['drop_in', 'pack', 'membership'];
/** A gift card needs an amount, and a fee and a room are never bought by themselves. */
const NOT_HERE: readonly Offer['terms']['type'][] = ['gift_card', 'fee', 'rental'];

/**
 * Takes what one thing costs, without leaving the page: what they take, and how they pay. What is
 * rarer is on the page for sales.
 */
export function QuickSale(facts: For) {
  const texts = useMessages().deskPage;
  const me = useMe();
  const { studio, booking, hasPass = false, name } = facts;
  const maySell = can(me, 'sales.create', studio);
  if (!maySell && !(booking !== undefined && hasPass)) {
    return null;
  }
  const label = booking === undefined ? texts.sell : texts.pay;
  return (
    <OpenForm label={label} said={`${label}: ${name}`} isShow>
      {(close, cancel) => (
        <Stack>
          <Steps {...facts} maySell={maySell} onDone={close} />
          <Row>{cancel}</Row>
        </Stack>
      )}
    </OpenForm>
  );
}

type Step = For & { readonly maySell: boolean; readonly onDone: () => void };

function Steps(facts: Step) {
  const { deskPage: texts } = useMessages();
  const [order, setOrder] = useState<Order>();
  const { studio, person, booking, hasPass = false, maySell, onDone } = facts;
  if (order !== undefined) {
    return (
      <Paying
        {...facts}
        order={order}
        onBack={() => {
          setOrder(undefined);
        }}
      />
    );
  }
  return (
    <>
      {booking !== undefined && hasPass && (
        <Row>
          <ActButton
            path="/api/v1/desk/use-pass"
            input={{ studio_id: studio, booking_id: booking, pass_id: null }}
            onDone={onDone}
          >
            {texts.useOne}
          </ActButton>
        </Row>
      )}
      {maySell && (
        <>
          <Note>{booking !== undefined && hasPass ? texts.orSell : texts.whatToSell}</Note>
          <Choosing {...facts} onStarted={setOrder} />
          <Link to="/sell" search={{ studio, person }}>
            {texts.moreSale}
          </Link>
        </>
      )}
    </>
  );
}

function Choosing({
  studio,
  person,
  booking,
  onStarted,
}: For & { onStarted: (order: Order) => void }) {
  const { salesPage } = useMessages();
  const language = useLanguage();
  const nameOf = useOfferName();
  const fits = ({ terms }: Offer) =>
    booking === undefined ? !NOT_HERE.includes(terms.type) : LETS_IN.includes(terms.type);
  const priceOf = ({ price, new_client_price, currency }: Offer): string =>
    [
      price == null ? undefined : moneyText(price, currency, language),
      new_client_price == null
        ? undefined
        : salesPage.forNew(moneyText(new_client_price, currency, language)),
    ]
      .filter((one) => one !== undefined)
      .join(' · ') || salesPage.onlyTagged;
  return (
    <Shown reading={useRead('/api/v1/desk/products', { studio_id: studio })}>
      {({ items }) => {
        const offers = items.filter(fits);
        return offers.length === 0 ? (
          <Note>{salesPage.nothingToSell}</Note>
        ) : (
          <List>
            {offers.map((offer) => (
              <Item
                key={offer.product_id}
                actions={
                  <ActButton
                    path="/api/v1/desk/sale/start"
                    input={{
                      studio_id: studio,
                      buyer_id: person,
                      lines: [
                        {
                          product_id: offer.product_id,
                          quantity: 1,
                          amount: null,
                          for_person_id: null,
                        },
                      ],
                      discount: null,
                      tip: ZERO,
                    }}
                    said={`${priceOf(offer)}: ${nameOf(offer)}`}
                    onDone={onStarted}
                  >
                    {priceOf(offer)}
                  </ActButton>
                }
              >
                {nameOf(offer)}
              </Item>
            ))}
          </List>
        );
      }}
    </Shown>
  );
}

function Paying({
  studio,
  booking,
  order,
  onBack,
  onDone,
}: Step & { order: Order; onBack: () => void }) {
  const { salesPage } = useMessages();
  const using = useAct('/api/v1/desk/use-pass');
  const dropping = useAct('/api/v1/desk/sale/drop');
  const paid = async () => {
    const used =
      booking === undefined ||
      (await using.act({ studio_id: studio, booking_id: booking, pass_id: null })).type === 'ok';
    if (used) {
      onDone();
    }
  };
  const back = async () => {
    const outcome = await dropping.act({ order_id: order.order_id });
    if (outcome.type === 'ok') {
      onBack();
    }
  };
  return (
    <>
      <OrderLines order={order} />
      <Failed failure={using.failure ?? dropping.failure} />
      <TakePayment
        order={order}
        onPaid={() => void paid()}
        more={
          <Button quiet busy={dropping.busy} onPress={() => void back()}>
            {salesPage.change}
          </Button>
        }
      />
    </>
  );
}
