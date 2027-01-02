import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { amountOf } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { type Service, useOffer, useOwnLanguage } from '../../parts/company.ts';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';
import { KeptOnlyIf, useKeptChoice } from '../../parts/kept.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { StartForm } from '../../parts/started.tsx';
import { AnyStep, Step, type Steps } from '../../parts/steps.tsx';
import { type OfficeOption, useOfficeOptions } from '../../parts/staff.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { covers, ratesOn, surelyCovers, TaxField, usePriceText } from './visit-prices.tsx';
import { ownPrice, type Staff, StaffOfAll, WhoGives } from './who-gives.tsx';
import { InLanguages, readCopies, untitled, useCopyLanguages } from '../../parts/copy-fields.tsx';
import { readPaid, WhenPaid, wrongDeposit } from './when-paid.tsx';

type Plan = Schemas['OptionPlan'];
type Product = Schemas['ProductInfo'];
type Seller = Schemas['Seller'];
type Places = readonly Schemas['StudioPlaces'][];

const HELD = ['studio', 'online', 'client'] as const satisfies readonly Schemas['HeldAt'][];
const WAYS = ['at_once', 'ask_first', 'staff_only'] as const satisfies readonly Schemas['Way'][];

/** How private sessions can be booked: how long, where, with whom and for how much. */
export function PrivateSettings() {
  const texts = useMessages().optionsPage;
  return canFor(useMe(), 'offer.edit', null) ? (
    <Offering />
  ) : (
    <Section title={texts.title}>
      <Note>{texts.companyOnly}</Note>
    </Section>
  );
}

function Offering() {
  const { services } = useOffer();
  const own = services.filter(({ kind }) => kind === 'appointment');
  return (
    <Shown reading={useRead('/api/v1/products/office')}>
      {({ items, sellers }) => {
        const visits = items.filter(({ terms }) => terms.type === 'drop_in');
        return (
          <>
            <Prices products={visits} services={own} sellers={sellers} />
            <Options products={visits} services={own} />
          </>
        );
      }}
    </Shown>
  );
}

interface Offered {
  readonly products: readonly Product[];
  /** Those of the kind that is booked alone. */
  readonly services: readonly Service[];
}

/** What a private session costs. Everything else that is sold has a page of its own. */
function Prices({ products, services, sellers }: Offered & { sellers: readonly Seller[] }) {
  const texts = useMessages().optionsPage;
  const priceText = usePriceText();
  return (
    <Section title={texts.prices}>
      <Note>{texts.pricesWhy}</Note>
      <List>
        {products.filter(isFor(services)).map((product) => (
          <Item key={product.product_id}>{priceText(product)}</Item>
        ))}
      </List>
      {services.length > 0 && sellers.length > 0 && (
        <AddPrice services={services} sellers={sellers} />
      )}
    </Section>
  );
}

const isFor =
  (services: readonly Service[]) =>
  ({ coverage }: Product): boolean =>
    coverage.some((line) => services.some(({ service_id }) => service_id === line.service_id));

interface Asked extends Pick<Offered, 'services'> {
  readonly sellers: readonly Seller[];
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

function AddPrice({ services, sellers }: Pick<Asked, 'services' | 'sellers'>) {
  const texts = useMessages().optionsPage;
  return (
    <OpenForm label={texts.addPrice}>
      {(close, cancel) => (
        <PriceForm services={services} sellers={sellers} onDone={close} cancel={cancel} />
      )}
    </OpenForm>
  );
}

/** Nothing is asked before the taxes are there, or a price could be saved without one. */
function PriceForm(asked: Asked) {
  return (
    <Shown reading={useRead('/api/v1/tax-rates')}>
      {({ items }) => <PriceFields {...asked} rates={items} />}
    </Shown>
  );
}

function PriceFields({
  services,
  sellers,
  rates,
  onDone,
  cancel,
}: Asked & { rates: readonly Schemas['TaxRateInfo'][] }) {
  const texts = useMessages().optionsPage;
  const { nameOf } = useOffer();
  const own = useOwnLanguage();
  const today = usePlatform().now().toISOString().slice(0, 10);
  const [picked, setPicked] = useState<string>();
  const seller = sellers.find(({ merchant_id }) => merchant_id === picked) ?? sellers[0];
  if (seller === undefined) {
    return null;
  }
  const { currency } = seller;
  return (
    <ActForm
      path="/api/v1/products/create"
      needs={() => ['name', 'price']}
      misfits={(typed) => (amountOf(typed.text('price'), currency) === null ? ['price'] : [])}
      marks={{ 'copy.name': ['name'] }}
      read={(typed) => ({
        merchant_id: seller.merchant_id,
        terms: {
          type: 'drop_in',
          valid: { starts: 'purchase', lasts: { type: 'months', count: 12 } },
        },
        copy: { [own]: { name: typed.text('name'), summary: '' } },
        digital: 'none',
        client_level_id: null,
        tax_rate_id: typed.maybe('tax_rate_id'),
        coverage: [
          {
            service_id: typed.text('service_id'),
            service_tag_id: null,
            appointment_option_id: null,
            studio_id: null,
            includes_video: false,
          },
        ],
        price: amountOf(typed.text('price'), currency),
        on_sale: false,
      })}
      onDone={onDone}
      more={cancel}
    >
      <SelectField
        name="service_id"
        label={texts.service}
        choices={services.map(({ service_id }) => [service_id, nameOf(service_id)])}
      />
      {sellers.length > 1 && (
        <SelectField
          name="merchant_id"
          label={texts.seller}
          value={seller.merchant_id}
          choices={sellers.map(({ merchant_id, name }) => [merchant_id, name])}
          onPick={setPicked}
        />
      )}
      <TextField name="name" label={texts.priceName} hint={texts.priceNameHint} />
      <TextField name="price" label={texts.amount(currency)} inputMode="text" />
      <TaxField key={seller.merchant_id} rates={ratesOn(rates, seller.merchant_id, today)} />
      <Note>{texts.lasts}</Note>
    </ActForm>
  );
}

function Options(offered: Offered) {
  const texts = useMessages().optionsPage;
  const { options, reading } = useOfficeOptions();
  const { products, services } = offered;
  const missing =
    services.length === 0
      ? texts.needsService
      : !services.some(({ service_id }) => products.some(covers(service_id))) && texts.needsPrice;
  return (
    <Section title={texts.title}>
      <Shown reading={reading}>
        {() => (
          <List>
            {options.map((one) => (
              <OneOption key={one.appointment_option_id} one={one} {...offered} />
            ))}
          </List>
        )}
      </Shown>
      {missing === false ? (
        <Row>
          <StartForm label={texts.add} procedure="private_session" titles={texts.steps}>
            {(steps, close, cancel) => (
              <OptionForm {...offered} steps={steps} onDone={close} cancel={cancel} />
            )}
          </StartForm>
        </Row>
      ) : (
        <p>{missing}</p>
      )}
    </Section>
  );
}

function OneOption({ one, ...offered }: Offered & { one: OfficeOption }) {
  const messages = useMessages();
  const texts = messages.optionsPage;
  const priceText = usePriceText();
  const { nameOf } = useOfficeOptions();
  const { appointment_option_id, option } = one;
  const name = nameOf(appointment_option_id) ?? '…';
  const price = offered.products.find(({ product_id }) => product_id === option.product_id);
  const facts = [
    messages.bookingPage.minutes(option.minutes),
    texts.held[option.held_at],
    texts.ways[option.way],
    price && priceText(price),
  ];
  return (
    <Item
      actions={
        <>
          <OpenForm
            label={messages.settingsPage.change}
            said={`${messages.settingsPage.change}: ${name}`}
            title={name}
          >
            {(close, cancel) => (
              <AnyStep titles={texts.steps}>
                {(steps) => (
                  <OptionForm {...offered} now={one} steps={steps} onDone={close} cancel={cancel} />
                )}
              </AnyStep>
            )}
          </OpenForm>
          <ActButton
            path="/api/v1/appointments/options/archive"
            input={{ appointment_option_id }}
            said={`${messages.remove}: ${name}`}
          >
            {messages.remove}
          </ActButton>
        </>
      }
    >
      <strong>{name}</strong>
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </Item>
  );
}

const usual = ({ services }: Offered): Plan => ({
  service_id: services[0]?.service_id ?? '',
  product_id: '',
  copy: {},
  minutes: services[0]?.minutes ?? 60,
  people_max: 1,
  held_at: 'studio',
  before_minutes: 0,
  after_minutes: 0,
  way: 'at_once',
  paid: 'at_booking',
  pay_days: null,
  deposit: null,
  uses: 1,
  position: 0,
  room_ids: [],
  staff: [],
});

/** Whoever has several owners still sells in one currency. */
const currencyOf = (products: readonly Product[]): string => products[0]?.currency ?? 'USD';

const COPY = 'option.copy';
const COPIES = { path: COPY, title: 'name' };

const readPlan = (
  typed: Typed,
  { languages, currency }: { languages: readonly string[]; currency: string },
  before: Plan,
): Plan => ({
  service_id: typed.text('option.service_id'),
  product_id: typed.text('option.product_id'),
  copy: readCopies(typed, { ...COPIES, languages }, (text) => ({
    name: text('name'),
    summary: text('summary'),
  })),
  minutes: typed.number('option.minutes'),
  people_max: typed.number('option.people_max'),
  held_at: HELD.find((one) => one === typed.text('option.held_at')) ?? 'studio',
  before_minutes: typed.number('option.before_minutes'),
  after_minutes: typed.number('option.after_minutes'),
  way: WAYS.find((one) => one === typed.text('option.way')) ?? 'at_once',
  ...readPaid(typed, currency),
  uses: typed.number('option.uses'),
  position: before.position,
  room_ids: typed.all('option.room_ids'),
  staff: [...new Set(typed.all('option.staff'))].map((person_id) => ({
    person_id,
    own_product_id: typed.maybe(ownPrice(person_id)),
  })),
});

const WHOLES = [
  'option.minutes',
  'option.people_max',
  'option.uses',
  'option.before_minutes',
  'option.after_minutes',
];

interface Changed extends Offered {
  readonly now?: OfficeOption;
  readonly steps: Steps;
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

/** Everything that can be chosen is read first. What is not there could not stay chosen. */
function OptionForm(changed: Changed) {
  return (
    <Shown reading={useRead('/api/v1/places')}>
      {({ items }) => {
        const places = items.filter(({ state }) => state !== 'closed');
        return (
          <StaffOfAll studios={places.map(({ studio }) => studio.studio_id)}>
            {(staff) => <OptionAsked {...changed} places={places} staff={staff} />}
          </StaffOfAll>
        );
      }}
    </Shown>
  );
}

interface There {
  readonly places: Places;
  readonly staff: Staff;
}

function OptionAsked({ now, steps, onDone, cancel, ...offered }: Changed & There) {
  const plan = now?.option ?? usual(offered);
  const languages = useCopyLanguages(plan.copy);
  const currency = currencyOf(offered.products);
  const read = (typed: Typed) => ({ option: readPlan(typed, { languages, currency }, plan) });
  const needs = (typed: Typed): string[] => [
    'option.product_id',
    ...untitled(typed, { ...COPIES, languages }, (fields) => [`${fields}.summary`]),
  ];
  // It takes at least one visit.
  const misfits = (typed: Typed): string[] => [
    ...(typed.number('option.uses') === 0 ? ['option.uses'] : []),
    ...wrongDeposit(typed, currency),
  ];
  const checks = { needs, misfits, steps, wholes: WHOLES };
  const fields = (
    <OptionFields {...offered} plan={plan} languages={languages} id={now?.appointment_option_id} />
  );
  return now === undefined ? (
    <ActForm
      {...checks}
      path="/api/v1/appointments/options/create"
      read={read}
      onDone={onDone}
      more={cancel}
    >
      {fields}
    </ActForm>
  ) : (
    <ActForm
      {...checks}
      path="/api/v1/appointments/options/change"
      version={now.version}
      read={(typed, opened) => ({
        version: opened,
        appointment_option_id: now.appointment_option_id,
        ...read(typed),
      })}
      onDone={onDone}
      more={cancel}
    >
      {fields}
    </ActForm>
  );
}

function OptionFields({
  plan,
  languages,
  products,
  services,
  id,
  places,
  staff,
}: Offered & There & { plan: Plan; languages: readonly string[]; id: string | undefined }) {
  const messages = useMessages();
  const texts = messages.optionsPage;
  const { nameOf } = useOffer();
  const before = useKeptChoice(
    'option.service_id',
    services.map(({ service_id }) => service_id),
    plan.service_id,
  );
  const [service, setService] = useState(before);
  // One that was chosen before can stay for the same service, even if it no longer fits.
  const fitting = products.filter(covers(service, id));
  const kept = products.filter(
    ({ product_id }) => service === plan.service_id && isIn(plan, product_id),
  );
  const offered = [...new Set([...fitting, ...kept])];
  return (
    <>
      <Step at={0}>
        <SelectField
          name="option.service_id"
          label={texts.service}
          value={plan.service_id}
          choices={services.map(({ service_id }) => [service_id, nameOf(service_id)])}
          onPick={setService}
        />
        <InLanguages path={COPY} languages={languages}>
          {({ tag, fields, label }) => (
            <>
              <TextField
                name={`${fields}.name`}
                required={fields === COPY}
                label={label(texts.name)}
                hint={texts.nameHint}
                value={plan.copy[tag]?.name}
              />
              <TextField
                name={`${fields}.summary`}
                label={label(messages.settingsPage.summary)}
                value={plan.copy[tag]?.summary}
              />
            </>
          )}
        </InLanguages>
        <TextField
          name="option.minutes"
          type="number"
          label={messages.settingsPage.minutes}
          value={plan.minutes}
        />
        <TextField
          name="option.people_max"
          type="number"
          label={texts.peopleMax}
          value={plan.people_max}
        />
      </Step>
      <KeptOnlyIf is={service === before}>
        <Step at={1}>
          <SelectField
            name="option.held_at"
            label={texts.where}
            value={plan.held_at}
            choices={HELD.map((one) => [one, texts.held[one]])}
          />
          <SelectField
            name="option.way"
            label={texts.way}
            value={plan.way}
            choices={WAYS.map((one) => [one, texts.ways[one]])}
          />
          <Rooms chosen={plan.room_ids} places={places} />
          <TextField
            name="option.before_minutes"
            type="number"
            label={texts.before}
            hint={texts.aroundHint}
            value={plan.before_minutes}
          />
          <TextField
            name="option.after_minutes"
            type="number"
            label={texts.after}
            value={plan.after_minutes}
          />
        </Step>
        <Step at={2}>
          <PriceField
            key={service}
            chosen={plan.product_id}
            products={offered}
            sure={fitting.filter(surelyCovers(service, id))}
          />
          <WhenPaid plan={plan} currency={currencyOf(products)} />
          <TextField name="option.uses" type="number" label={texts.uses} value={plan.uses} />
          <WhoGives plan={plan} staff={staff} products={offered} />
        </Step>
      </KeptOnlyIf>
    </>
  );
}

const isIn = (plan: Plan, product: string): boolean =>
  plan.product_id === product ||
  plan.staff.some(({ own_product_id }) => own_product_id === product);

/** The only one that fits is chosen already. Of several, someone has to choose. */
function PriceField({
  chosen,
  products,
  sure,
}: {
  chosen: string;
  products: readonly Product[];
  sure: readonly Product[];
}) {
  const texts = useMessages().optionsPage;
  const priceText = usePriceText();
  const only = products.length === 1 ? sure[0]?.product_id : undefined;
  const now = products.some(({ product_id }) => product_id === chosen) ? chosen : (only ?? '');
  return (
    <SelectField
      name="option.product_id"
      label={texts.price}
      value={now}
      choices={[
        ...(now === '' ? [['', texts.choose] as const] : []),
        ...products.map((one) => [one.product_id, priceText(one)] as const),
      ]}
    />
  );
}

function Rooms({ chosen, places }: { chosen: readonly string[]; places: Places }) {
  const texts = useMessages().optionsPage;
  return places.map(
    ({ studio, rooms }) =>
      rooms.length > 0 && (
        <ChoicesField
          key={studio.studio_id}
          kind="any"
          name="option.room_ids"
          label={places.length > 1 ? `${texts.rooms} · ${studio.name}` : texts.rooms}
          hint={texts.roomsHint}
          chosen={chosen}
          choices={rooms.map(({ room_id, name }) => [room_id, name])}
        />
      ),
  );
}
