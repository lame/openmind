import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { Failure, Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { useOwnLanguage } from '../../parts/company.ts';
import { Failed } from '../../parts/form.tsx';
import { useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Input, Select } from '../../ui/field.tsx';
import { Alert, Button, Item, List, Note, Page } from '../../ui/page.tsx';

type Offer = Schemas['Offer'];
type Terms = Offer['terms'];
type Texts = Messages['shopPage'];

/** What a person can buy here by themselves. */
const BOUGHT_HERE: readonly Terms['type'][] = ['drop_in', 'pack', 'membership', 'course', 'retail'];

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
  const me = useMe();
  const [code, setCode] = useState('');
  return (
    <Shown reading={useRead('/api/v1/products', { studio_id: studioId })}>
      {({ items }) => {
        const offers = items.filter(({ terms }) => BOUGHT_HERE.includes(terms.type));
        return offers.length === 0 ? (
          <Note>{texts.nothing}</Note>
        ) : (
          <>
            {me !== null && (
              <Input name="code" value={code} label={haveOne} hint={haveOneHint} onType={setCode} />
            )}
            <List>
              {offers.map((offer) => (
                <OneOffer key={offer.product_id} offer={offer} place={{ studioId, code }} />
              ))}
            </List>
          </>
        );
      }}
    </Shown>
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

/** What someone gets, and what they agree to. */
function factsOf(terms: Terms, money: (amount: number) => string, texts: Texts): string[] {
  switch (terms.type) {
    case 'membership':
      return membershipFacts(terms, money, texts);
    case 'pack':
      return [texts.visits(terms.uses), lasting(terms.valid.lasts, texts)];
    case 'drop_in':
      return [texts.visits(1), lasting(terms.valid.lasts, texts)];
    case 'course':
    case 'retail':
    case 'gift_card':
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
    <Item actions={<Buy productId={offer.product_id} name={name} place={place} />}>
      <strong>{name}</strong> · {price}
      {copy?.summary != null && copy.summary !== '' && <p>{copy.summary}</p>}
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
    </Item>
  );
}

function Buy({ productId, name, place }: { productId: string; name: string; place: Place }) {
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
  return <BuyIt productId={productId} name={name} place={place} />;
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

function BuyIt({ productId, name, place }: { productId: string; name: string; place: Place }) {
  const texts = useMessages().shopPage;
  const { leave } = usePlatform();
  const { act, busy, failure } = useAct('/api/v1/checkout/start');
  const buy = async () => {
    const outcome = await act({
      studio_id: place.studioId,
      lines: [{ product_id: productId, quantity: 1, for_person_id: null }],
      code: place.code.trim() === '' ? null : place.code.trim(),
    });
    if (outcome.type === 'ok') {
      // That page may load a form of Stripe, and only a page that is loaded anew may.
      leave(`/pay/${outcome.value.order.order_id}`);
    }
  };
  const why = failure === undefined ? undefined : whyNot(failure, texts);
  return (
    <>
      <Button quiet busy={busy} said={texts.buyThis(name)} onPress={() => void buy()}>
        {texts.buy}
      </Button>
      {why === undefined ? <Failed failure={failure} /> : <Alert>{why}</Alert>}
    </>
  );
}
