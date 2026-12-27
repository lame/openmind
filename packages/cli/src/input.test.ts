import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { build, readFlags } from './input.ts';
import { type Fields, fieldsOf, isFields, listOf, parse, textOf } from './json.ts';
import { OWN } from './run-action.ts';

const real = listOf(parse(readFileSync('generated/mcp-tools.json', 'utf8'))).filter(isFields);
const schemaOf = (name: string) =>
  fieldsOf(real.find((tool) => tool['name'] === name)?.['inputSchema']);

const read = (schema: Fields, ...words: readonly string[]) =>
  build({}, readFlags(words, schema), schema);

const some: Fields = {
  type: 'object',
  properties: {
    name: { type: 'string' },
    note: { type: ['string', 'null'] },
    many: { type: 'integer' },
    is_open: { type: 'boolean' },
    days: { type: 'array', items: { type: 'string', enum: ['monday', 'friday'] } },
    copy: {
      type: 'object',
      additionalProperties: { type: 'object', properties: { short_name: { type: 'string' } } },
    },
    kind: { oneOf: [{ const: 'class' }, { const: 'private' }] },
  },
};

it('reads each value as what its field takes', () => {
  expect(
    read(some, '--name', '12', '--note', 'null', '--many=-3', '--is-open', '--kind', 'class'),
  ).toEqual({ name: '12', note: null, many: -3, is_open: true, kind: 'class' });
});

it('takes a switch without a value, and one that is turned off', () => {
  expect(read(some, '--is-open', '--name', 'a')).toEqual({ is_open: true, name: 'a' });
  expect(read(some, '--no-is-open')).toEqual({ is_open: false });
  expect(read(some, '--is-open', 'false')).toEqual({ is_open: false });
});

it('makes a list of a flag that is given again', () => {
  const both = { days: ['monday', 'friday'] };
  expect(read(some, '--days', 'monday', '--days', 'friday')).toEqual(both);
  expect(read(some, '--days', '["monday","friday"]')).toEqual(both);
  expect(read(some, '--days', '[]')).toEqual({ days: [] });
});

it('leads into an object with a dot, and keeps the names that are the caller’s own', () => {
  expect(read(some, '--copy.pt-BR.short-name', 'Fluxo')).toEqual({
    copy: { 'pt-BR': { short_name: 'Fluxo' } },
  });
});

it.each([
  [['--colour', 'red'], /There is no --colour here/],
  [['Regulars'], /stands alone/],
  [['--name'], /needs a value/],
  [['--name', '--many', '1'], /needs a value/],
  [['--many', 'few'], /takes a whole number, not "few"/],
  [['--many', '1.5'], /takes a whole number/],
  [['--days', 'sunday'], /is one of monday, friday/],
  [['--kind', 'party'], /is one of class, private/],
])('says what is wrong with %j', (words, message) => {
  expect(() => read(some, ...words)).toThrow(message);
});

it('says what is missing', () => {
  expect(() => read(schemaOf('create_tag'), '--name', 'Regulars')).toThrow(/missing: --color/);
});

it('can write a whole class series with flags', () => {
  const series = read(
    schemaOf('create_series'),
    ...['--studio-id', 'stu_1', '--service-id', 'svc_1', '--from', '2027-01-08'],
    ...['--repeats.days', 'monday', '--repeats.days', 'friday', '--repeats.every-weeks', '1'],
    ...['--plan.time', '09:30', '--plan.minutes', '60', '--plan.capacity', '12'],
  );
  expect(series).toEqual({
    studio_id: 'stu_1',
    service_id: 'svc_1',
    from: '2027-01-08',
    repeats: { days: ['monday', 'friday'], every_weeks: 1 },
    plan: { time: '09:30', minutes: 60, capacity: 12 },
  });
});

/** Each field of an example as a flag, the way the help shows it. */
const asFlags = (example: Fields) =>
  Object.entries(example).map(
    ([name, value]) =>
      `--${name.replaceAll('_', '-')}=${typeof value === 'string' ? value : JSON.stringify(value)}`,
  );

const examples = fieldsOf(fieldsOf(parse(readFileSync('generated/openapi.json', 'utf8')))['paths']);

it('takes the example of every action as flags', () => {
  let count = 0;
  for (const path of Object.values(examples)) {
    const post = fieldsOf(fieldsOf(path)['post']);
    const name = textOf(post['operationId']);
    const content = fieldsOf(
      fieldsOf(fieldsOf(post['requestBody'])['content'])['application/json'],
    );
    const schema = schemaOf(name);
    if (isFields(content['example']) && schema['type'] === 'object') {
      expect(read(schema, ...asFlags(content['example'])), name).toEqual(content['example']);
      count += 1;
    }
  }
  expect(count).toBeGreaterThan(100);
});

it('leaves the names of fields to the actions', () => {
  const fields = real.flatMap((tool) =>
    Object.keys(fieldsOf(fieldsOf(tool['inputSchema'])['properties'])),
  );
  const ours = [...OWN, 'json', 'help', 'profile'];
  const taken = ours.filter((own) => fields.includes(own.replaceAll('-', '_')));
  expect(taken).toEqual([]);
});
