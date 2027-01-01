import { expect, it } from 'vitest';
import { moneyFields } from './money-fields.ts';

const cents = { type: ['integer', 'null'], format: 'cents' };
const count = { type: 'integer', format: 'uint32' };
const description = (properties: unknown) =>
  JSON.stringify({
    components: {
      schemas: {
        Terms: {
          oneOf: [{ properties: { fee: cents, more: { $ref: '#/components/schemas/Terms' } } }],
        },
      },
    },
    paths: {
      '/sell': {
        post: {
          operationId: 'sell',
          requestBody: { content: { 'application/json': { schema: { properties } } } },
        },
      },
    },
  });

it('finds each amount that an action takes, however deep', () => {
  const terms = { $ref: '#/components/schemas/Terms' };
  const choices = { type: 'array', items: cents };
  expect(moneyFields(description({ terms, choices, count }))).toContain(
    "  sell: ['choices', 'fee'],\n",
  );
});

it('refuses a name that means two things', () => {
  const inner = { properties: { most: count } };
  expect(() => moneyFields(description({ most: cents, inner }))).toThrow('most of sell');
  expect(() => moneyFields(description({ count }))).toThrow('no amount');
});
