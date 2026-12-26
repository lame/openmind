import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { amountOf, moneyText } from '../../domain/money.ts';
import { fullName } from '../../domain/names.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { type Service, useOffer, useOwnLanguage } from '../../parts/company.ts';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { type OfficeOption, useOfficeOptions, useStaff } from '../../parts/staff.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { InLanguages, readCopies, untitled, useCopyLanguages } from './copy-fields.tsx';

type Plan = Schemas['OptionPlan'];
type Product = Schemas['ProductInfo'];
type Seller = Schemas['Seller'];
type Places = readonly Schemas['StudioPlaces'][];

const HELD = ['studio', 'online', 'client'] as const satisfies readonly Schemas['HeldAt'][];
const WAYS = ['at_once', 'ask_first', 'staff_only'] as const satisfies readonly Schemas['Way'][];
const PAID = ['at_booking', 'after'] as const satisfies readonly Schemas['PaidWhen'][];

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

/** A price by its name, such as "One visit · $120.00". */
function usePriceText(): (product: Product) => string {
  const language = useLanguage();
  const own = useOwnLanguage();
  const { now } = usePlatform();
  const at = now();
  return ({ copy, prices, currency }) => {
    // Those that are over are not in the list. Of the others, the lowest is what everyone pays.
    const amounts = prices
      .filter(({ audience, from }) => audience.type === 'everyone' && new Date(from) <= at)
      .map(({ amount }) => amount);
    const name = inLanguage(copy, language, own)?.name ?? '…';
    return amounts.length === 0
      ? name
      : `${name} · ${moneyText(Math.min(...amounts), currency, language)}`;
  };
}

/** Whether a visit that is sold with it can be this session. Which tags a service has is not told. */
const covers =
  (service: string, option?: string) =>
  ({ coverage }: Product): boolean =>
    coverage.some(
      (line) =>
        line.service_id === service ||
        line.service_tag_id != null ||
        (option !== undefined && line.appointment_option_id === option),
    );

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
      {services.length > 0 && <AddPrice services={services} sellers={sellers} />}
    </Section>
  );
}

const isFor =
  (services: readonly Service[]) =>
  ({ coverage }: Product): boolean =>
    coverage.some((line) => services.some(({ service_id }) => service_id === line.service_id));

function AddPrice({
  services,
  sellers,
}: Pick<Offered, 'services'> & { sellers: readonly Seller[] }) {
  const texts = useMessages().optionsPage;
  const { nameOf } = useOffer();
  const own = useOwnLanguage();
  const [picked, setPicked] = useState<string>();
  const seller = sellers.find(({ merchant_id }) => merchant_id === picked) ?? sellers[0];
  if (seller === undefined) {
    return null;
  }
  const { currency } = seller;
  return (
    <OpenForm label={texts.addPrice}>
      {(close, cancel) => (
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
          onDone={close}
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
          <TaxField key={seller.merchant_id} seller={seller.merchant_id} />
          <Note>{texts.lasts}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

function TaxField({ seller }: { seller: string }) {
  const texts = useMessages().optionsPage;
  const language = useLanguage();
  const today = usePlatform().now().toISOString().slice(0, 10);
  const { outcome } = useRead('/api/v1/tax-rates');
  const rates = outcome?.type === 'ok' ? outcome.value.items : [];
  const own = rates.filter(
    ({ merchant_id, until }) => merchant_id === seller && (until == null || until >= today),
  );
  const share = new Intl.NumberFormat(language, { style: 'percent', maximumFractionDigits: 4 });
  return (
    <SelectField
      name="tax_rate_id"
      label={texts.tax}
      choices={[
        ['', texts.noTax],
        ...own.map(
          ({ tax_rate_id, name, rate_millionths }) =>
            [tax_rate_id, `${name} · ${share.format(rate_millionths / 1_000_000)}`] as const,
        ),
      ]}
    />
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
          <OpenForm label={texts.add}>
            {(close, cancel) => <OptionForm {...offered} onDone={close} cancel={cancel} />}
          </OpenForm>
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
              <OptionForm {...offered} now={one} onDone={close} cancel={cancel} />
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
  uses: 1,
  position: 0,
  room_ids: [],
  staff: [],
});

const COPY = 'option.copy';
const COPIES = { path: COPY, title: 'name' };
const ownPrice = (person: string): string => `own_price.${person}`;

const readPlan = (typed: Typed, languages: readonly string[], before: Plan): Plan => ({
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
  paid: PAID.find((one) => one === typed.text('option.paid')) ?? 'at_booking',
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

function OptionForm({
  now,
  onDone,
  cancel,
  ...offered
}: Offered & { now?: OfficeOption; onDone: () => void; cancel: ReactNode }) {
  const plan = now?.option ?? usual(offered);
  const languages = useCopyLanguages(plan.copy);
  const read = (typed: Typed) => ({ option: readPlan(typed, languages, plan) });
  const needs = (typed: Typed): string[] => [
    'option.product_id',
    ...untitled(typed, { ...COPIES, languages }, (fields) => [`${fields}.summary`]),
  ];
  // It takes at least one visit.
  const misfits = (typed: Typed): string[] =>
    typed.number('option.uses') === 0 ? ['option.uses'] : [];
  const checks = { needs, misfits, wholes: WHOLES };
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
}: Offered & { plan: Plan; languages: readonly string[]; id: string | undefined }) {
  const messages = useMessages();
  const texts = messages.optionsPage;
  const { nameOf } = useOffer();
  const [service, setService] = useState(plan.service_id);
  // One that was chosen before can stay for the same service, even if it no longer fits.
  const fitting = products.filter(covers(service, id));
  const kept = products.filter(
    ({ product_id }) => service === plan.service_id && isIn(plan, product_id),
  );
  const offered = [...new Set([...fitting, ...kept])];
  return (
    <>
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
      <PriceField key={service} chosen={plan.product_id} products={offered} />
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
      <SelectField
        name="option.paid"
        label={texts.paid}
        value={plan.paid}
        choices={PAID.map((one) => [one, texts.paidWhen[one]])}
      />
      <Shown reading={useRead('/api/v1/places')}>
        {({ items }) => <WithWhom plan={plan} places={items} products={offered} />}
      </Shown>
      <TextField name="option.uses" type="number" label={texts.uses} value={plan.uses} />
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
    </>
  );
}

const isIn = (plan: Plan, product: string): boolean =>
  plan.product_id === product ||
  plan.staff.some(({ own_product_id }) => own_product_id === product);

/** The only one that fits is chosen already. Of several, someone has to choose. */
function PriceField({ chosen, products }: { chosen: string; products: readonly Product[] }) {
  const texts = useMessages().optionsPage;
  const priceText = usePriceText();
  const only = products.length === 1 ? products[0]?.product_id : undefined;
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

/** Who gives it, and in which rooms, studio by studio. */
function WithWhom({
  plan,
  places,
  products,
}: {
  plan: Plan;
  places: Places;
  products: readonly Product[];
}) {
  const texts = useMessages().optionsPage;
  const open = places.filter(({ state }) => state !== 'closed');
  return (
    <>
      <StaffOfAll studios={open.map(({ studio }) => studio.studio_id)}>
        {(staff) => <WhoGives plan={plan} staff={staff} products={products} />}
      </StaffOfAll>
      {open.map(
        ({ studio, rooms }) =>
          rooms.length > 0 && (
            <ChoicesField
              key={studio.studio_id}
              kind="any"
              name="option.room_ids"
              label={open.length > 1 ? `${texts.rooms} · ${studio.name}` : texts.rooms}
              hint={texts.roomsHint}
              chosen={plan.room_ids}
              choices={rooms.map(({ room_id, name }) => [room_id, name])}
            />
          ),
      )}
    </>
  );
}

type Staff = ReturnType<typeof useStaff>['staff'];

/** Everyone who works in any of these, once. Each studio has a list of its own to read. */
function StaffOfAll({
  studios: [studio, ...others],
  found = [],
  children,
}: {
  studios: readonly string[];
  found?: Staff;
  children: (staff: Staff) => ReactNode;
}) {
  return studio === undefined ? (
    children(found)
  ) : (
    <StaffToo studio={studio} others={others} found={found}>
      {children}
    </StaffToo>
  );
}

function StaffToo({
  studio,
  others,
  found,
  children,
}: {
  studio: string;
  others: readonly string[];
  found: Staff;
  children: (staff: Staff) => ReactNode;
}) {
  const { staff } = useStaff(studio);
  const more = staff.filter((one) => !found.some(({ person_id }) => person_id === one.person_id));
  return (
    <StaffOfAll studios={others} found={[...found, ...more]}>
      {children}
    </StaffOfAll>
  );
}

function WhoGives({
  plan,
  staff,
  products,
}: {
  plan: Plan;
  staff: Staff;
  products: readonly Product[];
}) {
  const texts = useMessages().optionsPage;
  const priceText = usePriceText();
  const before = (person: string) => plan.staff.find(({ person_id }) => person_id === person);
  return (
    <>
      <ChoicesField
        // Those who were chosen can be ticked only once the list is there.
        key={staff.length}
        kind="any"
        name="option.staff"
        label={texts.staff}
        chosen={plan.staff.map(({ person_id }) => person_id)}
        choices={staff.map((one) => [one.person_id, fullName(one)])}
      />
      {products.length > 1 &&
        staff.map((one) => (
          <SelectField
            key={one.person_id}
            name={ownPrice(one.person_id)}
            label={texts.ownPrice(fullName(one))}
            value={before(one.person_id)?.own_product_id ?? ''}
            choices={[
              ['', texts.samePrice],
              ...products.map((product) => [product.product_id, priceText(product)] as const),
            ]}
          />
        ))}
    </>
  );
}
