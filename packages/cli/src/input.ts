import { usage } from './failure.ts';
import { type Fields, fieldsOf, isFields, isList, type Json, parse } from './json.ts';
import { choicesOf, fieldOf, isMap, itemOf, requiredOf, typesOf } from './schema.ts';

/** `--name value`, or `--name` alone. */
export interface Flag {
  readonly name: string;
  readonly value: string | null;
}

export const flagOf = (field: string) => `--${field.replaceAll('_', '-')}`;

const isYesOrNo = (schema: Fields) => typesOf(schema).has('boolean');

/** Finds the field that a flag means. A dot leads into an object: `--plan.time 09:30`. */
function find(name: string, schema: Fields): { path: readonly string[]; schema: Fields } | null {
  const path: string[] = [];
  let at = schema;
  for (const part of name.split('.')) {
    const field = isMap(at) ? part : part.replaceAll('-', '_');
    const next = fieldOf(at, field);
    if (next === undefined) {
      return null;
    }
    path.push(field);
    at = next;
  }
  return { path, schema: at };
}

/** Splits what was typed into flags. The schema says which of them take no value. */
export function readFlags(words: readonly string[], schema: Fields): readonly Flag[] {
  const flags: Flag[] = [];
  let at = 0;
  while (at < words.length) {
    const word = words[at] ?? '';
    at += 1;
    if (!word.startsWith('--')) {
      throw usage(`"${word}" stands alone. Each value needs its field, such as --name "${word}".`);
    }
    const [name, value] = split(word.slice(2));
    if (value !== null || standsAlone(name, schema, words[at])) {
      flags.push({ name, value });
    } else {
      flags.push({ name, value: words[at] ?? null });
      at += 1;
    }
  }
  return flags;
}

function split(word: string): readonly [string, string | null] {
  const mark = word.indexOf('=');
  return mark < 0 ? [word, null] : [word.slice(0, mark), word.slice(mark + 1)];
}

function standsAlone(name: string, schema: Fields, next: string | undefined): boolean {
  if (next === undefined || next.startsWith('--')) {
    return true;
  }
  const field = find(name, schema) ?? find(name.replace(/^no-/, ''), schema);
  return field !== null && isYesOrNo(field.schema) && !['true', 'false', 'null'].includes(next);
}

/** Builds what an action takes: first what was given whole, then each flag on top. */
export function build(whole: Fields, flags: readonly Flag[], schema: Fields): Fields {
  const input = flags.reduce((so_far, flag) => set(so_far, flag, schema), whole);
  const missing = requiredOf(schema).filter((name) => input[name] === undefined);
  if (missing.length > 0) {
    throw usage(`These are missing: ${missing.map(flagOf).join(', ')}.`);
  }
  return input;
}

function set(input: Fields, { name, value }: Flag, schema: Fields): Fields {
  const found = find(name, schema);
  if (found !== null) {
    const read = valueOf(name, value, found.schema);
    return put(input, found.path, read);
  }
  const no = name.startsWith('no-') ? find(name.slice(3), schema) : null;
  if (no !== null && value === null && isYesOrNo(no.schema)) {
    return put(input, no.path, false);
  }
  const known = Object.keys(fieldsOf(schema['properties'])).map(flagOf);
  throw usage(
    `There is no --${name} here.`,
    known.length === 0 ? 'This action takes nothing.' : `It takes ${known.join(', ')}.`,
  );
}

/** A list grows with each time its flag is given. */
function put(input: Fields, path: readonly string[], value: Json): Fields {
  const [first = '', ...rest] = path;
  if (rest.length > 0) {
    return { ...input, [first]: put(fieldsOf(input[first]), rest, value) };
  }
  const before = input[first];
  const isMore = isList(value) && isList(before);
  return { ...input, [first]: isMore ? [...before, ...value] : value };
}

function valueOf(name: string, text: string | null, schema: Fields): Json {
  if (typesOf(schema).has('array')) {
    const list = text?.trimStart().startsWith('[') === true ? parse(text) : undefined;
    return isList(list) ? list : [single(name, text, itemOf(schema))];
  }
  return single(name, text, schema);
}

function single(name: string, text: string | null, schema: Fields): Json {
  const types = typesOf(schema);
  if (text === null) {
    if (types.has('boolean')) {
      return true;
    }
    throw usage(`--${name} needs a value.`, `One that begins with -- is written --${name}=value.`);
  }
  if (text === 'null' && types.has('null')) {
    return null;
  }
  const read = types.has('string') ? text : parsed(text, types);
  if (read === undefined) {
    throw usage(`--${name} takes ${expected(types)}, not "${text}".`);
  }
  check(name, read, choicesOf(schema));
  return read;
}

function parsed(text: string, types: ReadonlySet<string>): Json | undefined {
  const value = parse(text);
  const fits =
    (types.has('boolean') && typeof value === 'boolean') ||
    (types.has('integer') && Number.isSafeInteger(value)) ||
    (types.has('number') && typeof value === 'number') ||
    (types.has('object') && isFields(value)) ||
    types.size === 0;
  return fits ? value : undefined;
}

function check(name: string, value: Json, choices: readonly string[]): void {
  if (typeof value === 'string' && choices.length > 0 && !choices.includes(value)) {
    throw usage(`--${name} is one of ${choices.join(', ')}, not "${value}".`);
  }
}

function expected(types: ReadonlySet<string>): string {
  const words: Readonly<Record<string, string>> = {
    boolean: 'true or false',
    integer: 'a whole number',
    number: 'a number',
    object: 'JSON, such as \'{"key": "value"}\'',
  };
  const all = [...types].map((type) => words[type]).filter((word) => word !== undefined);
  return all.join(' or ') || 'JSON';
}
