import { expect } from 'vitest';
import type { TestHarness } from 'wrangler';
import { at, numberAt } from './studio.ts';

interface Env extends Record<string, unknown> {
  readonly REPORTS_COPY: {
    getByName(name: string): {
      fetch(address: string, asked: { method: string; body: string }): Promise<Response>;
    };
  };
}

/** The copy for reports of a server, which has no address. */
export function reportsCopy(server: TestHarness) {
  /** Says something to it, as only the company's own object can outside of a test. */
  const tell = async (order: unknown): Promise<unknown> => {
    const { REPORTS_COPY } = await server.getWorker<Env>().getEnv();
    const asked = { method: 'POST', body: JSON.stringify(order) };
    const answer = await REPORTS_COPY.getByName('reports').fetch(
      'https://reports.internal/',
      asked,
    );
    expect(answer.status).toBe(200);
    return answer.json();
  };
  return {
    tell,
    isFull: async () => {
      const stands = await tell('Stands');
      return stands !== null && at(stands, ['filling']) === null;
    },
    /** How far it has come. */
    number: async () => numberAt(await tell('Stands'), 'place', 'number'),
  };
}
