import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { type FakeReceiver, openReceiver, said } from './receiver.ts';
import { serve } from './server.ts';
import { at, openStudio, type Owner } from './studio.ts';

const CONFIG = 'crates/api/wrangler.jsonc';
const SOON = { timeout: 15_000 };

const named = (all: readonly unknown[], name: string) =>
  all.filter((each) => at(each, ['name']) === name);

const pointOf = (gauge: unknown) => at(gauge, ['gauge', 'dataPoints', 0]);

describe('with a receiver', () => {
  let receiver: FakeReceiver;
  let server: ReturnType<typeof serve>;
  let owner: Owner;
  beforeAll(async () => {
    receiver = await openReceiver();
    server = serve(CONFIG, receiver.vars);
    owner = await openStudio(server);
  });
  afterAll(async () => {
    await server.close();
    receiver.close();
  });

  it('sends one trace for a request, with what the database did for it', async () => {
    await owner.get('/api/v1/places');
    const spans = () => named(receiver.spans(), 'GET /api/v1/places');
    await expect.poll(spans, SOON).not.toEqual([]);
    const [span] = spans();
    expect(said(span, 'http.route')).toBe('/api/v1/places');
    expect(said(span, 'http.response.status_code')).toBe('200');
    expect(Number(said(span, 'openmind.db.statements'))).toBeGreaterThan(0);
    expect(Number(said(span, 'openmind.db.rows_read'))).toBeGreaterThan(0);
    const first = receiver.heard().find(({ path }) => path === '/v1/traces');
    expect(first?.headers.authorization).toBe('Bearer only-for-tests');
    expect(
      said(at(JSON.parse(first?.body ?? ''), ['resourceSpans', 0, 'resource']), 'service.name'),
    ).toBe('harbour');
  });

  it('never says an address as it was asked for', async () => {
    for (const path of ['/l/hidden-1', '/t/hidden-2', '/u/hidden-3', '/api/v1/hidden-4']) {
      await server.fetch(`${path}?q=hidden-5`, { redirect: 'manual' });
    }
    const names = () => receiver.spans().map((span) => at(span, ['name']));
    await expect
      .poll(names, SOON)
      .toEqual(expect.arrayContaining(['GET /l/', 'GET /t/', 'GET /u/', 'GET other']));
    expect(JSON.stringify(receiver.heard())).not.toContain('hidden');
  });

  it('tells the browser nothing of it, and keeps its cookies', async () => {
    const headers = {
      cookie: owner.cookie(),
      Origin: owner.origin,
      'Idempotency-Key': 'press-0000000001',
    };
    const answers = [
      await server.fetch('/api/v1/me', { headers }),
      await server.fetch('/api/v1/hidden'),
      await server.fetch('/api/health'),
      await server.fetch('/api/v1/auth/sign-out', { method: 'POST', headers, body: '{}' }),
    ];
    for (const answer of answers) {
      expect(answer.headers.get('X-Openmind-Work')).toBeNull();
    }
    expect(answers.map(({ status }) => status)).toEqual([200, 404, 200, 200]);
    expect(answers.at(-1)?.headers.get('Set-Cookie')).toContain('Max-Age=0');
  });

  it('says how the installation does as soon as it wakes by itself', async () => {
    const gauges = () => receiver.gauges();
    await expect.poll(() => named(gauges(), 'openmind.trouble'), SOON).toHaveLength(6);
    const [ready] = named(gauges(), 'openmind.database.ready');
    expect(at(pointOf(ready), ['asInt'])).toBe('1');
    await expect.poll(() => named(receiver.spans(), 'alarm'), SOON).not.toEqual([]);
  });
});

describe('without a working receiver', () => {
  it.each(['one that refuses', 'one that is gone', 'one that is written wrong'])(
    'does everything as before with %s',
    async (kind) => {
      const receiver = await openReceiver(500);
      if (kind === 'one that is gone') {
        receiver.close();
      }
      const wrong = { ...receiver.vars, OTEL_EXPORTER_OTLP_HEADERS: 'nonsense' };
      const isWrong = kind === 'one that is written wrong';
      const server = serve(CONFIG, isWrong ? wrong : receiver.vars);
      try {
        const owner = await openStudio(server);
        const began = performance.now();
        expect(at(await owner.get('/api/v1/places'), ['items'])).toHaveLength(1);
        // Far less than the second in which it gathers what it sends.
        expect(performance.now() - began).toBeLessThan(900);
        expect(receiver.heard().length > 0).toBe(kind === 'one that refuses');
      } finally {
        await server.close();
        receiver.close();
      }
    },
  );
});
