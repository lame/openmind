import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';

const server = serve('tests/worker/wrangler.jsonc');
beforeAll(() => server.listen());
afterAll(() => server.close());

it("the Durable Object's database does all that rusqlite does in our tests", async () => {
  const outcomes: string[] = [];
  for (;;) {
    const response = await server.fetch(`/SUITE/${outcomes.length}/run`);
    if (response.status === 404) {
      break;
    }
    outcomes.push(await response.text());
  }
  expect(outcomes.length).toBeGreaterThan(10);
  expect(outcomes.filter((outcome) => !outcome.endsWith('\n'))).toEqual([]);
});
