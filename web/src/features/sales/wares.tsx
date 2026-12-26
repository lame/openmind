import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { isCode, offOf } from '../../domain/discount.ts';
import { amountOf, amountText, moneyText } from '../../domain/money.ts';
import { fullName } from '../../domain/names.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { SelectField, TextField, useWrongIn } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Button, Item, List, Note, Section } from '../../ui/page.tsx';

type Offer = Schemas['Offer'];
type Client = Schemas['PersonRecord'];

/** How many of each product. */
export type Basket = ReadonlyMap<string, number>;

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

/** One more or one less of something. */
function changed(basket: Basket, product: string, by: 1 | -1): Basket {
  const count = (basket.get(product) ?? 0) + by;
  const others = [...basket].filter(([one]) => one !== product);
  if (count <= 0) {
    return new Map(others);
  }
  // What is in there already keeps its place.
  return basket.has(product)
    ? new Map([...basket].map(([one, had]) => [one, one === product ? count : had]))
    : new Map([...others, [product, count]]);
}

/** Its name, and what it costs today before tax. */
function useOfferText(): (offer: Offer) => { name: string; price: string } {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  return ({ copy, price, new_client_price, currency }) => {
    const money = (amount: number) => moneyText(amount, currency, language);
    const forNew = new_client_price == null ? [] : [texts.forNew(money(new_client_price))];
    const prices = [...(price == null ? [] : [money(price)]), ...forNew];
    return {
      name: inLanguage(copy, language, own)?.name ?? '',
      price: prices.length === 0 ? texts.onlyTagged : prices.join(' · '),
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
                      <Button
                        quiet
                        said={texts.addThis(name)}
                        onPress={() => {
                          onBasket((now) => changed(now, offer.product_id, 1));
                        }}
                      >
                        {texts.add}
                      </Button>
                    }
                  >
                    {name} · {price}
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

function Taken({ offers, ...picked }: Picked & { offers: readonly Offer[] }) {
  const texts = useMessages().salesPage;
  const textOf = useOfferText();
  const { basket, onBasket } = picked;
  // Something may have gone from the list meanwhile.
  const taken = [...basket].flatMap(([product, count]) => {
    const offer = offers.find(({ product_id }) => product_id === product);
    return offer === undefined ? [] : [{ offer, count }];
  });
  const [first] = taken;
  return (
    <Section title={texts.basket}>
      <List>
        {taken.map(({ offer, count }) => {
          const { name } = textOf(offer);
          return (
            <Item
              key={offer.product_id}
              actions={
                <Button
                  quiet
                  said={texts.lessThis(name)}
                  onPress={() => {
                    onBasket((now) => changed(now, offer.product_id, -1));
                  }}
                >
                  {texts.less}
                </Button>
              }
            >
              {count > 1 ? `${name} × ${count}` : name}
            </Item>
          );
        })}
      </List>
      {first === undefined ? (
        <Note>{texts.empty}</Note>
      ) : (
        <WorkOut
          {...picked}
          currency={first.offer.currency}
          lines={taken.map(({ offer, count }) => ({
            product_id: offer.product_id,
            quantity: count,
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

const tipOf = (typed: Typed, currency: string): number | null =>
  typed.text('tip') === '' ? 0 : amountOf(typed.text('tip'), currency);

/** Fields that hold what is no discount or no amount. */
const misfitsIn = (typed: Typed, currency: string): string[] => {
  const discount = typed.text('discount');
  return [
    ...(discount !== '' && discountOf(discount, currency) === null ? ['discount'] : []),
    ...(tipOf(typed, currency) === null ? ['tip'] : []),
  ];
};

function WorkOut({
  studioId,
  client,
  extra,
  onExtra,
  onStarted,
  currency,
  lines,
}: Picked & {
  currency: string;
  lines: readonly { product_id: string; quantity: number }[];
}) {
  const texts = useMessages().salesPage;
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
        tip: tipOf(typed, currency) ?? 0,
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
      <TextField
        name="discount"
        value={extra.discount}
        onType={(discount) => {
          onExtra((now) => ({ ...now, discount }));
        }}
        label={texts.discount(currency)}
        hint={texts.discountHint(amountText(500, currency))}
      />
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
  const notForThem = useWrongIn('lines.product_id') !== undefined;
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
