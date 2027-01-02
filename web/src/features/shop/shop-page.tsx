import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { Failure, Schemas } from '../../api/client.ts';
import { useAct, useRead, useReadIf } from '../../api/hooks.ts';
import { type Cents, ZERO } from '../../domain/cents.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { NotNow } from '../../parts/outages.tsx';
import type { Messages } from '../../i18n/messages.ts';
import { broughtCode, keepCode } from '../../parts/brought-code.ts';
import { creditAt } from '../../parts/credit.tsx';
import { Failed } from '../../parts/form.tsx';
import { ChooseAmount } from '../../parts/gift-cards.tsx';
import { useMe } from '../../parts/me.ts';
import { AboutOffer, useOfferName } from '../../parts/offers.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Input, Select, Tick } from '../../ui/field.tsx';
import { Alert, Button, Item, List, Note, Page } from '../../ui/page.tsx';

type Offer = Schemas['Offer'];
type Terms = Offer['terms'];
type Texts = Messages['shopPage'];

/** What a person can buy here by themselves. */
const BOUGHT_HERE: readonly Terms['type'][] = [
  'drop_in',
  'pack',
  'membership',
  'course',
  'retail',
  'gift_card',
];

export function ShopPage({
  studio,
  only,
  onStudio,
}: {
  studio: string | undefined;
  /** The products that fit what they want to book. Nothing means all. */
  only?: string | undefined;
  onStudio: (studio: string) => void;
}) {
  const { shopPage: texts, outages } = useMessages();
  const studios = useRead('/api/v1/studios');
  return (
    <Page title={texts.title}>
      <NotNow what="cards">{outages.buy}</NotNow>
      <Shown reading={studios}>
        {({ items }) => {
          const here = items.find((one) => one.studio_id === studio) ?? items[0];
          return here === undefined ? (
            <Note>{texts.nothing}</Note>
          ) : (
            <>
              {items.length > 1 && (
                <Select
                  name="studio"
                  label={texts.where}
                  value={here.studio_id}
                  choices={items.map(({ studio_id, name }) => [studio_id, name])}
                  onPick={onStudio}
                />
              )}
              <Offers studioId={here.studio_id} only={only?.split(' ')} />
            </>
          );
        }}
      </Shown>
    </Page>
  );
}

function Offers({ studioId, only }: { studioId: string; only: readonly string[] | undefined }) {
  const texts = useMessages().shopPage;
  const { kept } = usePlatform();
  const me = useMe();
  const [code, setCode] = useState(() => broughtCode(kept));
  const [brought] = useState(code);
  const typeCode = (typed: string) => {
    keepCode(kept, typed.trim());
    setCode(typed);
  };
  const [usesCredit, setUsesCredit] = useState(false);
  const mine = useReadIf(me !== null, '/api/v1/me/credit').outcome;
  const credit = mine?.type === 'ok' ? creditAt(mine.value.items, studioId) : undefined;
  const creditUsed = usesCredit ? credit?.left : undefined;
  return (
    <Shown reading={useRead('/api/v1/products', { studio_id: studioId })}>
      {({ items, takes_cards }) => {
        const place = {
          studioId,
          code,
          credit: creditUsed,
          takesCards: takes_cards,
        };
        const all = items.filter(({ terms }) => BOUGHT_HERE.includes(terms.type));
        const fitting = all.filter(({ product_id }) => only?.includes(product_id) === true);
        // An old link may name what is not sold any more.
        const offers = fitting.length > 0 ? fitting : all;
        return offers.length === 0 ? (
          <Note>{texts.nothing}</Note>
        ) : (
          <>
            {!takes_cards && <NoCards studioId={studioId} />}
            <MyCode code={code} brought={brought} onType={typeCode} />
            {credit !== undefined && <MyCredit credit={credit} onTick={setUsesCredit} />}
            {fitting.length > 0 && (
              <p>
                {texts.theseFit}{' '}
                <Link to="/prices" search={{ studio: studioId }}>
                  {texts.showAll}
                </Link>
              </p>
            )}
            <List>
              {offers.map((offer) => (
                <OneOffer key={offer.product_id} offer={offer} place={place} />
              ))}
            </List>
          </>
        );
      }}
    </Shown>
  );
}

/** A visitor only reads that it is filled in once they have signed in. */
function MyCode({
  code,
  brought,
  onType,
}: {
  code: string;
  /** The one that came with a link. */
  brought: string;
  onType: (code: string) => void;
}) {
  const { codesPage, discountsPage } = useMessages();
  const { haveOne, haveOneHint } = discountsPage;
  if (useMe() === null) {
    return code === '' ? null : <Note>{codesPage.filledIn(code)}</Note>;
  }
  const isBrought = code !== '' && code === brought;
  return (
    <Input
      name="code"
      value={code}
      label={haveOne}
      hint={isBrought ? `${codesPage.fromLink} ${haveOneHint}` : haveOneHint}
      onType={onType}
    />
  );
}

/** Said once, before anyone chooses something and finds out only then. */
function NoCards({ studioId }: { studioId: string }) {
  const texts = useMessages().shopPage;
  return (
    <p>
      {texts.noCards}{' '}
      {useMe() === null && (
        <>
          {texts.noCardsCode}{' '}
          <Link to="/sign-in" search={{ to: `/prices?studio=${studioId}` }}>
            {texts.signInForCode}
          </Link>
        </>
      )}
    </p>
  );
}

function MyCredit({
  credit,
  onTick,
}: {
  credit: Schemas['CreditInfo'];
  onTick: (isOn: boolean) => void;
}) {
  const texts = useMessages().creditPage;
  const left = moneyText(credit.left, credit.currency, useLanguage());
  return (
    <>
      <Tick name="use_credit" label={texts.pay(left)} on={false} onTick={onTick} />
      <Note>{texts.payHint}</Note>
    </>
  );
}

/** Where it is bought, and the code that was typed. */
interface Place {
  readonly studioId: string;
  readonly code: string;
  /** What they have, once they want to pay with it. */
  readonly credit: Cents | undefined;
  readonly takesCards: boolean;
}

/** Whether there is a way to get it here. Without cards, something else has to pay all of it. */
function canGet({ terms, price, new_client_price }: Offer, place: Place): boolean {
  if (place.takesCards) {
    return true;
  }
  // Each period of a membership is charged to a card, and no code pays for a gift card.
  if (terms.type === 'membership') {
    return false;
  }
  const isFree = price === 0 || new_client_price === 0;
  const hasCode = place.code.trim() !== '' && terms.type !== 'gift_card';
  // Tax may come on top, and then the server says that it is not enough.
  const isPaidByCredit = price != null && price <= (place.credit ?? ZERO);
  return isFree || hasCode || isPaidByCredit;
}

function OneOffer({ offer, place }: { offer: Offer; place: Place }) {
  const name = useOfferName()(offer);
  return (
    <Item
      actions={canGet(offer, place) ? <Buy offer={offer} name={name} place={place} /> : undefined}
    >
      <AboutOffer offer={offer} />
    </Item>
  );
}

interface Buying {
  readonly offer: Offer;
  readonly name: string;
  readonly place: Place;
}

function Buy(buying: Buying) {
  const { name, place } = buying;
  const texts = useMessages().shopPage;
  const me = useMe();
  if (me === null) {
    return (
      <Link
        to="/sign-in"
        search={{ to: `/prices?studio=${place.studioId}` }}
        aria-label={`${texts.signIn}: ${name}`}
      >
        {texts.signIn}
      </Link>
    );
  }
  return <BuyIt {...buying} />;
}

/** The fields that the server marks, in words. There is no form here in which to mark them. */
const whyNot = (failure: Failure, texts: Texts): string | undefined => {
  const fields = failure.type === 'problem' ? (failure.problem.fields ?? []) : [];
  const names = fields.map(({ field }) => field);
  if (names.includes('lines.product_id')) {
    return texts.notForYou;
  }
  return names.includes('lines.for_person_id') ? texts.hasIt : undefined;
};

function BuyIt({ offer, name, place }: Buying) {
  const texts = useMessages().shopPage;
  const { leave } = usePlatform();
  const acting = useAct('/api/v1/checkout/start');
  const { product_id, terms, currency } = offer;
  const buy = async (amount: Cents | null) => {
    const outcome = await acting.act({
      studio_id: place.studioId,
      lines: [{ product_id, quantity: 1, for_person_id: null, amount }],
      code: place.code.trim() === '' ? null : place.code.trim(),
      // Each period of a membership is charged to a card.
      use_credit: place.credit !== undefined && terms.type !== 'membership',
      booking_id: null,
      site_data: {},
    });
    if (outcome.type === 'ok') {
      // That page may load a form of Stripe, and only a page that is loaded anew may.
      leave(`/pay/${outcome.value.order.order_id}`);
    }
    return outcome.type === 'ok';
  };
  if (terms.type === 'gift_card') {
    return (
      <ChooseAmount
        name={name}
        terms={terms}
        currency={currency}
        submit={texts.buy}
        acting={acting}
        onAmount={buy}
      />
    );
  }
  const { failure } = acting;
  const why = failure === undefined ? undefined : whyNot(failure, texts);
  return (
    <>
      <Button quiet busy={acting.busy} said={texts.buyThis(name)} onPress={() => void buy(null)}>
        {texts.buy}
      </Button>
      {why === undefined ? <Failed failure={failure} /> : <Alert>{why}</Alert>}
    </>
  );
}
