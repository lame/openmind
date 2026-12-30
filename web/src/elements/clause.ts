import type { Schemas } from '../api/client.ts';

type Clause = Schemas['Clause'];
type Test = Clause['is'];

/** What is known of the one who asks, by kind. The `key` of each kind says which one it is. */
export type Who = Readonly<Record<string, Readonly<Record<string, unknown>>>>;

/** Of a list that is known of someone, only the first ones count. */
const MOST_LISTED = 100;

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
const own = (all: unknown, name: string): unknown =>
  isRecord(all) && Object.hasOwn(all, name) ? all[name] : undefined;

export function keyOf(who: Who, kind: string): string | undefined {
  const key = own(own(who, kind), 'key');
  return typeof key === 'string' && key !== '' ? key : undefined;
}

/** A step into a list by its place, or into something else by a name. */
function step(value: unknown, name: string): unknown {
  if (Array.isArray(value)) {
    const all: readonly unknown[] = value;
    return /^(0|[1-9]\d*)$/.test(name) ? all[Number(name)] : undefined;
  }
  return own(value, name);
}

function inside(known: unknown, path: string): unknown {
  const [first = '', ...rest] = path.replace(/^\/+/, '').split('/');
  // The key is no attribute, so only `key` itself asks for it.
  const start = first === 'key' ? undefined : own(known, first);
  const names = rest.map((name) => name.replaceAll('~1', '/').replaceAll('~0', '~'));
  return names.reduce(step, start);
}

/** `undefined` where it is not known. An attribute that begins with `/` goes inside. */
export function find(who: Who, kind: string, attribute: string): unknown {
  const known = own(who, kind);
  if (known === undefined) {
    return undefined;
  }
  if (attribute === 'key') {
    return keyOf(who, kind);
  }
  if (attribute === 'anonymous') {
    const said = own(known, attribute);
    return said === undefined ? false : said;
  }
  return (
    (attribute.startsWith('/') ? inside(known, attribute) : own(known, attribute)) ?? undefined
  );
}

/** What stands behind a dash in a version number. Numbers come before words. */
type Part = bigint | string;
interface Version {
  readonly numbers: readonly bigint[];
  readonly before: readonly Part[];
}

const LARGEST = 2n ** 64n;

const readPart = (text: string): Part => {
  const number = /^\+?\d+$/.test(text) ? BigInt(text.replace('+', '')) : LARGEST;
  return number < LARGEST ? number : text;
};

function readVersion(value: unknown): Version | undefined {
  const text = typeof value === 'string' ? (value.split('+')[0] ?? '') : '';
  const [, plain = '', behind] = /^([^-]*)(?:-(.*))?$/s.exec(text) ?? [];
  const parts = plain.split('.');
  const isPlain = parts.every((part) => /^\d+$/.test(part));
  const numbers = isPlain ? parts.map(BigInt) : [];
  if (parts.length > 3 || numbers.length === 0 || numbers.some((number) => number >= LARGEST)) {
    return undefined;
  }
  return {
    numbers: [0, 1, 2].map((place) => numbers[place] ?? 0n),
    before: behind === undefined ? [] : behind.split('.').map(readPart),
  };
}

/** By their letters as numbers. `<` puts some of them, such as an emoji, elsewhere. */
function orderOfWords(one: string, other: string): number {
  const [letters, facing] = [Array.from(one), Array.from(other)];
  const place = letters.findIndex((letter, at) => letter !== facing[at]);
  const [mine, theirs] = [letters[place]?.codePointAt(0), facing[place]?.codePointAt(0)];
  return mine === undefined || theirs === undefined
    ? Math.sign(letters.length - facing.length)
    : Math.sign(mine - theirs);
}

function orderOf(one: Part, other: Part): number {
  if (typeof one === 'string' && typeof other === 'string') {
    return orderOfWords(one, other);
  }
  if (typeof one !== typeof other) {
    return typeof one === 'bigint' ? -1 : 1;
  }
  return one === other ? 0 : one < other ? -1 : 1;
}

function orderOfParts(one: readonly Part[], other: readonly Part[]): number {
  for (const [place, part] of one.entries()) {
    const facing = other[place];
    const order = facing === undefined ? 1 : orderOf(part, facing);
    if (order !== 0) {
      return order;
    }
  }
  return Math.sign(one.length - other.length);
}

function orderOfVersions(one: Version, other: Version): number {
  const order = orderOfParts(one.numbers, other.numbers);
  // One with something behind a dash comes before the one without.
  const isBefore = Number(one.before.length === 0) - Number(other.before.length === 0);
  return order || isBefore || orderOfParts(one.before, other.before);
}

type Compare = (found: unknown, value: unknown) => boolean;

const texts =
  (fits: (found: string, value: string) => boolean): Compare =>
  (found, value) =>
    typeof found === 'string' && typeof value === 'string' && fits(found, value);
const numbers =
  (fits: (found: number, value: number) => boolean): Compare =>
  (found, value) =>
    typeof found === 'number' && typeof value === 'number' && fits(found, value);
const versions =
  (fits: (order: number) => boolean): Compare =>
  (found, value) => {
    const [one, other] = [readVersion(found), readVersion(value)];
    return one !== undefined && other !== undefined && fits(orderOfVersions(one, other));
  };

/** Those that a server decides itself. For a flag with another one it asks. */
const COMPARES: Readonly<Partial<Record<Test, Compare>>> = {
  one_of: (found, value) => found === value,
  starts_with: texts((found, value) => found.startsWith(value)),
  ends_with: texts((found, value) => found.endsWith(value)),
  contains: texts((found, value) => found.includes(value)),
  less: numbers((found, value) => found < value),
  at_most: numbers((found, value) => found <= value),
  greater: numbers((found, value) => found > value),
  at_least: numbers((found, value) => found >= value),
  version_is: versions((order) => order === 0),
  version_below: versions((order) => order < 0),
  version_above: versions((order) => order > 0),
};

/** Every question but `in_segment`. Someone of whom it is not known never fits, either way. */
export function fits({ kind, attribute, is, values, not }: Clause, who: Who) {
  const found = find(who, kind, attribute);
  const compare = COMPARES[is];
  if (found === undefined || compare === undefined) {
    return false;
  }
  const list: readonly unknown[] = Array.isArray(found) ? found.slice(0, MOST_LISTED) : [found];
  return values.some((value) => list.some((one) => compare(one, value))) !== not;
}
