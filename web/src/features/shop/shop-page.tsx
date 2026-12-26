import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { Failure, Schemas } from '../../api/client.ts';
import { useAct, useRead, useReadIf } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import type { GiftAmounts } from '../../domain/gift.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { broughtCode, keepCode } from '../../parts/brought-code.ts';
import { useOwnLanguage } from '../../parts/company.ts';
import { creditAt } from '../../parts/credit.tsx';
import { Failed } from '../../parts/form.tsx';
import { ChooseAmount } from '../../parts/gift-cards.tsx';
import { useMe } from '../../parts/me.ts';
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
  onStudio,
}: {
  studio: string | undefined;
  onStudio: (studio: string) => void;
}) {
  const texts = useMessages().shopPage;
  const studios = useRead('/api/v1/studios');
  return (
    <Page title={texts.title}>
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
              <Offers studioId={here.studio_id} />
            </>
          );
        }}
      </Shown>
    </Page>
  );
}

function Offers({ studioId }: { studioId: string }) {
  const messages = useMessages();
  const texts = messages.shopPage;
  const { haveOne, haveOneHint } = messages.discountsPage;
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
  const place = { studioId, code, usesCredit: usesCredit && credit !== undefined };
  return (
    <Shown reading={useRead('/api/v1/products', { studio_id: studioId })}>
      {({ items }) => {
        const offers = items.filter(({ terms }) => BOUGHT_HERE.includes(terms.type));
        return offers.length === 0 ? (
          <Note>{texts.nothing}</Note>
        ) : (
          <>
            {me !== null && (
              <Input
                name="code"
                value={code}
                label={haveOne}
                hint={
                  code !== '' && code === brought
                    ? `${messages.codesPage.fromLink} ${haveOneHint}`
                    : haveOneHint
                }
                onType={typeCode}
              />
            )}
            {credit !== undefined && <MyCredit credit={credit} onTick={setUsesCredit} />}
            {me === null && code !== '' && <Note>{messages.codesPage.filledIn(code)}</Note>}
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

const lasting = (lasts: Schemas['Lasts'], texts: Texts): string =>
  lasts.type === 'forever' ? '' : texts.goodFor(lasts.count, lasts.type);

function membershipFacts(
  terms: Extract<Terms, { type: 'membership' }>,
  money: (amount: number) => string,
  texts: Texts,
): string[] {
  const { uses, sign_up_fee, commitment } = terms;
  return [
    uses.type === 'count' ? texts.visitsEach(uses.count) : texts.unlimited,
    sign_up_fee > 0 ? texts.signUpFee(money(sign_up_fee)) : '',
    commitment == null ? '' : texts.stay(commitment),
  ];
}

/** Such as "$25.00, $50.00, $10.00 – $200.00". */
const amountsIn = ({ choices, custom }: GiftAmounts, money: (amount: number) => string): string =>
  [
    ...choices.map(money),
    ...(custom == null ? [] : [`${money(custom.least)} – ${money(custom.most)}`]),
  ].join(', ');

/** What someone gets, and what they agree to. */
function factsOf(terms: Terms, money: (amount: number) => string, texts: Texts): string[] {
  switch (terms.type) {
    case 'membership':
      return membershipFacts(terms, money, texts);
    case 'pack':
      return [texts.visits(terms.uses), lasting(terms.valid.lasts, texts)];
    case 'drop_in':
      return [texts.visits(1), lasting(terms.valid.lasts, texts)];
    case 'gift_card':
      return [amountsIn(terms, money), lasting(terms.lasts, texts)];
    case 'course':
    case 'retail':
    case 'fee':
    case 'rental':
      return [];
  }
}

/** What someone new pays, and what comes on top. */
function moreOf(offer: Offer, money: (amount: number) => string, texts: Texts): string[] {
  const { price, new_client_price, tax_mode, tax_rate_millionths, terms } = offer;
  const tax = tax_mode === 'exclusive' && tax_rate_millionths > 0 ? [texts.plusTax] : [];
  if (new_client_price == null) {
    return tax;
  }
  if (price == null) {
    return [texts.onlyNew, ...tax];
  }
  // Of a membership, someone new pays less for the first period only.
  const forNew = terms.type === 'membership' ? texts.forNewAtFirst : texts.forNew;
  return new_client_price < price ? [forNew(money(new_client_price)), ...tax] : tax;
}

function usePrice(offer: Offer) {
  const texts = useMessages().shopPage;
  const language = useLanguage();
  const { currency, terms } = offer;
  const money = (amount: number) => moneyText(amount, currency, language);
  const now = offer.price ?? offer.new_client_price;
  const every = terms.type === 'membership' ? texts.every(terms.every.type, terms.every.count) : '';
  return {
    money,
    price: now == null ? '' : `${money(now)} ${every}`.trim(),
    more: moreOf(offer, money, texts),
  };
}

/** Where it is bought, and the code that was typed. */
interface Place {
  readonly studioId: string;
  readonly code: string;
  readonly usesCredit: boolean;
}

function OneOffer({ offer, place }: { offer: Offer; place: Place }) {
  const texts = useMessages().shopPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const copy = inLanguage(offer.copy, language, own);
  const { money, price, more } = usePrice(offer);
  const facts = [...factsOf(offer.terms, money, texts), ...more].filter((fact) => fact !== '');
  const name = copy?.name ?? '';
  return (
    <Item actions={<Buy offer={offer} name={name} place={place} />}>
      <strong>{name}</strong>
      {price !== '' && ` · ${price}`}
      {copy?.summary != null && copy.summary !== '' && <p>{copy.summary}</p>}
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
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
  const buy = async (amount: number | null) => {
    const outcome = await acting.act({
      studio_id: place.studioId,
      lines: [{ product_id, quantity: 1, for_person_id: null, amount }],
      code: place.code.trim() === '' ? null : place.code.trim(),
      // Each period of a membership is charged to a card.
      use_credit: place.usesCredit && terms.type !== 'membership',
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
