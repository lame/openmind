import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActButton } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Select } from '../../ui/field.tsx';
import { Item, List, Note, Page } from '../../ui/page.tsx';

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
  const texts = useMessages().shopPage;
  return (
    <Shown reading={useRead('/api/v1/products')}>
      {({ items }) => {
        const offers = items.filter(({ terms }) => BOUGHT_HERE.includes(terms.type));
        return offers.length === 0 ? (
          <Note>{texts.nothing}</Note>
        ) : (
          <List>
            {offers.map((offer) => (
              <OneOffer key={offer.product_id} offer={offer} studioId={studioId} />
            ))}
          </List>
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

function usePrice({ price, new_client_price, currency, tax_mode, terms }: Offer) {
  const texts = useMessages().shopPage;
  const language = useLanguage();
  const money = (amount: number) => moneyText(amount, currency, language);
  const now = price ?? new_client_price;
  const every = terms.type === 'membership' ? texts.every(terms.every.type, terms.every.count) : '';
  const isLess = price != null && new_client_price != null && new_client_price < price;
  return {
    money,
    price: now == null ? '' : `${money(now)} ${every}`.trim(),
    more: [
      isLess ? texts.forNew(money(new_client_price)) : '',
      tax_mode === 'exclusive' ? texts.plusTax : '',
    ],
  };
}

function OneOffer({ offer, studioId }: { offer: Offer; studioId: string }) {
  const texts = useMessages().shopPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const copy = inLanguage(offer.copy, language, own);
  const { money, price, more } = usePrice(offer);
  const facts = [...factsOf(offer.terms, money, texts), ...more].filter((fact) => fact !== '');
  const name = copy?.name ?? '';
  return (
    <Item actions={<Buy productId={offer.product_id} name={name} studioId={studioId} />}>
      <strong>{name}</strong> · {price}
      {copy?.summary != null && copy.summary !== '' && <p>{copy.summary}</p>}
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
    </Item>
  );
}

function Buy({ productId, name, studioId }: { productId: string; name: string; studioId: string }) {
  const texts = useMessages().shopPage;
  const me = useMe();
  const { leave } = usePlatform();
  if (me === null) {
    return (
      <Link to="/sign-in" aria-label={`${texts.signIn}: ${name}`}>
        {texts.signIn}
      </Link>
    );
  }
  return (
    <ActButton
      path="/api/v1/checkout/start"
      input={{
        studio_id: studioId,
        lines: [{ product_id: productId, quantity: 1, for_person_id: null }],
      }}
      said={texts.buyThis(name)}
      // The page to pay in may load a form of Stripe, and only a page that is loaded anew may.
      onDone={({ order }) => {
        leave(`/pay/${order.order_id}`);
      }}
    >
      {texts.buy}
    </ActButton>
  );
}
