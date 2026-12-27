import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { dayIn } from '../../domain/days.ts';
import { amountOf } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { SelectField, TextField } from '../../parts/form.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Select, Tick } from '../../ui/field.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { InLanguages, readCopies, untitled, useCopyLanguages } from '../../parts/copy-fields.tsx';
import { CoverageField, readCoverage } from './coverage.tsx';
import { DiscountCodes } from './discount-codes.tsx';
import { PricesOf, usePriceLine } from './product-prices.tsx';
import {
  changedTerms,
  type Kind,
  KINDS,
  lets,
  type Made,
  NEEDED,
  readTerms,
  TermsFields,
  termsMisfits,
} from './product-terms.tsx';
import { TaxRates } from './tax-rates.tsx';
import { ratesOn, TaxField } from './visit-prices.tsx';

type Product = Schemas['ProductInfo'];
type Seller = Schemas['Seller'];
type Levels = readonly Schemas['ClientLevelInfo'][];
type Rates = readonly Schemas['TaxRateInfo'][];

export function ProductSettings() {
  const texts = useMessages().productsPage;
  const me = useMe();
  // One list for the whole company, so who runs a single studio does not change it.
  const canSell = canFor(me, 'offer.edit', null);
  const canTax = canFor(me, 'money.edit', null);
  return canSell || canTax ? (
    <Selling canSell={canSell} canTax={canTax} />
  ) : (
    <Section title={texts.title}>
      <Note>{texts.companyOnly}</Note>
    </Section>
  );
}

function Selling({ canSell, canTax }: { canSell: boolean; canTax: boolean }) {
  return (
    <Shown reading={useRead('/api/v1/products/office')}>
      {({ items, sellers }) => (
        <>
          {canSell && <Sold products={items} sellers={sellers} />}
          {canSell && <DiscountCodes sellers={sellers} />}
          <TaxRates sellers={sellers} canEdit={canTax} />
        </>
      )}
    </Shown>
  );
}

function Sold({ products, sellers }: { products: readonly Product[]; sellers: readonly Seller[] }) {
  const texts = useMessages().productsPage;
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      {products.length === 0 && <Note>{texts.nothing}</Note>}
      <List>
        {products.map((product) => (
          <OneProduct
            key={product.product_id}
            product={product}
            seller={sellers.find(({ merchant_id }) => merchant_id === product.merchant_id)}
          />
        ))}
      </List>
      {sellers.length > 0 && (
        <OpenForm label={texts.add}>
          {(close, cancel) => <NewProduct sellers={sellers} onDone={close} cancel={cancel} />}
        </OpenForm>
      )}
    </Section>
  );
}

function OneProduct({ product, seller }: { product: Product; seller: Seller | undefined }) {
  const messages = useMessages();
  const texts = messages.productsPage;
  const zone = seller?.time_zone ?? 'UTC';
  const priceLine = usePriceLine(zone);
  const name = inLanguage(product.copy, useLanguage(), useOwnLanguage())?.name ?? '…';
  const { product_id, terms, prices, currency, on_sale } = product;
  const isGift = terms.type === 'gift_card';
  return (
    <Item
      actions={
        <>
          {!isGift && <PricesOf product={product} name={name} zone={zone} />}
          <OpenForm label={messages.settingsPage.change} title={name}>
            {(close, cancel) => (
              <ChangeProduct product={product} zone={zone} onDone={close} cancel={cancel} />
            )}
          </OpenForm>
          <OpenForm label={messages.remove} said={texts.removeThis(name)} title={name}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/products/archive"
                read={() => ({ product_id })}
                submit={messages.remove}
                onDone={close}
                more={cancel}
              >
                <p>{texts.removeWhy}</p>
              </ActForm>
            )}
          </OpenForm>
        </>
      }
    >
      {name}
      <Note>
        {[texts.kinds[terms.type], on_sale ? '' : texts.onlyDesk].filter(Boolean).join(' · ')}
      </Note>
      {prices.map((price) => (
        <Note key={price.price_id}>{priceLine(price, currency)}</Note>
      ))}
      {prices.length === 0 && !isGift && <Note>{texts.noPrice}</Note>}
    </Item>
  );
}

const COPY = 'copy';
const inCopy = (languages: readonly string[]) => ({ path: COPY, languages, title: 'name' });
const readCopy = (typed: Typed, languages: readonly string[]) =>
  readCopies(typed, inCopy(languages), (text) => ({
    name: text('name'),
    summary: text('summary'),
  }));
const unnamed = (typed: Typed, languages: readonly string[]): string[] =>
  untitled(typed, inCopy(languages), (fields) => [`${fields}.summary`]);

function CopyFields({
  languages,
  now = {},
}: {
  languages: readonly string[];
  now?: Product['copy'];
}) {
  const texts = useMessages().productsPage;
  return (
    <InLanguages path={COPY} languages={languages}>
      {({ tag, fields, label }) => (
        <>
          <TextField
            name={`${fields}.name`}
            required={fields === COPY}
            label={label(texts.name)}
            value={now[tag]?.name}
          />
          <TextField
            name={`${fields}.summary`}
            label={label(texts.summary)}
            value={now[tag]?.summary}
          />
        </>
      )}
    </InLanguages>
  );
}

/** What the forms for a new one and for a change have in common. */
function CommonFields({
  kind,
  currency,
  now,
  lists,
}: {
  kind: Kind;
  currency: string;
  now?: Product;
  lists: Lists;
}) {
  const texts = useMessages().productsPage;
  return (
    <>
      <TermsFields kind={kind} now={now?.terms} currency={currency} />
      {lets(kind) && <CoverageField {...(now && { now: now.coverage })} />}
      {kind === 'membership' && <LevelField levels={lists.levels} now={now?.client_level_id} />}
      {kind !== 'gift_card' && <TaxField rates={lists.rates} chosen={lists.chosen} />}
      {kind !== 'fee' && <Tick name="on_sale" label={texts.onSale} on={now?.on_sale ?? false} />}
    </>
  );
}

const readCommon = (typed: Typed, kind: Kind, now?: Product) => ({
  coverage: lets(kind) ? readCoverage(typed, now?.coverage) : [],
  client_level_id: typed.maybe('client_level_id'),
  tax_rate_id: typed.maybe('tax_rate_id'),
  on_sale: typed.isOn('on_sale'),
});

/** What members of it are. */
function LevelField({ levels, now }: { levels: Levels; now: string | null | undefined }) {
  const texts = useMessages().productsPage;
  return (
    <SelectField
      name="client_level_id"
      label={texts.level}
      value={now ?? ''}
      choices={[
        ['', texts.noLevel],
        ...levels.map(({ client_level_id, name }) => [client_level_id, name] as const),
      ]}
    />
  );
}

interface Asked {
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

function NewProduct({ sellers, ...asked }: Asked & { sellers: readonly Seller[] }) {
  const texts = useMessages().productsPage;
  const [picked, setPicked] = useState<string>();
  const [kind, setKind] = useState<Made>('pack');
  const seller = sellers.find(({ merchant_id }) => merchant_id === picked) ?? sellers[0];
  return (
    <>
      {sellers.length > 1 && (
        <Select
          name="seller"
          label={texts.seller}
          value={seller?.merchant_id}
          choices={sellers.map(({ merchant_id, name }) => [merchant_id, name])}
          onPick={setPicked}
        />
      )}
      <Select
        name="kind"
        label={texts.kind}
        value={kind}
        choices={KINDS.map((one) => [one, texts.kinds[one]])}
        onPick={(one) => {
          setKind(KINDS.find((kind) => kind === one) ?? 'pack');
        }}
      />
      {seller !== undefined && (
        <NewForm key={`${seller.merchant_id} ${kind}`} seller={seller} kind={kind} {...asked} />
      )}
    </>
  );
}

function NewForm({ seller, kind, onDone, cancel }: Asked & { seller: Seller; kind: Made }) {
  const texts = useMessages().productsPage;
  const languages = useCopyLanguages({});
  const { merchant_id, currency } = seller;
  const isEach = kind === 'membership';
  // Of a gift card, the buyer chooses the amount.
  const hasPrice = kind !== 'gift_card';
  return (
    <WithLists seller={merchant_id} zone={seller.time_zone}>
      {(lists) => (
        <ActForm
          path="/api/v1/products/create"
          needs={(typed) => [
            'copy.name',
            ...(hasPrice ? ['price'] : []),
            ...(kind === 'course' ? ['run'] : (NEEDED[kind] ?? [])),
            ...unnamed(typed, languages),
          ]}
          misfits={(typed) => [
            ...termsMisfits(typed, kind, currency),
            ...(hasPrice && amountOf(typed.text('price'), currency) === null ? ['price'] : []),
          ]}
          marks={{ terms: ['run'] }}
          read={(typed) => ({
            merchant_id,
            copy: readCopy(typed, languages),
            price: hasPrice ? amountOf(typed.text('price'), currency) : null,
            digital: 'none',
            terms: readTerms(typed, kind, currency),
            ...readCommon(typed, kind),
          })}
          onDone={onDone}
          more={cancel}
        >
          <CopyFields languages={languages} />
          {hasPrice && (
            <TextField
              name="price"
              label={isEach ? texts.priceEach(currency) : texts.price(currency)}
            />
          )}
          <CommonFields kind={kind} currency={currency} lists={lists} />
        </ActForm>
      )}
    </WithLists>
  );
}

function ChangeProduct({
  product,
  zone,
  onDone,
  cancel,
}: Asked & { product: Product; zone: string }) {
  const texts = useMessages().productsPage;
  const languages = useCopyLanguages(product.copy);
  // What a colleague changes meanwhile must not mix with what is on the screen.
  const [now] = useState(product);
  const { product_id, version, currency, merchant_id, digital } = now;
  const kind = now.terms.type;
  return (
    <WithLists seller={merchant_id} zone={zone} named={now.tax_rate_id}>
      {(lists) => (
        <ActForm
          path="/api/v1/products/change"
          version={version}
          needs={(typed) => ['copy.name', ...(NEEDED[kind] ?? []), ...unnamed(typed, languages)]}
          misfits={(typed) => termsMisfits(typed, kind, currency)}
          read={(typed, opened) => ({
            product_id,
            version: opened,
            digital,
            copy: readCopy(typed, languages),
            terms: changedTerms(typed, now.terms, currency),
            ...readCommon(typed, kind, now),
          })}
          onDone={onDone}
          more={cancel}
        >
          <CopyFields languages={languages} now={now.copy} />
          <Note>{texts.termsStay}</Note>
          <CommonFields kind={kind} currency={currency} now={now} lists={lists} />
        </ActForm>
      )}
    </WithLists>
  );
}

interface Lists {
  readonly rates: Rates;
  /** The tax that this has now, by the version of today. */
  readonly chosen: string;
  readonly levels: Levels;
}

/**
 * Nothing is asked before all that can be chosen is there. Else something could be saved without its
 * tax, its level or what it is good for.
 */
function WithLists({
  seller,
  zone,
  named,
  children,
}: {
  seller: string;
  zone: string;
  named?: string | null | undefined;
  children: (lists: Lists) => ReactNode;
}) {
  const today = dayIn(zone, usePlatform().now());
  const taxes = useRead('/api/v1/tax-rates');
  const levels = useRead('/api/v1/client-levels');
  const services = useRead('/api/v1/services');
  return (
    <Shown reading={taxes}>
      {({ items }) => (
        <Shown reading={levels}>
          {(levels) => (
            <Shown reading={services}>
              {() => {
                const rates = ratesOn(items, seller, today);
                const name = items.find(({ tax_rate_id }) => tax_rate_id === named)?.name;
                const chosen = rates.find((rate) => rate.name === name)?.tax_rate_id ?? '';
                return children({ rates, chosen, levels: levels.items });
              }}
            </Shown>
          )}
        </Shown>
      )}
    </Shown>
  );
}
