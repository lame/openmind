import type { SourceFile } from './files.ts';
import { fieldsOf, listOf } from './rules.ts';

/** The list of what is not checked while someone types, with the reason for each. */
export const LIST = 'docs/untyped-fields.md';

const ID = /^\^[a-z]{3}_/;
const typesIn = (type: unknown): readonly unknown[] => (Array.isArray(type) ? type : [type]);

/** Whether the description says what fits here, so that a browser can tell someone who types. */
function isTold(schema: Schema): boolean {
  const types = typesIn(schema['type']);
  const isText = types.includes('string');
  const isWhole = types.includes('integer') && schema['format'] !== 'cents';
  const isPicked = ['x-typed', 'enum', 'const'].some((key) => key in schema);
  return isPicked || (isText ? ID.test(String(schema['pattern'])) : !isWhole || isWithin(schema));
}

const isWithin = (schema: Schema): boolean => 'minimum' in schema && 'maximum' in schema;

type Schema = Readonly<Record<string, unknown>>;

/** What a schema is made of, each with its name. */
const partsOf = (schema: Schema, at: string): readonly (readonly [unknown, string])[] => [
  ...['oneOf', 'anyOf', 'allOf'].flatMap((key) =>
    listOf(schema[key]).map((one) => [one, at] as const),
  ),
  ...Object.entries(fieldsOf(schema['properties'])).map(
    ([name, one]) => [one, `${at}.${name}`] as const,
  ),
  ...['items', 'additionalProperties']
    .filter((key) => key in schema)
    .map((key) => [schema[key], at] as const),
];

/** The fields of all requests that a browser can't check, as `Type.field`. */
export function untoldFields(description: string): string[] {
  const api = fieldsOf(JSON.parse(description));
  const shared = fieldsOf(fieldsOf(api['components'])['schemas']);
  const seen = new Set<string>();
  const found = new Set<string>();
  const walk = (value: unknown, at: string): void => {
    const schema = fieldsOf(value);
    const target = schema['$ref'];
    if (typeof target !== 'string') {
      if (!isTold(schema)) {
        found.add(at);
      }
      for (const [part, name] of partsOf(schema, at)) {
        walk(part, name);
      }
      return;
    }
    const name = target.split('/').at(-1) ?? '';
    if (!seen.has(name)) {
      seen.add(name);
      walk(shared[name], name);
    }
  };
  for (const [path, methods] of Object.entries(fieldsOf(api['paths']))) {
    const body = fieldsOf(fieldsOf(fieldsOf(methods)['post'])['requestBody']);
    walk(fieldsOf(fieldsOf(body['content'])['application/json'])['schema'], path);
  }
  return [...found].sort();
}

/** The types themselves, with their tests. */
const TYPES = 'crates/contract/src/typed.rs';

/** `Option<Typed<_>>` without the reader that takes an empty field for one that was left out. */
export const blankFields = (files: readonly SourceFile[]): string[] =>
  files
    .filter(({ path }) => path.startsWith('crates/contract/src/') && path !== TYPES)
    .flatMap(({ path, text }) =>
      [...text.matchAll(/((?:^\s*#\[.*\]\n)*)^\s*(?:pub )?(\w+): Option<Typed/gm)]
        .filter(([, attributes = '']) => !attributes.includes('or_blank'))
        .map(([, , name = '']) => `${path} ${name}`),
    );

const FORM = 'web/src/parts/form.tsx';
const FORM_FROM_THERE = /import \{[^}]*\bForm\b[^}]*\} from '[^']*\/form\.tsx'/;

/** Screens with a form of their own, or with the shared one and nothing that checks it. */
export const uncheckedForms = (files: readonly SourceFile[]): string[] =>
  files
    .filter(({ path }) => /^web\/src\/.*(?<!\.test)\.tsx$/.test(path) && path !== FORM)
    .filter(({ text }) => {
      const uses = FORM_FROM_THERE.test(text) ? text.split(/<Form\s/).slice(1) : [];
      return text.includes('<form') || uses.some((one) => !/\bcheck=/.test(headOf(one)));
    })
    .map(({ path }) => path);

/** What stands in the first tag, up to the line that ends it. */
const headOf = (text: string): string => text.split(/^\s*>$/m)[0] ?? '';

const isFor = (pattern: string, one: string): boolean =>
  pattern === one ||
  (pattern.startsWith('*') && one.endsWith(pattern.slice(1))) ||
  (pattern.endsWith('*') && one.startsWith(pattern.slice(0, -1)));

/** Compares what is not checked with the rows of the list. A row can stand for all of a type. */
export function unlisted(found: readonly string[], list: string): string[] {
  const rows = [...list.matchAll(/^\| (`[^|]+`) \| [^|]+ \|$/gm)].flatMap(([, names = '']) =>
    [...names.matchAll(/`([^`]+)`/g)].map(([, name = '']) => name),
  );
  return [
    ...found
      .filter((one) => !rows.some((row) => isFor(row, one)))
      .map((one) => `nobody hears what is wrong here while they type, see ${LIST}: ${one}`),
    ...rows
      .filter((row) => !found.some((one) => isFor(row, one)))
      .map((row) => `in ${LIST}, but no longer needed there: ${row}`),
  ];
}
