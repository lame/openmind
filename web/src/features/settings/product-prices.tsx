import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { dateText, later, momentOn, onClock } from '../../domain/days.ts';
import { amountOf, moneyText } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { useTags } from '../../parts/tags.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note } from '../../ui/page.tsx';

type Product = Schemas['ProductInfo'];
type Price = Product['prices'][number];
type Audience = Price['audience'];

/** Days here are those of the seller, wherever the reader is. */
const startOf = (zone: string, day: string | null): string | null =>
  day === null ? null : momentOn(zone, { day, time: '00:00' });

function useAudience(): (audience: Audience) => string {
  const texts = useMessages().productsPage;
  const tags = useTags();
  return (audience) => {
    switch (audience.type) {
      case 'everyone':
        return texts.everyone;
      case 'new_clients':
        return texts.newClients;
      case 'tagged':
        return texts.tagged(tags.find(({ tag_id }) => tag_id === audience.tag_id)?.name ?? '…');
    }
  };
}

/** Such as "$90.00 · Everyone · from March 1, 2027". */
export function usePriceLine(zone: string): (price: Price, currency: string) => string {
  const texts = useMessages().productsPage;
  const language = useLanguage();
  const audienceText = useAudience();
  const { now } = usePlatform();
  const dayOf = (moment: number) => dateText(onClock(zone, new Date(moment)).day, language);
  return ({ amount, audience, from, until, label }, currency) => {
    const begins = new Date(from).getTime();
    return [
      moneyText(amount, currency, language),
      audienceText(audience),
      label ?? '',
      begins > now().getTime() ? texts.fromDay(dayOf(begins)) : '',
      // The end is the first moment without it, so the day of the moment before is the last.
      until == null ? '' : texts.untilDay(dayOf(new Date(until).getTime() - 1)),
    ]
      .filter((fact) => fact !== '')
      .join(' · ');
  };
}

const readAudience = (text: string): Audience =>
  text === 'everyone' || text === 'new_clients' ? { type: text } : { type: 'tagged', tag_id: text };

export function PricesOf({
  product,
  name,
  zone,
}: {
  product: Product;
  name: string;
  zone: string;
}) {
  const texts = useMessages().productsPage;
  const priceLine = usePriceLine(zone);
  return (
    <OpenForm label={texts.prices} said={texts.pricesOf(name)} title={texts.pricesOf(name)} isShow>
      {(_, close) => (
        <>
          <Note>{texts.pricesWhy}</Note>
          <List>
            {product.prices.map((price) => {
              const line = priceLine(price, product.currency);
              return (
                <Item
                  key={price.price_id}
                  actions={
                    <ActButton
                      path="/api/v1/prices/end"
                      input={{ price_id: price.price_id }}
                      said={texts.endThis(line)}
                    >
                      {texts.end}
                    </ActButton>
                  }
                >
                  {line}
                </Item>
              );
            })}
          </List>
          {/* A new form after each price, with nothing typed in it. */}
          <AddPrice
            key={product.prices.map(({ price_id }) => price_id).join(' ')}
            product={product}
            zone={zone}
          />
          {close}
        </>
      )}
    </OpenForm>
  );
}

/** The server refuses it by name. */
const NO_PRICE = cents(-1);

function AddPrice({ product, zone }: { product: Product; zone: string }) {
  const texts = useMessages().productsPage;
  const tags = useTags();
  const { now } = usePlatform();
  const today = onClock(zone, now()).day;
  const { product_id, currency } = product;
  const read = (typed: Typed) => {
    const [from, until] = [typed.maybe('from'), typed.maybe('until')];
    return {
      product_id,
      amount: amountOf(typed.text('amount'), currency) ?? NO_PRICE,
      audience: readAudience(typed.text('audience')),
      label: typed.text('label'),
      // Today has begun, and no price begins in the past.
      from: startOf(zone, from === today ? null : from),
      until: startOf(zone, until === null ? null : later(until, 1)),
    };
  };
  return (
    <ActForm
      path="/api/v1/prices/set"
      needs={() => ['amount']}
      misfits={(typed) => (amountOf(typed.text('amount'), currency) === null ? ['amount'] : [])}
      read={read}
      submit={texts.addPrice}
    >
      <TextField name="amount" label={texts.price(currency)} />
      <SelectField
        name="audience"
        label={texts.forWhom}
        value="everyone"
        choices={[
          ['everyone', texts.everyone],
          ['new_clients', texts.newClients],
          ...tags.map(({ tag_id, name }) => [tag_id, texts.tagged(name)] as const),
        ]}
      />
      <TextField name="label" label={texts.label} hint={texts.labelHint} />
      <TextField name="from" type="date" label={texts.from} hint={texts.fromHint} />
      <TextField name="until" type="date" label={texts.until} hint={texts.untilHint} />
    </ActForm>
  );
}
