type Fields = Readonly<Record<string, unknown>>;

const isFields = (value: unknown): value is Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
const fieldsOf = (value: unknown): Fields => (isFields(value) ? value : {});
const listOf = (value: unknown): readonly unknown[] => (Array.isArray(value) ? value : []);

const SCHEMAS = '#/components/schemas/';

type Found = Readonly<{ name: string; isMoney: boolean }>;

/** Every number in what an action takes, by the name of its field, and whether it is an amount. */
function numbersIn(schema: unknown, name: string, all: Fields, seen: readonly string[]): Found[] {
  if (!isFields(schema)) {
    return [];
  }
  const target = schema['$ref'];
  if (typeof target === 'string') {
    const type = target.slice(SCHEMAS.length);
    return seen.includes(type) ? [] : numbersIn(all[type], name, all, [...seen, type]);
  }
  const types = [schema['type']].flat();
  const own = types.includes('integer') || types.includes('number');
  const parts = ['oneOf', 'anyOf', 'allOf'].flatMap((key) => listOf(schema[key]));
  return [
    ...(own ? [{ name, isMoney: schema['format'] === 'cents' }] : []),
    ...[...parts, schema['items'], schema['additionalProperties']].flatMap((part) =>
      numbersIn(part, name, all, seen),
    ),
    ...Object.entries(fieldsOf(schema['properties'])).flatMap(([key, part]) =>
      numbersIn(part, key, all, seen),
    ),
  ];
}

function amountsOf(action: string, input: unknown, all: Fields): readonly string[] {
  const found = numbersIn(input, '', all, []);
  const amounts = new Set(found.filter(({ isMoney }) => isMoney).map(({ name }) => name));
  const both = found.find(({ name, isMoney }) => !isMoney && amounts.has(name));
  if (both !== undefined) {
    throw new Error(`${both.name} of ${action} is an amount in one place and none in another`);
  }
  return [...amounts].sort();
}

/** Which fields of each action hold an amount, for the screen where a person approves it. */
export function moneyFields(description: string): string {
  const api = fieldsOf(JSON.parse(description));
  const all = fieldsOf(fieldsOf(api['components'])['schemas']);
  const lines = Object.values(fieldsOf(api['paths'])).flatMap((methods) => {
    const { operationId: action, requestBody: body } = fieldsOf(fieldsOf(methods)['post']);
    const json = fieldsOf(fieldsOf(fieldsOf(body)['content'])['application/json']);
    const amounts = typeof action === 'string' ? amountsOf(action, json['schema'], all) : [];
    return amounts.length === 0
      ? []
      : [`  ${String(action)}: [${amounts.map((name) => `'${name}'`).join(', ')}],`];
  });
  if (lines.length === 0) {
    throw new Error('the API description has no amount');
  }
  return [
    '// Made by `npm run gen`. Do not edit.',
    'export const AMOUNTS: Readonly<Record<string, readonly string[]>> = {',
    ...lines.sort(),
    '};',
    '',
  ].join('\n');
}
