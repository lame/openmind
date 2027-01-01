import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { type Cents, cents, ZERO } from '../../domain/cents.ts';
import { inLanguage } from '../../domain/copy.ts';
import { isCode, offOf } from '../../domain/discount.ts';
import { amountOf, amountText, moneyText } from '../../domain/money.ts';
import { fullName } from '../../domain/names.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { can, useMe } from '../../parts/me.ts';
import { SelectField, TextField, useWrongIn } from '../../parts/form.tsx';
import { ChooseAmount } from '../../parts/gift-cards.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Button, Item, List, Note, Section } from '../../ui/page.tsx';

type Offer = Schemas['Offer'];
type Client = Schemas['PersonRecord'];

interface Thing {
  readonly product: string;
  /** Of a gift card. Two of different worth are two things. */
  readonly amount: Cents | null;
}

/** How many of each. */
export type Basket = readonly (Thing & { readonly count: number })[];

/** What is typed for the discount and the tip. */
export interface Extra {
  readonly discount: string;
  readonly tip: string;
}

export interface Picked {
  readonly studioId: string;
  /** Nothing for someone who does not say who they are. */
  readonly client: Client | null;
  readonly basket: Basket;
  /** From the basket as it is by then, so that two quick presses both count. */
  readonly onBasket: (change: (basket: Basket) => Basket) => void;
  /** It stays when someone else buys, or when something is changed after all. */
  readonly extra: Extra;
  readonly onExtra: (change: (extra: Extra) => Extra) => void;
  readonly onStarted: (order: Schemas['OrderInfo']) => void;
}

/** One more or one less of something. What is in there already keeps its place. */
function changed(basket: Basket, { product, amount }: Thing, by: 1 | -1): Basket {
  const isIt = (one: Thing) => one.product === product && one.amount === amount;
  const now = basket.some(isIt) ? basket : [...basket, { product, amount, count: 0 }];
  return now
    .map((one) => (isIt(one) ? { ...one, count: one.count + by } : one))
    .filter(({ count }) => count > 0);
}

/** Its name, and what it costs today before tax. */
function useOfferText(): (offer: Offer) => { name: string; price: string } {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  return ({ copy, price, new_client_price, currency, terms }) => {
    const money = (amount: Cents) => moneyText(amount, currency, language);
    const forNew = new_client_price == null ? [] : [texts.forNew(money(new_client_price))];
    const isGift = terms.type === 'gift_card';
    const prices = [...(price == null ? [] : [money(price)]), ...forNew];
    return {
      name: inLanguage(copy, language, own)?.name ?? '',
      price: prices.length === 0 && !isGift ? texts.onlyTagged : prices.join(' · '),
    };
  };
}

/** What there is, and what they take. */
export function Wares(picked: Picked) {
  const texts = useMessages().salesPage;
  const textOf = useOfferText();
  const { studioId, onBasket } = picked;
  return (
    <Shown reading={useRead('/api/v1/desk/products', { studio_id: studioId })}>
      {({ items }) => (
        <>
          <Section title={texts.whatThereIs}>
            {items.length === 0 && <Note>{texts.nothingToSell}</Note>}
            <List>
              {items.map((offer) => {
                const { name, price } = textOf(offer);
                return (
                  <Item
                    key={offer.product_id}
                    actions={
                      <Add
                        offer={offer}
                        name={name}
                        onAdd={(amount) => {
                          onBasket((now) => changed(now, { product: offer.product_id, amount }, 1));
                        }}
                      />
                    }
                  >
                    {[name, price].filter((one) => one !== '').join(' · ')}
                  </Item>
                );
              })}
            </List>
          </Section>
          <Taken {...picked} offers={items} />
        </>
      )}
    </Shown>
  );
}

function Add({
  offer,
  name,
  onAdd,
}: {
  offer: Offer;
  name: string;
  onAdd: (amount: Cents | null) => void;
}) {
  const texts = useMessages().salesPage;
  const { terms, currency } = offer;
  return terms.type === 'gift_card' ? (
    <ChooseAmount
      name={name}
      terms={terms}
      currency={currency}
      submit={texts.add}
      onAmount={(amount) => {
        onAdd(amount);
        return true;
      }}
    />
  ) : (
    <Button
      quiet
      said={texts.addThis(name)}
      onPress={() => {
        onAdd(null);
      }}
    >
      {texts.add}
    </Button>
  );
}

function Taken({ offers, ...picked }: Picked & { offers: readonly Offer[] }) {
  const texts = useMessages().salesPage;
  const textOf = useOfferText();
  const language = useLanguage();
  const { basket, onBasket } = picked;
  // Something may have gone from the list meanwhile.
  const taken = basket.flatMap((one) => {
    const offer = offers.find(({ product_id }) => product_id === one.product);
    if (offer === undefined) {
      return [];
    }
    const worth = one.amount === null ? '' : moneyText(one.amount, offer.currency, language);
    return [{ ...one, offer, name: `${textOf(offer).name} ${worth}`.trim() }];
  });
  const [first] = taken;
  return (
    <Section title={texts.basket}>
      <List>
        {taken.map(({ product, amount, count, name }) => (
          <Item
            key={`${product} ${amount ?? ''}`}
            actions={
              <Button
                quiet
                said={texts.lessThis(name)}
                onPress={() => {
                  onBasket((now) => changed(now, { product, amount }, -1));
                }}
              >
                {texts.less}
              </Button>
            }
          >
            {count > 1 ? `${name} × ${count}` : name}
          </Item>
        ))}
      </List>
      {first === undefined ? (
        <Note>{texts.empty}</Note>
      ) : (
        <WorkOut
          {...picked}
          currency={first.offer.currency}
          lines={taken.map(({ product, amount, count }) => ({
            product_id: product,
            quantity: count,
            amount,
          }))}
        />
      )}
    </Section>
  );
}

/** "10%", "5.00" or a code. `null` for what is none of them. */
export function discountOf(text: string, currency: string): Schemas['SaleDiscount'] | null {
  return offOf(text, currency) ?? (isCode(text) ? { type: 'code', code: text } : null);
}

const tipOf = (typed: Typed, currency: string): Cents | null =>
  typed.text('tip') === '' ? ZERO : amountOf(typed.text('tip'), currency);

/** Fields that hold what is no discount or no amount. */
const misfitsIn = (typed: Typed, currency: string): string[] => {
  const discount = typed.text('discount');
  return [
    ...(discount !== '' && discountOf(discount, currency) === null ? ['discount'] : []),
    ...(tipOf(typed, currency) === null ? ['tip'] : []),
  ];
};

/** How much the desk takes off by itself. Whoever may take off more is told nothing. */
function useMostOff(studioId: string): string | undefined {
  const texts = useMessages().salesPage;
  const me = useMe();
  const { outcome } = useRead('/api/v1/studios/desk-rules', { studio_id: studioId });
  return outcome?.type !== 'ok' || can(me, 'passes.adjust', studioId)
    ? undefined
    : texts.mostOff(outcome.value.rules.discount_most / 100);
}

function DiscountField({ studioId, currency, extra, onExtra }: Picked & { currency: string }) {
  const texts = useMessages().salesPage;
  const hints = [texts.discountHint(amountText(cents(500), currency)), useMostOff(studioId)];
  return (
    <TextField
      name="discount"
      value={extra.discount}
      onType={(discount) => {
        onExtra((now) => ({ ...now, discount }));
      }}
      label={texts.discount(currency)}
      hint={hints.filter((one) => one !== undefined).join(' ')}
    />
  );
}

function WorkOut({
  currency,
  lines,
  ...picked
}: Picked & {
  currency: string;
  lines: readonly { product_id: string; quantity: number; amount: Cents | null }[];
}) {
  const texts = useMessages().salesPage;
  const { studioId, client, extra, onExtra, onStarted } = picked;
  return (
    <ActForm
      path="/api/v1/desk/sale/start"
      submit={texts.workOut}
      misfits={(typed) => misfitsIn(typed, currency)}
      read={(typed) => ({
        studio_id: studioId,
        buyer_id: client?.person_id ?? null,
        lines: lines.map((line) => ({ ...line, for_person_id: typed.maybe('for_person_id') })),
        discount: discountOf(typed.text('discount'), currency),
        tip: tipOf(typed, currency) ?? ZERO,
      })}
      onDone={onStarted}
    >
      {client !== null && client.dependents.length > 0 && (
        <SelectField
          name="for_person_id"
          label={texts.forWhom}
          value={client.person_id}
          choices={[
            [client.person_id, fullName(client.details)],
            ...client.dependents.map((one) => [one.person_id, fullName(one)] as const),
          ]}
        />
      )}
      <DiscountField {...picked} currency={currency} />
      <TextField
        name="tip"
        value={extra.tip}
        onType={(tip) => {
          onExtra((now) => ({ ...now, tip }));
        }}
        label={texts.tip(currency)}
      />
      <WhyNot isKnown={client !== null} />
    </ActForm>
  );
}

/** What the server marks on a line, in words. The lines have no fields of their own here. */
function WhyNot({ isKnown }: { isKnown: boolean }) {
  const messages = useMessages();
  const [texts, codes] = [messages.salesPage, messages.discountsPage];
  // The amounts of a gift card may have changed since the page was opened.
  const notForThem = [useWrongIn('lines.product_id'), useWrongIn('lines.amount')].some(
    (wrong) => wrong !== undefined,
  );
  const notHere = useWrongIn('buyer_id') !== undefined;
  const whoMissing = useWrongIn('lines.for_person_id') !== undefined && !notHere;
  const tooMany = [useWrongIn('lines.quantity'), useWrongIn('lines')].some(
    (wrong) => wrong !== undefined,
  );
  return (
    <>
      {notForThem && <Alert>{texts.notForThem}</Alert>}
      {notHere && <Alert>{isKnown ? texts.notHere : codes.needsClient}</Alert>}
      {whoMissing && <Alert>{texts.whoMissing}</Alert>}
      {tooMany && <Alert>{texts.tooMany}</Alert>}
    </>
  );
}
