import { PROBLEMS } from '../generated.ts';
import { type Fields, fieldsOf, isFields, isList, type Json, parse, textOf } from '../json.ts';
import type { Around, Shown, Spot, Tried, Visit } from './browser.ts';
import type { Facts } from './facts.ts';
import { type Amount, clock, clocksIn, money, moneyIn, unitsIn } from './reading.ts';

/** What is wrong with a website, for whoever builds it. */
export interface Finding {
  readonly rule: string;
  readonly where: string;
  readonly seen: string;
  readonly expected: string;
}
/** What each rule looks for. The names never change, because tests count on them. */
export const RULES = {
  page_loads: 'The page comes, and its scripts run.',
  uses_openmind: 'The page loads something of this Openmind.',
  website_listed: 'The studio has listed the address of the website.',
  policy_allows_us: 'The Content-Security-Policy of the website lets Openmind in.',
  calls_work: 'Openmind refuses no call of the page because of a mistake in it.',
  price_is_right: 'What stands beside a name is its price.',
  time_is_right: 'Classes stand at their times, by the clock of the studio.',
  no_card_field: 'Cards are typed only into the payment box of Openmind.',
  no_secret: 'No key is in the page or its scripts.',
  keyboard_reaches: 'What can be pressed can be reached without a mouse.',
} as const;
export type Rule = keyof typeof RULES;

const found = (rule: Rule, where: string, seen: string, expected: string): Finding => ({
  rule,
  where,
  seen,
  expected,
});

export function loads({ address, failed, errors }: Visit): readonly Finding[] {
  if (failed !== null) {
    return [found('page_loads', address, failed, 'A page that a visitor can open.')];
  }
  return [...new Set(errors)].map((error) =>
    found('page_loads', address, error, 'No error that nothing in the page catches.'),
  );
}

/** Whether a policy lets that address in. Without a rule for it, everything is let in. */
export function letsIn(policy: string, directive: string, origin: string): boolean {
  const rules = new Map(
    policy
      .split(';')
      .map((rule) => rule.trim().split(/\s+/))
      .map(([name = '', ...sources]) => [name.toLowerCase(), sources]),
  );
  const fallback = directive === 'frame-src' ? rules.get('child-src') : undefined;
  const sources = rules.get(directive) ?? fallback ?? rules.get('default-src');
  return sources?.some((source) => isMatch(source.toLowerCase(), new URL(origin))) ?? true;
}

const SOURCE = /^(?:(?<scheme>[a-z]+:)\/\/)?(?<name>[^/:]+)(?::(?<at>\d+|\*))?/;

/** `*.example.com` stands for every name below it, but not for itself. */
const isNamed = (name: string, hostname: string) =>
  name === '*' || (name.startsWith('*.') ? hostname.endsWith(name.slice(1)) : name === hostname);
/** What is let in without a lock is let in with one too. */
const isScheme = (scheme: string, protocol: string) =>
  scheme === protocol || (scheme === 'http:' && protocol === 'https:');
const portOf = ({ protocol, port }: URL) => port || (protocol === 'https:' ? '443' : '80');

/** Without a port, only the usual one is let in. */
function isPort(at: string | undefined, url: URL): boolean {
  const usual = url.protocol === 'https:' ? ['443', '80'] : ['80'];
  return at === undefined
    ? url.port === ''
    : at === '*' || [portOf(url), ...(url.port === '' ? usual : [])].includes(at);
}

function isMatch(source: string, url: URL): boolean {
  if (source === '*') {
    return true;
  }
  if (/^https?:$/.test(source)) {
    return isScheme(source, url.protocol);
  }
  const { scheme = url.protocol, name = '', at } = SOURCE.exec(source)?.groups ?? {};
  return isScheme(scheme, url.protocol) && isNamed(name, url.hostname) && isPort(at, url);
}

const KINDS: Readonly<Record<string, readonly string[]>> = {
  'script-src': ['Script'],
  'connect-src': ['Fetch', 'XHR'],
  'frame-src': ['Document'],
};

/** The browser knows best. Only what the page did not try yet is read from its policy. */
export function policies(visit: Visit, shown: Shown, origin: string): readonly Finding[] {
  if (new URL(visit.address).origin === origin) {
    return [];
  }
  const all = [...visit.policies, ...shown.policies];
  return Object.entries(KINDS)
    .filter(([directive, kinds]) => {
      const isOurs = ({ kind, address }: Tried) =>
        kinds.includes(kind) && URL.parse(address)?.origin === origin;
      if (visit.came.some(isOurs) || visit.blocked.some(isOurs)) {
        return !visit.came.some(isOurs);
      }
      // A page that asks by itself needs no script of ours.
      return directive !== 'script-src' && !all.every((one) => letsIn(one, directive, origin));
    })
    .map(([directive]) =>
      found('policy_allows_us', directive, 'It is blocked there.', `${directive} … ${origin}`),
    );
}

const forBuilder = (code: string) => PROBLEMS[code]?.includes('For its builder') === true;
const MISTAKES = ['unreadable_request', 'wrong_fields', 'needs_idempotency_key', 'key_used_before'];

/** Refusals that say something about the page. Others, such as a full class, are everyday life. */
export function calls({ refused }: Visit, origin: string): readonly Finding[] {
  return refused
    .filter(({ address }) => new URL(address).origin === origin)
    .map(({ address, body }) => ({ address, code: textOf(fieldsOf(parse(body))['code']) }))
    .filter(({ code }) => forBuilder(code) || MISTAKES.includes(code))
    .map(({ address, code }) =>
      found('calls_work', new URL(address).pathname, code, PROBLEMS[code] ?? 'No such answer.'),
    );
}

/** The nearest that says anything, as long as it tells of nothing else. */
function nearest<T>(
  { name, around }: Spot,
  others: readonly string[],
  read: (around: Around) => readonly T[],
): readonly T[] {
  // `Flow` also stands in `Slow Flow`, which is another class.
  const isOther = (text: string) =>
    others.some((other) => text.replaceAll(name, '').includes(other)) ||
    others.some((other) => other.includes(name) && text.includes(other));
  for (const one of around) {
    if (isOther(one.text)) {
      return [];
    }
    const all = read(one);
    if (all.length > 0) {
      return all;
    }
  }
  return [];
}

/** Where the sign touches a number, that is the one that was meant. */
function saidOf(seen: readonly Amount[]): string {
  const tight = seen.filter(({ said }) => !/\s/.test(said));
  return [...new Set((tight.length > 0 ? tight : seen).map(({ said }) => said))].join(', ');
}

export function prices(spots: readonly Spot[], { priced }: Facts): readonly Finding[] {
  const names = priced.flatMap((one) => one.names);
  return spots.flatMap((spot) => {
    // Two things can have the same name.
    const own = priced.filter((one) => one.names.includes(spot.name));
    const [first] = own;
    if (first === undefined) {
      return [];
    }
    const others = names.filter((name) => name !== spot.name);
    const seen = nearest(spot, others, ({ text }) => moneyIn(text, first.currency));
    const isRight = seen.some(({ amount }) => own.some((one) => one.amounts.includes(amount)));
    const expected = own.map(({ amounts: [price = 0] }) => money(price, first.currency));
    return seen.length === 0 || isRight
      ? []
      : [
          found(
            'price_is_right',
            spot.where,
            `${spot.name}: ${saidOf(seen)}`,
            expected.join(' or '),
          ),
        ];
  });
}

interface Said {
  readonly said: string;
  readonly isRight: boolean;
}

/** Only a moment within the schedule can be told to be wrong. */
function moment(text: string, moments: ReadonlySet<number>, facts: Facts): readonly Said[] {
  const at = /T\d{2}:\d{2}.*(?:Z|[+-]\d{2}:?\d{2})$/.test(text) ? Date.parse(text) : Number.NaN;
  return at > facts.from && at < facts.until ? [{ said: text, isRight: moments.has(at) }] : [];
}

export function times(spots: readonly Spot[], facts: Facts): readonly Finding[] {
  const names = facts.timed.flatMap((one) => one.names);
  return spots.flatMap((spot) => {
    const own = facts.timed.filter((one) => one.names.includes(spot.name));
    const moments = new Set(own.flatMap((one) => [...one.moments]));
    const clocks = new Set(own.flatMap((one) => [...one.clocks]));
    const others = names.filter((name) => name !== spot.name);
    const seen = nearest(spot, others, (around): readonly Said[] => {
      const exact = around.times.flatMap((text) => moment(text, moments, facts));
      const read = clocksIn(around.text).map(({ said, at }) => ({
        said,
        isRight: at.some((one) => clocks.has(one)),
      }));
      // What is written for programs may be right, while visitors read their own clock.
      return exact.some(({ isRight }) => !isRight) ? exact : read;
    });
    const isRight = seen.length === 0 || seen.some((one) => one.isRight);
    const expected = [...clocks].sort((a, b) => a - b).map(clock);
    return own.length === 0 || isRight
      ? []
      : [
          found(
            'time_is_right',
            spot.where,
            `${spot.name}: ${seen.map(({ said }) => said).join(', ')}`,
            `It begins or ends at ${expected.join(', ')} by the clock of the studio.`,
          ),
        ];
  });
}

/** Everything in a tree of JSON that has fields. */
function within(value: Json | undefined): readonly Fields[] {
  if (isList(value)) {
    return value.flatMap(within);
  }
  return isFields(value) ? [value, ...Object.values(value).flatMap(within)] : [];
}

const untrue = (rule: Rule, one: Fields, said: string) =>
  found(
    rule,
    'application/ld+json',
    `${textOf(one['name'])}: ${said}`,
    'The same as in the snapshot, whose `schema_org` can be copied.',
  );

function toldTimes(one: Fields, facts: Facts): readonly Finding[] {
  const own = facts.timed.filter(({ names }) => names.includes(textOf(one['name'])));
  const moments = new Set(own.flatMap((timed) => [...timed.moments]));
  const starts = own.length === 0 ? [] : moment(textOf(one['startDate']), moments, facts);
  return starts
    .filter(({ isRight }) => !isRight)
    .map(({ said }) => untrue('time_is_right', one, said));
}

const NUMBER = /^\s*-?\d+(?:\.\d+)?\s*$/;

function toldPrices(one: Fields, { priced }: Facts): readonly Finding[] {
  const own = priced.filter(({ names }) => names.includes(textOf(one['name'])));
  return within(one['offers']).flatMap((offer) => {
    const currency = textOf(offer['priceCurrency']);
    const same = own.filter((product) => product.currency === currency);
    const said = offer['price'];
    const price = typeof said === 'number' ? String(said) : textOf(said);
    const units = unitsIn(price);
    const isRight = same.some(({ amounts }) => units !== null && amounts.includes(units));
    return same.length === 0 || !NUMBER.test(price) || isRight
      ? []
      : [untrue('price_is_right', one, `${price} ${currency}`)];
  });
}

/** What search engines are told has to be as true as what visitors see. */
export const told = ({ told: texts }: Shown, facts: Facts): readonly Finding[] =>
  texts
    .flatMap((text) => within(parse(text)))
    .flatMap((one) => [...toldTimes(one, facts), ...toldPrices(one, facts)]);

const CARD = /card.?(?:number|no\b)|\bcvc\b|\bcvv\b|n[uú]mero de (?:la )?tarjeta/iu;
/** Other cards have numbers too. */
const OTHER =
  /autocomplete=one-time-code|gift|regalo|member|loyalty|library|\bid.card|socio|puntos/iu;
const isCard = (about: string) =>
  /autocomplete=(?:\S+ )*cc-/u.test(about) || (CARD.test(about) && !OTHER.test(about));

/** A card form of someone else. Ours has it inside of the box, where the page can't see it. */
const FORMS = ['js.stripe.com', 'square.site', 'squarecdn.com', 'squareup.com', 'paypal.com'];

export function cards({ fields, frames }: Shown): readonly Finding[] {
  const expected = 'The payment box: `mountPaymentBox` of the SDK.';
  const typed = fields
    .filter(({ about }) => isCard(about))
    .map(({ where }) => found('no_card_field', where, 'A field for a card.', expected));
  const framed = frames
    .map((frame) => URL.parse(frame)?.hostname ?? '')
    .filter((host) => FORMS.some((form) => host === form || host.endsWith(`.${form}`)))
    .map((host) => found('no_card_field', 'iframe', `A form of ${host}.`, expected));
  return [...typed, ...framed];
}

/** Of Stripe, and of Openmind: what it is for, the id it belongs to, and the proof. */
const SECRET =
  /\b(?:[sr]k_(?:live|test)_[A-Za-z0-9]{16}|om[ak]\.[\w-]{43}(?![\w-])|o(?:mr|sk|st)\.[a-z]{2,4}_[0-9a-z]{26}\.[\w.-]{32})/g;

/** Drawn by chance. The name of something in a program has no number, or no capital. */
const isDrawn = (text: string) =>
  [/\d/, /[a-z]/].every((kind) => kind.test(text.slice(4))) && !/__[A-Z]/.test(text);

/** Says only how it begins, because what we print is often kept. */
export function secrets({ sources }: Visit): readonly Finding[] {
  return sources.flatMap(({ address, text }) =>
    [...new Set(text.match(SECRET))]
      .filter(isDrawn)
      .map((secret) =>
        found(
          'no_secret',
          address,
          `${secret.slice(0, 8)}…`,
          'Nothing here needs a key. Take it out, and have the studio end it, because it was public.',
        ),
      ),
  );
}

export const reached = ({ unreachable }: Visit): readonly Finding[] =>
  unreachable.map((where) =>
    found(
      'keyboard_reaches',
      where,
      'Only a mouse can press it.',
      'A <button>, or an <a> with an address.',
    ),
  );
