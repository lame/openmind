import type { Rule, Rules } from '../../web/src/domain/rules/rules.ts';

type Fields = Readonly<Record<string, unknown>>;

const isFields = (value: unknown): value is Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
export const fieldsOf = (value: unknown): Fields => (isFields(value) ? value : {});
export const listOf = (value: unknown): readonly unknown[] => (Array.isArray(value) ? value : []);
const numberOf = (value: unknown): number | undefined =>
  typeof value === 'number' ? value : undefined;
const textOf = (value: unknown): string | undefined =>
  typeof value === 'string' ? value : undefined;

const SCHEMAS = '#/components/schemas/';
/** The largest number that the server can read into each. */
const LARGEST: Readonly<Record<string, number>> = {
  uint8: 255,
  uint16: 65_535,
  uint32: 4_294_967_295,
};

type Kinds = Map<string, Rules['kinds'][string]>;

const isNull = (schema: unknown): boolean => fieldsOf(schema)['type'] === 'null';
const typesOf = (schema: Fields): readonly unknown[] =>
  Array.isArray(schema['type']) ? listOf(schema['type']) : [schema['type']];

/** The name of a form. Two that look different can't be told apart by the name of one. */
function named(kind: string, looks: Rules['kinds'][string], kinds: Kinds): string {
  const before = kinds.get(kind);
  const isFree = before === undefined || before.pattern === looks.pattern;
  const name = isFree ? kind : `${kind}_2`;
  kinds.set(name, looks);
  return name;
}

function textRule(schema: Fields, kinds: Kinds): Rule | null {
  const kind = textOf(schema['x-typed']);
  const [least, most] = [numberOf(schema['minLength']), numberOf(schema['maxLength'])];
  const pattern = textOf(schema['pattern']);
  const limits = {
    ...(least !== undefined && { least }),
    ...(most !== undefined && { most }),
  };
  if (kind === 'line' || kind === 'lines' || kind === 'password') {
    return { is: kind, ...limits };
  }
  if (kind !== undefined && pattern !== undefined) {
    const looks = { pattern, most: most ?? Number.MAX_SAFE_INTEGER };
    return { is: 'kind', kind: named(kind, looks, kinds) };
  }
  return Object.keys(limits).length === 0 ? null : { is: 'text', ...limits };
}

function wholeRule(schema: Fields): Rule | null {
  const format = textOf(schema['format']) ?? '';
  const least = numberOf(schema['minimum']);
  const most = numberOf(schema['maximum']) ?? LARGEST[format];
  if (least === undefined && most === undefined) {
    return null;
  }
  return {
    is: format === 'cents' ? 'money' : 'whole',
    least: least ?? 0,
    ...(most !== undefined && { most }),
  };
}

function objectRule(schema: Fields, kinds: Kinds): Rule | null {
  const named = Object.entries(fieldsOf(schema['properties'])).flatMap(([key, one]) => {
    const rule = ruleOf(one, kinds);
    return rule === null ? [] : [[key, rule] as const];
  });
  if (named.length > 0) {
    return { is: 'fields', of: Object.fromEntries(named) };
  }
  const rest = ruleOf(schema['additionalProperties'], kinds);
  return rest === null ? null : { is: 'map', of: rest };
}

function eitherRule(schemas: readonly unknown[], kinds: Kinds): Rule | null {
  const filled = schemas.filter((one) => !isNull(one));
  const rules = filled.map((one) => ruleOf(one, kinds));
  if (filled.length === 1) {
    const only = rules[0] ?? null;
    return only?.is === 'kind' ? { ...only, maybe: true } : only;
  }
  // One without any rule still has to be there, or the next one would stand for it.
  return {
    is: 'either',
    of: rules.map((rule) => rule ?? { is: 'fields', of: {} }),
  };
}

function typedRule(schema: Fields, kinds: Kinds): Rule | null {
  const types = typesOf(schema);
  if (types.includes('string')) {
    const rule = textRule(schema, kinds);
    return rule?.is === 'kind' && types.includes('null') ? { ...rule, maybe: true } : rule;
  }
  if (types.includes('integer')) {
    return wholeRule(schema);
  }
  if (types.includes('array')) {
    const of = ruleOf(schema['items'], kinds);
    return of === null ? null : { is: 'list', of };
  }
  return objectRule(schema, kinds);
}

/** What is to check in something, or `null` if the types in the browser say it all. */
function ruleOf(schema: unknown, kinds: Kinds): Rule | null {
  if (!isFields(schema)) {
    return null;
  }
  const target = textOf(schema['$ref']);
  if (target !== undefined) {
    return { is: 'shared', name: target.slice(SCHEMAS.length) };
  }
  const word = textOf(schema['const']);
  if (word !== undefined) {
    return { is: 'word', word };
  }
  const either = [...listOf(schema['oneOf']), ...listOf(schema['anyOf'])];
  return either.length > 0 ? eitherRule(either, kinds) : typedRule(schema, kinds);
}

/** The rules right inside of one. */
function inside(rule: Rule): readonly Rule[] {
  if (rule.is === 'list' || rule.is === 'map') {
    return [rule.of];
  }
  if (rule.is === 'either') {
    return rule.of;
  }
  return rule.is === 'fields' ? Object.values(rule.of) : [];
}

/** The shared rules that a rule leads to. */
const namesIn = (rule: Rule): string[] =>
  rule.is === 'shared' ? [rule.name] : inside(rule).flatMap(namesIn);

const OUTER: readonly Rule['is'][] = ['list', 'map', 'either', 'fields'];

/** Whether anything can be wrong in it. `seen` are those that are being asked already. */
function checks(rule: Rule, shared: ReadonlyMap<string, Rule>, seen: readonly string[]): boolean {
  if (rule.is === 'shared') {
    const own = seen.includes(rule.name) ? undefined : shared.get(rule.name);
    return own !== undefined && checks(own, shared, [...seen, rule.name]);
  }
  return OUTER.includes(rule.is)
    ? inside(rule).some((one) => checks(one, shared, seen))
    : rule.is !== 'word';
}

/** Without what has nothing to check. Fixed words stay, because they tell one request from another. */
function slim(rule: Rule, shared: ReadonlyMap<string, Rule>): Rule {
  if (rule.is === 'list' || rule.is === 'map') {
    return { ...rule, of: slim(rule.of, shared) };
  }
  if (rule.is === 'either') {
    return { ...rule, of: rule.of.map((one) => slim(one, shared)) };
  }
  if (rule.is !== 'fields') {
    return rule;
  }
  const kept = Object.entries(rule.of).filter(
    ([, one]) => one.is === 'word' || checks(one, shared, []),
  );
  return {
    is: 'fields',
    of: Object.fromEntries(kept.map(([key, one]) => [key, slim(one, shared)])),
  };
}

const inputOf = (methods: unknown): unknown => {
  const post = fieldsOf(fieldsOf(methods)['post']);
  const content = fieldsOf(fieldsOf(post['requestBody'])['content']);
  return fieldsOf(content['application/json'])['schema'];
};

/** What the web app checks while someone types, from the API description. */
export function rulesOf(description: string): Rules {
  const api = fieldsOf(JSON.parse(description));
  const kinds: Kinds = new Map();
  const shared = new Map(
    Object.entries(fieldsOf(fieldsOf(api['components'])['schemas'])).flatMap(([name, schema]) => {
      const rule = ruleOf(schema, kinds);
      return rule === null ? [] : [[name, rule] as const];
    }),
  );
  const paths = Object.entries(fieldsOf(api['paths'])).flatMap(([path, methods]) => {
    const rule = ruleOf(inputOf(methods), kinds);
    return rule === null || !checks(rule, shared, []) ? [] : [[path, slim(rule, shared)] as const];
  });
  const used = new Set<string>();
  const left = paths.flatMap(([, rule]) => namesIn(rule));
  for (let name = left.pop(); name !== undefined; name = left.pop()) {
    const rule = shared.get(name);
    if (!used.has(name) && rule !== undefined) {
      used.add(name);
      left.push(...namesIn(slim(rule, shared)));
    }
  }
  const kept = [...used].sort().map((name) => [name, shared.get(name)] as const);
  return {
    kinds: Object.fromEntries([...kinds].sort(([one], [other]) => (one < other ? -1 : 1))),
    shared: Object.fromEntries(
      kept.flatMap(([name, rule]) => (rule === undefined ? [] : [[name, slim(rule, shared)]])),
    ),
    paths: Object.fromEntries(paths),
  };
}

/** As files for the web app, which reads the rules only once a form is there. */
export function rulesFile(description: string): string {
  const { shared, paths } = rulesOf(description);
  return [
    '// Made by `npm run gen`. Do not edit.',
    "import { kinds } from './kinds/generated.ts';",
    "import type { Rules } from './rules.ts';\n",
    `export const rules: Rules = { kinds, ...${JSON.stringify({ shared, paths }, null, 1)} };\n`,
  ].join('\n');
}

/** The kinds alone, for the room of an online meeting, which has one field and no form. */
export function kindsFile(description: string): string {
  return [
    '// Made by `npm run gen`. Do not edit.',
    "import type { Rules } from '../rules.ts';\n",
    `export const kinds = ${JSON.stringify(rulesOf(description).kinds, null, 1)} as const satisfies Rules['kinds'];\n`,
  ].join('\n');
}
