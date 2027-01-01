import { readFileSync } from 'node:fs';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { type FakeReceiver, openReceiver } from './receiver.ts';
import { serve } from './server.ts';
import { at, openStudio, type Owner, textAt } from './studio.ts';

/** Stands in each name, note, address and number that is sent, and nowhere else. */
const WORD = 'quillwort';
const PHONE = '+13055550147';

let receiver: FakeReceiver;
let server: ReturnType<typeof serve>;
let owner: Owner;
beforeAll(async () => {
  receiver = await openReceiver();
  server = serve('crates/api/wrangler.jsonc', receiver.vars);
  owner = await openStudio(server);
});
afterAll(async () => {
  await server.close();
  receiver.close();
});

function fieldsOf(value: unknown): readonly (readonly [string, unknown])[] {
  return value instanceof Object ? Object.entries(value) : [];
}

const isPlain = (text: string) => !text.includes(' ') && !text.includes('@');

function markedText(name: string, text: string): string {
  if (text.includes('@')) {
    return `${WORD}@example.com`;
  }
  if (name.includes('phone')) {
    return PHONE;
  }
  // Codes, ids and choices stay, so that the request goes further than its form.
  return isPlain(text) && !/name|note|text|title|reason/.test(name) ? text : WORD;
}

function marked(value: unknown, mark: (name: string, text: string) => string, name = ''): unknown {
  if (typeof value === 'string') {
    return mark(name, value);
  }
  if (Array.isArray(value)) {
    return value.map((each) => marked(each, mark, name));
  }
  return value instanceof Object
    ? Object.fromEntries(fieldsOf(value).map(([key, each]) => [key, marked(each, mark, key)]))
    : value;
}

const description: unknown = JSON.parse(readFileSync('generated/openapi.json', 'utf8'));
const routes = fieldsOf(at(description, ['paths'])).map(([path, methods]) => {
  const example = ['requestBody', 'content', 'application/json', 'example'];
  const asked = at(methods, ['get', 'parameters']);
  const names = (Array.isArray(asked) ? asked : []).map((each) => at(each, ['name']));
  return { path, example: at(methods, ['post', ...example]), names };
});

const isSignIn = (path: string) => path.startsWith('/api/v1/auth/');
/** They would ask the real service whether the made-up key is good. */
const ASKS_OUTSIDE = new Set([
  '/api/v1/card-accounts/connect',
  '/api/v1/connections/key',
  '/api/v1/text-accounts/connect',
]);
// Those that end the owner's session come last.
const inOrder = [
  ...routes.filter(({ path }) => !isSignIn(path) && !ASKS_OUTSIDE.has(path)),
  ...routes.filter(({ path }) => isSignIn(path)),
];

let presses = 0;
async function post(path: string, input: unknown): Promise<number> {
  presses += 1;
  const headers = {
    cookie: owner.cookie(),
    Origin: owner.origin,
    'Idempotency-Key': `${WORD}-press-${String(presses).padStart(5, '0')}`,
  };
  const body = JSON.stringify(input);
  return (await server.fetch(path, { method: 'POST', headers, body })).status;
}

/** Brings a file about a client over, up to the end of what is done in the background. */
async function bringOver(): Promise<void> {
  const merchant_id = textAt(await owner.get('/api/v1/card-accounts'), 'items', 0, 'merchant_id');
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  const begun = await owner.post('/api/v1/imports/start', { studio_id, source: 'mindbody' });
  const import_id = textAt(begun, 'import_id');
  const text = `Client ID,First Name,Email,Mobile Phone\n1,${WORD},${WORD}2@example.com,${PHONE}\n2,${WORD},no address of ${WORD},\n`;
  const about = { import_id, name: `${WORD}.csv`, bytes: text.length };
  const file_id = textAt(await owner.post('/api/v1/imports/files/start', about), 'file_id');
  const headers = { cookie: owner.cookie(), Origin: owner.origin };
  const part = `/api/v1/imports/files/part?file_id=${file_id}&number=0`;
  const sent = await server.fetch(part, { method: 'POST', headers, body: text });
  expect(sent.status).toBe(200);
  const view = async () => owner.get(`/api/v1/imports/one?merchant_id=${merchant_id}`);
  const layout = at(await view(), ['import', 'files', 0, 'likely']);
  await owner.post('/api/v1/imports/files/set', { file_id, layout });
  await owner.post('/api/v1/imports/run', { import_id, work: 'read' });
  const busy = async () => at(await view(), ['import', 'busy']);
  await expect.poll(busy, { timeout: 20_000 }).toBeNull();
  const rows = await owner.get(`/api/v1/imports/rows?import_id=${import_id}&part=people`);
  expect(JSON.stringify(rows)).toContain(WORD);
}

async function look(path: string, names: readonly unknown[]): Promise<number> {
  const query = new URLSearchParams(names.map((name) => [String(name), WORD]));
  const headers = { cookie: owner.cookie() };
  return (await server.fetch(`${path}?${query.toString()}`, { headers })).status;
}

it('writes nothing in the logs that someone sent, and measures nothing of it, whatever becomes of the request', async () => {
  const added = await owner.post('/api/v1/people/create', {
    details: { given_name: WORD, family_name: WORD, pronouns: '', born_on: null, language: null },
    email: `${WORD}@example.com`,
    phone: PHONE,
  });
  const client = textAt(added, 'person_id');
  const asExample = (name: string, text: string) =>
    name === 'person_id' ? client : markedText(name, text);
  await bringOver();
  const statuses: number[] = [];
  for (const { path, example, names } of inOrder) {
    if (example === undefined) {
      statuses.push(await look(path, []), await look(path, names));
    } else {
      statuses.push(await post(path, marked(example, asExample)));
      statuses.push(
        await post(
          path,
          marked(example, () => WORD),
        ),
      );
    }
  }
  // Enough of them did what they were asked, and the logs were heard at all.
  expect(statuses.filter((status) => status === 200).length).toBeGreaterThan(150);
  expect(server.getLogs()).not.toEqual([]);
  const logs = JSON.stringify(server.getLogs()).toLowerCase();
  expect(logs).not.toContain(WORD);
  expect(logs).not.toContain(PHONE.slice(1));
  // Everything was measured: each request, and the work in the background.
  const count = () => receiver.spans().length;
  await expect.poll(count, { timeout: 10_000 }).toBeGreaterThan(statuses.length);
  expect(receiver.gauges()).not.toEqual([]);
  const measured = JSON.stringify(receiver.heard().map(({ body }) => body)).toLowerCase();
  expect(measured).not.toContain(WORD);
  expect(measured).not.toContain(PHONE.slice(1));
  expect(measured).not.toContain('example.com');
  expect(measured).not.toContain('example-');
}, 120_000);
