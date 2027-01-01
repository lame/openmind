/**
 * What a request may hold, made from the types that the server reads it into. So a person hears while
 * they type what the server would say after they sent it.
 */
export type Rule =
  /** Words, up to so many letters. `line` has no line ends, and `text` is only counted. */
  | {
      readonly is: 'line' | 'lines' | 'text';
      readonly least?: number;
      readonly most?: number;
    }
  /** A new password. Every letter counts, also spaces at its ends. */
  | { readonly is: 'password'; readonly least?: number; readonly most?: number }
  /** Something with a form of its own, such as an email address: one of `Rules.kinds`. */
  | { readonly is: 'kind'; readonly kind: string; readonly maybe?: true }
  | { readonly is: 'whole'; readonly least: number; readonly most?: number }
  /** A number of cents, which nobody types as such. */
  | { readonly is: 'money'; readonly least: number; readonly most?: number }
  | { readonly is: 'list'; readonly of: Rule }
  | { readonly is: 'map'; readonly of: Rule }
  | { readonly is: 'fields'; readonly of: Readonly<Record<string, Rule>> }
  /** The first one whose fixed words are all there. */
  | { readonly is: 'either'; readonly of: readonly Rule[] }
  | { readonly is: 'word'; readonly word: string }
  /** One that several requests share: one of `Rules.shared`. */
  | { readonly is: 'shared'; readonly name: string };

export interface Rules {
  readonly kinds: Readonly<Record<string, { readonly pattern: string; readonly most: number }>>;
  readonly shared: Readonly<Record<string, Rule>>;
  /** By the address of the action. */
  readonly paths: Readonly<Record<string, Rule>>;
}

export interface Mistake {
  /** Those of the server that can be told from what was typed alone. */
  readonly code: 'missing' | 'too_short' | 'too_long' | 'wrong_form' | 'well_known';
  /** What it should have been, for a text that says so. */
  readonly kind?: string | undefined;
  readonly least?: number | undefined;
  readonly most?: number | undefined;
  /** Words of its own, where the form knows better what is wrong. */
  readonly text?: string | undefined;
}

export interface Found extends Mistake {
  /** The name that the server uses. */
  readonly field: string;
  /** The same with the language or the place in a list, for a form that asks for several. */
  readonly exact: string;
  /** What it is now, to tell which of several fields it came from. */
  readonly value?: string | number;
  /** It is a 0, which stands for what is no number. A mistake only if something else was typed. */
  readonly isZero?: true;
  /** The form refuses it by itself, whatever the server's types would say. */
  readonly isOwn?: true;
}

/** Fields that hold the same again for each language. The language is no part of a name. */
const BY_LANGUAGE = ['copy', 'letters'];

const lettersIn = (text: string): number => Array.from(text).length;
// Not `trim`, which takes a few other signs for spaces than the server does.
const trimmed = (text: string): string =>
  text.replace(/^\p{White_Space}+/u, '').replace(/\p{White_Space}+$/u, '');
/** Without spaces at the end of each line. */
const withEnds = (text: string): string =>
  text
    .split(/\r?\n/)
    .map((line) => line.replace(/\p{White_Space}+$/u, ''))
    .join('\n');

const tooMany = (text: string, { least = 0, most }: { least?: number; most?: number }) => {
  const letters = lettersIn(text);
  if (letters < least) {
    return letters === 0 ? 'missing' : 'too_short';
  }
  return most !== undefined && letters > most ? 'too_long' : null;
};

type Words = Extract<Rule, { is: 'line' | 'lines' | 'text' }>;

function wrongWords(rule: Words, typed: string): Mistake[] {
  const text = rule.is === 'lines' ? trimmed(withEnds(typed)) : trimmed(typed);
  const code = tooMany(text, rule);
  if (code !== null) {
    return [{ code, least: rule.least, most: rule.most }];
  }
  // A tab before the first word of several lines is one more than the server takes.
  const odd =
    rule.is === 'lines'
      ? /[^\P{Cc}\n]/u.test(withEnds(typed))
      : rule.is === 'line' && /\p{Cc}/u.test(text);
  return odd ? [{ code: 'wrong_form', kind: rule.is }] : [];
}

/** Few different letters, or digits alone, are among the first that anyone tries. */
function wrongPassword(rule: Extract<Rule, { is: 'password' }>, typed: string): Mistake[] {
  const code = tooMany(typed, rule);
  if (code !== null) {
    return [{ code, least: rule.least, most: rule.most }];
  }
  const kinds = new Set(typed.toLowerCase().match(/[\p{Alphabetic}\p{N}]/gu));
  const isOfDigits = [...kinds].every((one) => /[0-9]/.test(one));
  return kinds.size < 4 || isOfDigits ? [{ code: 'well_known' }] : [];
}

/** Whether a text can be read as one of the kinds. */
export function isLike({ pattern, most }: Rules['kinds'][string], typed: string): boolean {
  const text = trimmed(typed);
  return lettersIn(text) <= most && new RegExp(pattern, 'u').test(text);
}

function wrongKind(rules: Rules, kind: string, typed: string): Mistake[] {
  if (trimmed(typed) === '') {
    return [{ code: 'missing' }];
  }
  const looks = rules.kinds[kind];
  return looks === undefined || isLike(looks, typed) ? [] : [{ code: 'wrong_form', kind }];
}

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

interface Place {
  readonly field: string;
  readonly exact: string;
}

const under = ({ field, exact }: Place, key: string, isNamed = true): Place => ({
  field: isNamed ? [field, key].filter(Boolean).join('.') : field,
  exact: [exact, key].filter(Boolean).join('.'),
});

/** Whether the fixed words of a request are those of this rule. */
function isOf(rules: Rules, rule: Rule, value: unknown): boolean {
  if (rule.is === 'shared') {
    const shared = rules.shared[rule.name];
    return shared !== undefined && isOf(rules, shared, value);
  }
  if (rule.is === 'word') {
    return value === rule.word;
  }
  return (
    rule.is !== 'fields' ||
    (isRecord(value) &&
      Object.entries(rule.of).every(([key, one]) => one.is !== 'word' || value[key] === one.word))
  );
}

function inMap(rules: Rules, rule: Rule, value: unknown, at: Place): Found[] {
  if (!isRecord(value)) {
    return [];
  }
  const last = at.field.split('.').at(-1) ?? '';
  return Object.entries(value).flatMap(([key, one]) =>
    hold(rules, rule, one, under(at, key, !(BY_LANGUAGE.includes(last) && isRecord(one)))),
  );
}

function wrongNumber(
  rule: Extract<Rule, { is: 'whole' | 'money' }>,
  number: number,
  at: Place,
): Found[] {
  const { least, most } = rule;
  const mistake = {
    ...at,
    value: number,
    code: 'wrong_form',
    kind: rule.is,
    least,
    most,
  } as const;
  const fits =
    Number.isInteger(number) && number >= least && (most === undefined || number <= most);
  if (!fits) {
    return [mistake];
  }
  return number === 0 ? [{ ...mistake, isZero: true }] : [];
}

const inPlace = (at: Place, value: unknown, wrong: (text: string) => Mistake[]): Found[] =>
  typeof value === 'string' ? wrong(value).map((mistake) => ({ ...at, value, ...mistake })) : [];

type Outer = Extract<Rule, { is: 'list' | 'map' | 'fields' | 'either' | 'shared' }>;

const START: Place = { field: '', exact: '' };
const isWords = (rule: Rule): rule is Words => ['line', 'lines', 'text'].includes(rule.is);

/** The rules that stand around others. */
function holdInside(rules: Rules, rule: Outer, value: unknown, at: Place): Found[] {
  if (rule.is === 'shared') {
    const shared = rules.shared[rule.name];
    return shared === undefined ? [] : hold(rules, shared, value, at);
  }
  if (rule.is === 'either') {
    const own = rule.of.find((one) => isOf(rules, one, value));
    return own === undefined ? [] : hold(rules, own, value, at);
  }
  if (rule.is === 'list') {
    const items: readonly unknown[] = Array.isArray(value) ? value : [];
    return items.flatMap((one, place) =>
      hold(rules, rule.of, one, under(at, String(place), false)),
    );
  }
  if (rule.is === 'map') {
    return inMap(rules, rule.of, value, at);
  }
  return isRecord(value)
    ? Object.entries(rule.of).flatMap(([key, one]) => hold(rules, one, value[key], under(at, key)))
    : [];
}

/** Everything in a request that the server would not take. What was left out is no mistake here. */
export function hold(rules: Rules, rule: Rule, value: unknown, at: Place = START): Found[] {
  if (rule.is === 'word') {
    return [];
  }
  if (rule.is === 'whole' || rule.is === 'money') {
    return typeof value === 'number' ? wrongNumber(rule, value, at) : [];
  }
  if (rule.is === 'password') {
    return inPlace(at, value, (text) => wrongPassword(rule, text));
  }
  if (rule.is === 'kind') {
    const mayBeEmpty = rule.maybe === true;
    return inPlace(at, value, (text) =>
      mayBeEmpty && trimmed(text) === '' ? [] : wrongKind(rules, rule.kind, text),
    );
  }
  return isWords(rule)
    ? inPlace(at, value, (text) => wrongWords(rule, text))
    : holdInside(rules, rule, value, at);
}
