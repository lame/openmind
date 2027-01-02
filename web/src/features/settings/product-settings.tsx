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
import { SelectField, TextField, TickField } from '../../parts/form.tsx';
import { KeptOnlyIf, useKept, useKeptChoice } from '../../parts/kept.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { StartForm } from '../../parts/started.tsx';
import { AnyStep, Step, type Steps } from '../../parts/steps.tsx';
import { usePlatform } from '../../platform/platform.ts';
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

export function Sold({
  products,
  sellers,
}: {
  products: readonly Product[];
  sellers: readonly Seller[];
}) {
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
        <StartForm label={texts.add} procedure="product" titles={texts.steps}>
          {(steps, close, cancel) => (
            <WithLists>
              {(listsOf) => (
                <NewProduct
                  sellers={sellers}
                  listsOf={listsOf}
                  steps={steps}
                  onDone={close}
                  cancel={cancel}
                />
              )}
            </WithLists>
          )}
        </StartForm>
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
              <WithLists>
                {(listsOf) => (
                  <ChangeProduct
                    product={product}
                    listsOf={listsOf}
                    zone={zone}
                    onDone={close}
                    cancel={cancel}
                  />
                )}
              </WithLists>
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

/** What the last step asks, for a new one as for a change. */
function UseFields({ kind, now, lists }: { kind: Kind; now?: Product; lists: Lists }) {
  const texts = useMessages().productsPage;
  return (
    <>
      {lets(kind) && <CoverageField {...(now && { now: now.coverage })} />}
      {kind === 'membership' && <LevelField levels={lists.levels} now={now?.client_level_id} />}
      {kind !== 'gift_card' && <TaxField rates={lists.rates} chosen={lists.chosen} />}
      {kind !== 'fee' && (
        <TickField name="on_sale" label={texts.onSale} on={now?.on_sale ?? false} />
      )}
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
  readonly listsOf: ListsOf;
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

const needsOfNew = (typed: Typed, kind: Made, languages: readonly string[]): string[] => [
  'copy.name',
  ...(hasPrice(kind) ? ['price'] : []),
  ...(kind === 'course' ? ['run'] : (NEEDED[kind] ?? [])),
  ...unnamed(typed, languages),
];

/** Of a gift card, the buyer chooses the amount. */
const hasPrice = (kind: Made): boolean => kind !== 'gift_card';

/** What was picked on another day, as long as it is still there. */
function useSeller(sellers: readonly Seller[]) {
  const [picked, setPicked] = useState(useKept('merchant_id')?.[0]);
  const seller = sellers.find(({ merchant_id }) => merchant_id === picked) ?? sellers[0];
  return [seller, setPicked] as const;
}

function NewProduct({
  sellers,
  listsOf,
  steps,
  onDone,
  cancel,
}: Asked & { sellers: readonly Seller[]; steps: Steps }) {
  const texts = useMessages().productsPage;
  const languages = useCopyLanguages({});
  const [seller, setSeller] = useSeller(sellers);
  const before = useKeptChoice('kind', KINDS, 'pack');
  const [kind, setKind] = useState<Made>(before);
  if (seller === undefined) {
    return null;
  }
  const { merchant_id, currency, time_zone } = seller;
  return (
    <ActForm
      path="/api/v1/products/create"
      steps={steps}
      needs={(typed) => needsOfNew(typed, kind, languages)}
      misfits={(typed) => [
        ...termsMisfits(typed, kind, currency),
        ...(hasPrice(kind) && amountOf(typed.text('price'), currency) === null ? ['price'] : []),
      ]}
      marks={{ terms: ['run'] }}
      read={(typed) => ({
        merchant_id,
        copy: readCopy(typed, languages),
        price: hasPrice(kind) ? amountOf(typed.text('price'), currency) : null,
        digital: 'none',
        terms: readTerms(typed, kind, currency),
        ...readCommon(typed, kind),
      })}
      onDone={onDone}
      more={cancel}
    >
      <Step at={0}>
        {sellers.length > 1 && (
          <SelectField
            name="merchant_id"
            label={texts.seller}
            value={merchant_id}
            choices={sellers.map((one) => [one.merchant_id, one.name])}
            onPick={setSeller}
          />
        )}
        <SelectField
          name="kind"
          label={texts.kind}
          value={kind}
          choices={KINDS.map((one) => [one, texts.kinds[one]])}
          onPick={(one) => {
            setKind(KINDS.find((kind) => kind === one) ?? 'pack');
          }}
        />
        <CopyFields languages={languages} />
      </Step>
      <KeptOnlyIf is={kind === before}>
        <Step at={1}>
          {hasPrice(kind) && (
            <TextField
              name="price"
              label={kind === 'membership' ? texts.priceEach(currency) : texts.price(currency)}
            />
          )}
          <TermsFields key={kind} kind={kind} currency={currency} />
        </Step>
        <Step at={2}>
          <UseFields
            key={`${merchant_id} ${kind}`}
            kind={kind}
            lists={listsOf(merchant_id, time_zone)}
          />
        </Step>
      </KeptOnlyIf>
    </ActForm>
  );
}

function ChangeProduct({
  product,
  listsOf,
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
    <AnyStep titles={texts.changeSteps}>
      {(steps) => (
        <ActForm
          path="/api/v1/products/change"
          version={version}
          steps={steps}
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
          <Step at={0}>
            <CopyFields languages={languages} now={now.copy} />
          </Step>
          <Step at={1}>
            <Note>{texts.termsStay}</Note>
            <TermsFields kind={kind} now={now.terms} currency={currency} />
          </Step>
          <Step at={2}>
            <UseFields kind={kind} now={now} lists={listsOf(merchant_id, zone, now.tax_rate_id)} />
          </Step>
        </ActForm>
      )}
    </AnyStep>
  );
}

interface Lists {
  readonly rates: Rates;
  /** The tax that this has now, by the version of today. */
  readonly chosen: string;
  readonly levels: Levels;
}

type ListsOf = (seller: string, zone: string, named?: string | null) => Lists;

/**
 * Nothing is asked before all that can be chosen is there. Else something could be saved without its
 * tax, its level or what it is good for.
 */
function WithLists({ children }: { children: (listsOf: ListsOf) => ReactNode }) {
  const { now } = usePlatform();
  const taxes = useRead('/api/v1/tax-rates');
  const levels = useRead('/api/v1/client-levels');
  const services = useRead('/api/v1/services');
  return (
    <Shown reading={taxes}>
      {({ items }) => (
        <Shown reading={levels}>
          {(levels) => (
            <Shown reading={services}>
              {() =>
                children((seller, zone, named) => {
                  const rates = ratesOn(items, seller, dayIn(zone, now()));
                  const name = items.find(({ tax_rate_id }) => tax_rate_id === named)?.name;
                  const chosen = rates.find((rate) => rate.name === name)?.tax_rate_id ?? '';
                  return { rates, chosen, levels: levels.items };
                })
              }
            </Shown>
          )}
        </Shown>
      )}
    </Shown>
  );
}
