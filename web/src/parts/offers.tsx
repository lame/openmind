import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import type { Cents } from '../domain/cents.ts';
import { inLanguage } from '../domain/copy.ts';
import type { GiftAmounts } from '../domain/gift.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import type { Messages } from '../i18n/messages.ts';
import { usePlatform } from '../platform/platform.ts';
import { Item, List, Note } from '../ui/page.tsx';
import { ActButton } from './act.tsx';
import { useOffer, useOwnLanguage } from './company.ts';
import { Shown } from './shown.tsx';

type Offer = Schemas['Offer'];
type Terms = Offer['terms'];
type Texts = Messages['shopPage'];

const lasting = (lasts: Schemas['Lasts'], texts: Texts): string =>
  lasts.type === 'forever' ? '' : texts.goodFor(lasts.count, lasts.type);

function membershipFacts(
  terms: Extract<Terms, { type: 'membership' }>,
  money: (amount: Cents) => string,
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
const amountsIn = ({ choices, custom }: GiftAmounts, money: (amount: Cents) => string): string =>
  [
    ...choices.map(money),
    ...(custom == null ? [] : [`${money(custom.least)} – ${money(custom.most)}`]),
  ].join(', ');

/** What someone gets, and what they agree to. */
function factsOf(terms: Terms, money: (amount: Cents) => string, texts: Texts): string[] {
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
function moreOf(offer: Offer, money: (amount: Cents) => string, texts: Texts): string[] {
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
  const money = (amount: Cents) => moneyText(amount, currency, language);
  const now = offer.price ?? offer.new_client_price;
  const every = terms.type === 'membership' ? texts.every(terms.every.type, terms.every.count) : '';
  return {
    money,
    price: now == null ? '' : `${money(now)} ${every}`.trim(),
    more: moreOf(offer, money, texts),
  };
}

const useCopy = () => {
  const language = useLanguage();
  const own = useOwnLanguage();
  return (offer: Offer) => inLanguage(offer.copy, language, own);
};

/** Prices of private sessions often share a name, such as "One hour". This is what they are for. */
function usePrivateService(): (offer: Offer, name: string) => string {
  const { services, nameOf } = useOffer();
  return ({ coverage }, name) => {
    const covered = coverage.map(({ service_id }) =>
      services.find((service) => service.service_id === service_id),
    );
    const [first] = covered;
    const isForOne =
      first?.kind === 'appointment' &&
      covered.every((service) => service?.service_id === first.service_id);
    const service = isForOne ? nameOf(first.service_id) : '';
    return name.toLowerCase().includes(service.toLowerCase()) ? '' : service;
  };
}

const ENTERS: readonly Terms['type'][] = ['drop_in', 'pack', 'membership'];

type Line = Offer['coverage'][number];

const isForAnyClass = (line: Line) =>
  line.service_id === null && line.appointment_option_id === null;

/**
 * What it can be used for. Nothing where a few words would not be the whole truth: what is for a tag,
 * for one studio of several, or for a service that is not known here.
 */
export function useUse(): (offer: Offer) => string {
  const texts = useMessages().shopPage;
  const { services, nameOf } = useOffer();
  const serviceOf = (line: Line) => services.find((one) => one.service_id === line.service_id);
  const isPrivate = (line: Line) =>
    line.appointment_option_id !== null || serviceOf(line)?.kind === 'appointment';
  return ({ terms, coverage }) => {
    const isPlain = coverage.every(
      (line) => line.service_tag_id === null && line.studio_id === null,
    );
    if (!ENTERS.includes(terms.type) || coverage.length === 0 || !isPlain) {
      return '';
    }
    // A private session is only ever covered by a line that names it.
    if (coverage.every(isForAnyClass)) {
      return texts.forClasses;
    }
    const areNamed = coverage.every((line) => serviceOf(line) !== undefined);
    const names = [...new Set(coverage.map((line) => nameOf(line.service_id ?? '')))].join(', ');
    if (coverage.every(isPrivate)) {
      return areNamed ? `${texts.forPrivate}: ${names}` : texts.forPrivate;
    }
    const isWhole = coverage.every((line) => line.appointment_option_id === null);
    return areNamed && isWhole ? texts.onlyFor(names) : '';
  };
}

/** What the studio calls it, in the reader's language, such as "Massage, one hour". */
export const useOfferName = () => {
  const copyOf = useCopy();
  const serviceOf = usePrivateService();
  return (offer: Offer): string => {
    const name = copyOf(offer)?.name ?? '';
    const service = serviceOf(offer, name);
    return service === '' ? name : `${service}, ${name}`;
  };
};

/** What it is, what it costs and what someone agrees to. */
export function AboutOffer({ offer }: { offer: Offer }) {
  const texts = useMessages().shopPage;
  const copy = useCopy()(offer);
  const name = useOfferName()(offer);
  const { money, price, more } = usePrice(offer);
  const use = useUse()(offer);
  const facts = [use, ...factsOf(offer.terms, money, texts), ...more].filter((fact) => fact !== '');
  return (
    <>
      <strong>{name}</strong>
      {price !== '' && ` · ${price}`}
      {copy?.summary != null && copy.summary !== '' && <p>{copy.summary}</p>}
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
    </>
  );
}

/** For a private session whose time is kept. The server knows what is due: all of it, or a deposit. */
export function PayWhatIsDue({ studioId, bookingId }: { studioId: string; bookingId: string }) {
  const texts = useMessages().bookingPage;
  return (
    <StartToPay studioId={studioId} bookingId={bookingId} lines={[]}>
      {texts.payNow}
    </StartToPay>
  );
}

function StartToPay({
  studioId,
  bookingId,
  lines,
  said,
  children,
}: {
  studioId: string;
  bookingId: string;
  lines: Schemas['SaleLine'][];
  said?: string;
  children: string;
}) {
  const { leave } = usePlatform();
  return (
    <ActButton
      path="/api/v1/checkout/start"
      {...(said === undefined ? {} : { said })}
      input={{
        studio_id: studioId,
        lines,
        code: null,
        use_credit: false,
        booking_id: bookingId,
        site_data: {},
      }}
      onDone={({ order }) => {
        // That page may load a form of Stripe, so it is loaded anew.
        leave(`/pay/${order.order_id}`);
      }}
    >
      {children}
    </ActButton>
  );
}

/** Each of the things that pay for a place that is kept, with a button that goes on to paying. */
export function PayForPlace({
  studioId,
  bookingId,
  person,
  offers,
}: {
  studioId: string;
  bookingId: string;
  person: string;
  /** The products that pay for it, as the server says. */
  offers: readonly string[];
}) {
  const texts = useMessages();
  const nameOf = useOfferName();
  const reading = useRead('/api/v1/products', { studio_id: studioId });
  if (offers.length === 0) {
    return <p>{texts.bookingPage.payFirst}</p>;
  }
  return (
    <Shown reading={reading}>
      {({ items }) => (
        <List>
          {items
            .filter(({ product_id }) => offers.includes(product_id))
            .map((offer) => (
              <Item
                key={offer.product_id}
                actions={
                  <StartToPay
                    studioId={studioId}
                    bookingId={bookingId}
                    said={texts.shopPage.buyThis(nameOf(offer))}
                    lines={[
                      {
                        product_id: offer.product_id,
                        quantity: 1,
                        for_person_id: person,
                        amount: null,
                      },
                    ]}
                  >
                    {texts.shopPage.buy}
                  </StartToPay>
                }
              >
                <AboutOffer offer={offer} />
              </Item>
            ))}
        </List>
      )}
    </Shown>
  );
}
