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
import { useOfferName, useUse } from './offers.tsx';
import { OrderLines } from './order-lines.tsx';
import { Shown } from './shown.tsx';
import { TakePayment } from './take-payment.tsx';

type Order = Schemas['OrderInfo'];
type Offer = Schemas['Offer'];

/** A visit that is still to be paid. */
interface ToPay {
  readonly booking_id: string;
  readonly service_id: string;
  readonly appointment_option_id?: string | null;
  /** It was on a day before today, which a membership that begins today does not pay for. */
  readonly isOfEarlier?: boolean;
}

interface For {
  readonly studio: string;
  readonly person: string;
  readonly name: string;
  /** What it pays for. Once it is sold, a visit of it is used for this. */
  readonly visit?: ToPay | undefined;
  /** They have a pass that may pay for it. */
  readonly hasPass?: boolean;
}

/** What lets someone into a class. */
const LETS_IN: readonly Offer['terms']['type'][] = ['drop_in', 'pack', 'membership'];

/**
 * Whether it may pay for this visit. Which services have a tag is not known here, so what is for a
 * tag stays. The server has the last word.
 */
const maySuit = ({ terms, coverage }: Offer, visit: ToPay, studio: string): boolean =>
  LETS_IN.includes(terms.type) &&
  !(terms.type === 'membership' && visit.isOfEarlier === true) &&
  coverage.some((line) => {
    const { service_id, service_tag_id, appointment_option_id: option, studio_id } = line;
    const isPrivate = visit.appointment_option_id != null;
    const isNamed = [service_id, service_tag_id, option].some((one) => one !== null);
    return (
      [null, visit.service_id].includes(service_id) &&
      [null, studio].includes(studio_id) &&
      (option === null || option === visit.appointment_option_id) &&
      (isNamed || !isPrivate)
    );
  });
/** A gift card needs an amount, and a fee and a room are never bought by themselves. */
const NOT_HERE: readonly Offer['terms']['type'][] = ['gift_card', 'fee', 'rental'];

/**
 * Takes what one thing costs, without leaving the page: what they take, and how they pay. What is
 * rarer is on the page for sales.
 */
export function QuickSale(facts: For) {
  const texts = useMessages().deskPage;
  const me = useMe();
  const { studio, visit, hasPass = false, name } = facts;
  const [isHeld, setIsHeld] = useState(false);
  const maySell = can(me, 'sales.create', studio);
  if (!maySell && !(visit !== undefined && hasPass)) {
    return null;
  }
  const label = visit === undefined ? texts.sellThem : texts.pay;
  return (
    <OpenForm label={label} said={`${label}: ${name}`} isShow isHeld={isHeld}>
      {(close, cancel) => (
        <Stack>
          <Steps {...facts} maySell={maySell} onDone={close} onAsking={setIsHeld} />
          <Row>{cancel}</Row>
        </Stack>
      )}
    </OpenForm>
  );
}

type Step = For & {
  readonly maySell: boolean;
  readonly onDone: () => void;
  readonly onAsking: (isAsking: boolean) => void;
};

function Steps(facts: Step) {
  const { deskPage: texts } = useMessages();
  const [order, setOrder] = useState<Order>();
  const { studio, person, visit, hasPass = false, maySell, onDone } = facts;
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
      {visit !== undefined && hasPass && (
        <Row>
          <ActButton
            path="/api/v1/desk/use-pass"
            input={{ studio_id: studio, booking_id: visit.booking_id, pass_id: null }}
            onDone={onDone}
          >
            {texts.useOne}
          </ActButton>
        </Row>
      )}
      {maySell && (
        <>
          <Note>{visit !== undefined && hasPass ? texts.orSell : texts.whatToSell}</Note>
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
  visit,
  onStarted,
}: For & { onStarted: (order: Order) => void }) {
  const { salesPage } = useMessages();
  const language = useLanguage();
  const nameOf = useOfferName();
  const textOf = useUse();
  // Everything that is offered for a visit fits it.
  const purposeOf = (offer: Offer) => (visit === undefined ? textOf(offer) : '');
  const fits = (offer: Offer) =>
    visit === undefined ? !NOT_HERE.includes(offer.terms.type) : maySuit(offer, visit, studio);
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
                {purposeOf(offer) !== '' && <Note>{purposeOf(offer)}</Note>}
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
  visit,
  order,
  onBack,
  onDone,
  onAsking,
}: Step & { order: Order; onBack: () => void }) {
  const { deskPage, salesPage } = useMessages();
  const [isPaid, setIsPaid] = useState(false);
  const using = useAct('/api/v1/desk/use-pass');
  const dropping = useAct('/api/v1/desk/sale/drop');
  const paid = async () => {
    setIsPaid(true);
    const used =
      visit === undefined ||
      (await using.act({ studio_id: studio, booking_id: visit.booking_id, pass_id: null })).type ===
        'ok';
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
  if (isPaid) {
    // Never again a way to pay, or they would pay twice.
    return (
      <>
        <OrderLines order={order} />
        {using.failure !== undefined && <Note urgent>{deskPage.notUsed}</Note>}
        <Failed failure={using.failure} />
        <Row>
          <Button quiet busy={using.busy} onPress={() => void paid()}>
            {deskPage.useNow}
          </Button>
        </Row>
      </>
    );
  }
  return (
    <>
      <OrderLines order={order} />
      <Failed failure={dropping.failure} />
      <TakePayment
        order={order}
        onPaid={() => void paid()}
        onAsking={onAsking}
        more={
          <Button quiet busy={dropping.busy} onPress={() => void back()}>
            {salesPage.change}
          </Button>
        }
      />
    </>
  );
}
