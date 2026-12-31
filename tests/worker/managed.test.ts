import { createHash, hkdfSync } from 'node:crypto';
import { createServer, type IncomingMessage, type Server, type ServerResponse } from 'node:http';
import { resolve } from 'node:path';
import { createTestHarness, type TestHarness, type WorkerHandle } from 'wrangler';
import { afterAll, beforeAll, beforeEach, expect, it } from 'vitest';
import { OTHER_SEED, makeRelease } from '../../deploy/src/release-fixture.ts';
import { at, textAt } from './studio.ts';
import { OFFLINE_KEY } from './offline-key-fixture.ts';
import { built } from './server.ts';

const CONTROL = 'openmind-control';
const FRONT = 'openmind-front';
const STAND_IN = 'openmind-stand-in';
const ACCOUNT = 'acc_00000000000000000000000000000000';
const NAMESPACE = 'openmind-test';
const DOMAIN = 'studios.example.com';
const TOKEN = 'cloudflare-token-made-up';
const OPERATOR_KEY = 'K'.repeat(43);
const FRONT_CONFIG = 'crates/front/wrangler.jsonc';
const CONTROL_CONFIG = 'crates/control/wrangler.jsonc';

const RELEASE = makeRelease({ version: '1.0.0' });
const WRONG = makeRelease({ version: '1.1.0', seed: OTHER_SEED });
const NEXT = makeRelease({ version: '2.0.0', upgrades_from: '1.0.0' });

interface Script {
  readonly release: string;
  readonly bucket: string;
  readonly tag: string;
  readonly secrets: Map<string, string>;
}

interface World {
  readonly buckets: Map<string, Map<string, Uint8Array>>;
  readonly scripts: Map<string, Script>;
  uploads: number;
}

interface Running {
  readonly harness: TestHarness;
  readonly world: World;
  readonly http: Server;
}

interface Call {
  readonly method: string;
  readonly url: URL;
  readonly segs: readonly string[];
  readonly body: Buffer;
  readonly contentType: string | undefined;
}

interface Seen {
  readonly status: number;
  readonly headers: { get(name: string): string | null };
  readonly text: string;
  readonly body: unknown;
}

interface FrontMore {
  readonly body?: string;
  readonly headers?: Record<string, string>;
}

type Fetched = ReturnType<TestHarness['fetch']>;

let running: Running | undefined;

function tell(): Running {
  if (running === undefined) {
    throw new Error('the test harness is not running');
  }
  return running;
}

function worker(name: string): WorkerHandle {
  return tell().harness.getWorker(name);
}

function hashOf(key: string): string {
  return createHash('sha256').update(key).digest('base64url');
}

function rootKeyName(root: string | undefined): string | null {
  if (root === undefined || root === '') {
    return null;
  }
  const bytes = Buffer.from(root, 'base64url');
  const name = hkdfSync('sha256', bytes, 'openmind', 'name of the root key', 16);
  return Buffer.from(name).toString('base64url');
}

function parsed(text: string): unknown {
  if (text === '') {
    return null;
  }
  try {
    const value: unknown = JSON.parse(text);
    return value;
  } catch {
    return text;
  }
}

async function observe(answer: Fetched): Promise<Seen> {
  const response = await answer;
  const text = await response.text();
  expect(text).not.toContain(TOKEN);
  const headers: string[] = [];
  response.headers.forEach((value, name) => headers.push(`${name}: ${value}`));
  expect(headers.join('\n')).not.toContain(TOKEN);
  return {
    status: response.status,
    headers: response.headers,
    text,
    body: parsed(text),
  };
}

/** Each test asks from a network of its own, because an operator's network may ask 60 times a minute. */
let network = 0;
beforeEach(() => {
  network += 1;
});

function controlCall(method: string, path: string, body?: string | Uint8Array): Promise<Seen> {
  const init: { method: string; headers: Record<string, string>; body?: string | Uint8Array } = {
    method,
    headers: {
      Authorization: `Bearer ${OPERATOR_KEY}`,
      'CF-Connecting-IP': `192.0.2.${String(network)}`,
    },
  };
  if (body !== undefined) {
    init.body = body;
  }
  return observe(worker(CONTROL).fetch(path, init));
}

function frontCall(host: string, method: string, path: string, more?: FrontMore): Promise<Seen> {
  const init: { method: string; body?: string; headers?: Record<string, string> } = { method };
  if (more?.body !== undefined) {
    init.body = more.body;
  }
  if (more?.headers !== undefined) {
    init.headers = more.headers;
  }
  return observe(worker(FRONT).fetch(`http://${host}${path}`, init));
}

function send(response: ServerResponse, status: number, value: unknown): void {
  response.writeHead(status, { 'content-type': 'application/json' });
  response.end(JSON.stringify(value));
}

function ok(response: ServerResponse, result: unknown): void {
  send(response, 200, { success: true, errors: [], result });
}

function refuse(response: ServerResponse, status: number, message: string): void {
  send(response, status, {
    success: false,
    errors: [{ code: status, message }],
    result: null,
  });
}

function readBody(request: IncomingMessage): Promise<Buffer> {
  return new Promise((resolveBody, rejectBody) => {
    const chunks: Buffer[] = [];
    request.on('data', (chunk: Buffer) => chunks.push(chunk));
    request.on('end', () => {
      resolveBody(Buffer.concat(chunks));
    });
    request.on('error', (error: Error) => {
      rejectBody(error);
    });
  });
}

function readJson(body: Buffer): unknown {
  try {
    const value: unknown = JSON.parse(body.toString('utf8'));
    return value;
  } catch {
    return undefined;
  }
}

function graphqlAnswer(body: Buffer): unknown {
  const query = field(readJson(body), 'query');
  const text = typeof query === 'string' ? query : '';
  const account: Record<string, unknown> = {};
  const pattern = /(\w+):\s*(workersInvocationsAdaptive|r2StorageAdaptiveGroups)/gu;
  for (const [, alias, dataset] of text.matchAll(pattern)) {
    if (alias === undefined) {
      continue;
    }
    account[alias] =
      dataset === 'workersInvocationsAdaptive'
        ? [{ sum: { requests: 0 } }]
        : [{ max: { payloadSize: 0, metadataSize: 0 } }];
  }
  return { data: { viewer: { accounts: [account] } }, errors: null };
}

function field(value: unknown, name: string): unknown {
  if (typeof value !== 'object' || value === null) {
    return undefined;
  }
  return Reflect.get(value, name);
}

function bindingText(bindings: unknown, type: string, key: string): string | null {
  if (!Array.isArray(bindings)) {
    return null;
  }
  for (const binding of bindings) {
    if (field(binding, 'type') === type) {
      const value = field(binding, key);
      return typeof value === 'string' ? value : null;
    }
  }
  return null;
}

function multipart(body: Buffer, contentType: string | undefined): Map<string, Buffer> | null {
  const match = /boundary=(?:"([^"]+)"|([^;\s]+))/u.exec(contentType ?? '');
  const boundary = match?.[1] ?? match?.[2];
  if (boundary === undefined) {
    return null;
  }
  const parts = new Map<string, Buffer>();
  for (const piece of body.toString('latin1').split(`--${boundary}`)) {
    addPart(parts, piece);
  }
  return parts;
}

function addPart(parts: Map<string, Buffer>, piece: string): void {
  const trimmed = piece.replace(/^\r\n/u, '').replace(/\r\n$/u, '');
  if (trimmed === '' || trimmed === '--') {
    return;
  }
  const split = trimmed.indexOf('\r\n\r\n');
  if (split < 0) {
    return;
  }
  const name = /name="([^"]+)"/u.exec(trimmed.slice(0, split))?.[1];
  if (name !== undefined) {
    parts.set(name, Buffer.from(trimmed.slice(split + 4), 'latin1'));
  }
}

function bucketApi(world: World, response: ServerResponse, call: Call): void {
  if (call.segs.at(1) !== 'buckets') {
    refuse(response, 404, 'not r2');
    return;
  }
  const bucket = call.segs.at(2);
  if (bucket === undefined) {
    createBucket(world, response, call);
    return;
  }
  const kind = call.segs.at(3);
  if (kind === undefined) {
    removeBucket(world, response, call, bucket);
    return;
  }
  if (kind !== 'objects') {
    refuse(response, 404, 'not r2');
    return;
  }
  bucketObject(world, response, call, bucket);
}

function createBucket(world: World, response: ServerResponse, call: Call): void {
  if (call.method !== 'POST') {
    refuse(response, 405, 'wrong method');
    return;
  }
  const name = field(readJson(call.body), 'name');
  if (typeof name !== 'string' || name === '') {
    refuse(response, 400, 'no name');
    return;
  }
  if (world.buckets.has(name)) {
    refuse(response, 409, 'bucket exists');
    return;
  }
  world.buckets.set(name, new Map());
  ok(response, { name });
}

function removeBucket(world: World, response: ServerResponse, call: Call, bucket: string): void {
  if (call.method !== 'DELETE') {
    refuse(response, 405, 'wrong method');
    return;
  }
  const objects = world.buckets.get(bucket);
  if (objects === undefined) {
    refuse(response, 404, 'no bucket');
    return;
  }
  if (objects.size > 0) {
    refuse(response, 409, 'bucket not empty');
    return;
  }
  world.buckets.delete(bucket);
  ok(response, {});
}

function bucketObject(world: World, response: ServerResponse, call: Call, bucket: string): void {
  const objects = world.buckets.get(bucket);
  if (objects === undefined) {
    refuse(response, 404, 'no bucket');
    return;
  }
  const key = call.segs.slice(4).join('/');
  if (call.method === 'PUT') {
    objects.set(key, call.body);
    ok(response, {});
    return;
  }
  if (call.method === 'DELETE') {
    objects.delete(key);
    ok(response, {});
    return;
  }
  refuse(response, 405, 'wrong method');
}

function scriptStore(world: World, script: string, metadata: unknown): boolean {
  const bindings = field(metadata, 'bindings');
  const release = bindingText(bindings, 'plain_text', 'text');
  const bucket = bindingText(bindings, 'r2_bucket', 'bucket_name');
  if (field(metadata, 'main_module') !== 'index.js' || release === null || bucket === null) {
    return false;
  }
  world.scripts.set(script, {
    release,
    bucket,
    tag: 'v1',
    secrets: new Map(),
  });
  return true;
}

function putScript(world: World, response: ServerResponse, call: Call, script: string): void {
  const parts = multipart(call.body, call.contentType);
  if (parts === null) {
    refuse(response, 400, 'no multipart body');
    return;
  }
  const metadata = readJson(parts.get('metadata') ?? Buffer.alloc(0));
  if (!parts.has('index.js') || !scriptStore(world, script, metadata)) {
    refuse(response, 400, 'not a Worker script');
    return;
  }
  ok(response, { id: script });
}

function scriptApi(world: World, response: ServerResponse, call: Call, script: string): void {
  if (call.method === 'GET') {
    const found = world.scripts.get(script);
    if (found === undefined) {
      refuse(response, 404, 'no script');
    } else {
      ok(response, { script: { migration_tag: found.tag } });
    }
    return;
  }
  if (call.method === 'PUT') {
    putScript(world, response, call, script);
    return;
  }
  if (call.method === 'DELETE') {
    if (call.url.searchParams.get('force') !== 'true') {
      refuse(response, 400, 'force is required');
      return;
    }
    world.scripts.delete(script);
    ok(response, {});
    return;
  }
  refuse(response, 405, 'wrong method');
}

function secretApi(world: World, response: ServerResponse, call: Call, script: string): void {
  if (call.method !== 'PUT') {
    refuse(response, 405, 'wrong method');
    return;
  }
  const target = world.scripts.get(script);
  if (target === undefined) {
    refuse(response, 404, 'no script');
    return;
  }
  const value = readJson(call.body);
  const name = field(value, 'name');
  const text = field(value, 'text');
  if (
    typeof name !== 'string' ||
    typeof text !== 'string' ||
    field(value, 'type') !== 'secret_text'
  ) {
    refuse(response, 400, 'not a secret');
    return;
  }
  target.secrets.set(name, text);
  ok(response, {});
}

function sessionApi(world: World, response: ServerResponse, call: Call): void {
  if (call.method !== 'POST') {
    refuse(response, 405, 'wrong method');
    return;
  }
  const manifest = field(readJson(call.body), 'manifest');
  if (typeof manifest !== 'object' || manifest === null) {
    refuse(response, 400, 'no manifest');
    return;
  }
  world.uploads += 1;
  ok(response, { jwt: `jwt-${world.uploads}`, buckets: [] });
}

function workerApi(world: World, response: ServerResponse, call: Call): void {
  const segs = call.segs;
  const isScript =
    segs.at(1) === 'dispatch' &&
    segs.at(2) === 'namespaces' &&
    segs.at(3) === NAMESPACE &&
    segs.at(4) === 'scripts';
  const script = segs.at(5);
  if (!isScript || script === undefined) {
    refuse(response, 404, 'not a script');
    return;
  }
  const part = segs.at(6);
  if (part === undefined) {
    scriptApi(world, response, call, script);
    return;
  }
  if (part === 'secrets') {
    secretApi(world, response, call, script);
    return;
  }
  if (part === 'assets-upload-session') {
    sessionApi(world, response, call);
    return;
  }
  refuse(response, 404, 'not a script part');
}

function api(world: World, response: ServerResponse, call: Call): void {
  if (call.segs.at(0) === 'r2') {
    bucketApi(world, response, call);
    return;
  }
  if (call.segs.at(0) === 'workers') {
    workerApi(world, response, call);
    return;
  }
  refuse(response, 404, 'not known');
}

function secretCount(world: World): number {
  let count = 0;
  for (const script of world.scripts.values()) {
    count += script.secrets.size;
  }
  return count;
}

function admin(world: World, response: ServerResponse, url: URL): void {
  if (url.pathname === '/__world') {
    send(response, 200, {
      buckets: [...world.buckets.keys()],
      scripts: [...world.scripts.keys()],
      secrets: secretCount(world),
    });
    return;
  }
  if (!url.pathname.startsWith('/__state/')) {
    send(response, 404, { error: 'not known' });
    return;
  }
  const script = world.scripts.get(decodeURIComponent(url.pathname.slice('/__state/'.length)));
  if (script === undefined) {
    send(response, 404, { error: 'no such instance' });
    return;
  }
  const objects = world.buckets.get(script.bucket);
  const doors = [...(objects?.keys() ?? [])]
    .filter((key) => key.startsWith('upkeep/door/'))
    .map((key) => key.slice('upkeep/door/'.length));
  const rootKey = rootKeyName(script.secrets.get('ROOT_SECRET'));
  send(response, 200, {
    release: script.release,
    is_set_up: false,
    has_root_key: rootKey !== null,
    root_key: rootKey,
    has_set_up_code: script.secrets.has('SETUP_CODE'),
    doors,
  });
}

async function route(
  world: World,
  request: IncomingMessage,
  response: ServerResponse,
): Promise<void> {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1');
  if (url.pathname.startsWith('/__')) {
    admin(world, response, url);
    return;
  }
  if (url.pathname === '/client/v4/graphql') {
    if (request.headers.authorization !== `Bearer ${TOKEN}`) {
      refuse(response, 401, 'token required');
      return;
    }
    const body = await readBody(request);
    send(response, 200, graphqlAnswer(body));
    return;
  }
  const prefix = `/client/v4/accounts/${ACCOUNT}/`;
  if (!url.pathname.startsWith(prefix)) {
    refuse(response, 404, 'elsewhere');
    return;
  }
  if (request.headers.authorization !== `Bearer ${TOKEN}`) {
    refuse(response, 401, 'token required');
    return;
  }
  const body = await readBody(request);
  const segs = url.pathname
    .slice(prefix.length)
    .split('/')
    .filter((part) => part !== '');
  api(world, response, {
    method: request.method ?? 'GET',
    url,
    segs,
    body,
    contentType: request.headers['content-type'],
  });
}

async function start(): Promise<Running> {
  const world: World = { buckets: new Map(), scripts: new Map(), uploads: 0 };
  const http = createServer((request, response) => {
    route(world, request, response).catch((error: unknown) => {
      response.statusCode = 500;
      response.end(String(error));
    });
  });
  await new Promise<void>((done, fail) => {
    http.once('error', fail);
    http.listen(0, '127.0.0.1', done);
  });
  const address = http.address();
  if (address === null || typeof address === 'string') {
    throw new Error('the test server has no port');
  }
  const base = `http://127.0.0.1:${address.port}`;
  const control = built(CONTROL_CONFIG, {
    ACCOUNT_ID: ACCOUNT,
    NAMESPACE,
    DOMAIN,
    RELEASE_KEY: `the-made-up-key ${RELEASE.public_key}`,
    CLOUDFLARE_API: `${base}/client/v4`,
    CLOUDFLARE_TOKEN: TOKEN,
    OPERATORS: `ops@example.com ${hashOf(OPERATOR_KEY)}`,
    OFFLINE_KEY,
  });
  control.dispatch_namespaces = [];
  control.services = [{ binding: 'DISPATCH', service: STAND_IN }];
  // All tests here are one operator, who on a fast computer asks more than 60 times in a minute.
  for (const limit of control.ratelimits ?? []) {
    limit.simple.limit = 1_000;
  }
  const front = built(FRONT_CONFIG);
  front.dispatch_namespaces = [];
  front.services = [{ binding: 'DISPATCH', service: STAND_IN }];
  const harness = createTestHarness({
    workers: [
      { config: front },
      { config: control },
      {
        config: {
          name: STAND_IN,
          main: resolve(import.meta.dirname, 'stand-in/index.mjs'),
          compatibility_date: '2026-12-01',
          workers_dev: false,
          vars: { STATE_URL: `${base}/__state` },
        },
      },
    ],
  });
  await harness.listen();
  return { harness, world, http };
}

beforeAll(async () => {
  running = await start();
}, 30_000);

afterAll(async () => {
  const current = running;
  if (current === undefined) {
    return;
  }
  await current.harness.close();
  await new Promise<void>((done) => {
    current.http.close(() => {
      done();
    });
  });
});

async function publishReleases(): Promise<void> {
  const taken = await controlCall('PUT', '/v1/releases', RELEASE.archive);
  expect(taken.status).toBe(200);
  expect(at(taken.body, ['release'])).toBe('1.0.0');
  expect(at(taken.body, ['channel'])).toBe('new');
  const wrongly = await controlCall('PUT', '/v1/releases', WRONG.archive);
  expect(wrongly.status).toBe(400);
  expect(wrongly.text).toContain('No trusted key signed this package.');
  const offered = await controlCall('POST', '/v1/releases/1.0.0/offer');
  expect(offered.status).toBe(200);
  expect(at(offered.body, ['channel'])).toBe('offered');
}

async function readInstance(instanceId: string): Promise<unknown> {
  const answer = await controlCall('GET', `/v1/instances/${instanceId}`);
  expect(answer.status).toBe(200);
  return answer.body;
}

async function makeRunningInstance(): Promise<{ accountId: string; instanceId: string }> {
  const account = await controlCall(
    'POST',
    '/v1/accounts',
    JSON.stringify({ company_name: 'Harbour Yoga', owner_email: 'owner@example.com' }),
  );
  expect(account.status).toBe(200);
  const accountId = textAt(account.body, 'account_id');
  const made = await controlCall(
    'POST',
    '/v1/instances',
    JSON.stringify({ account_id: accountId, name: 'harbour-yoga', ring: 1, release: '1.0.0' }),
  );
  expect(made.status).toBe(200);
  expect(at(made.body, ['state'])).toBe('making');
  const instanceId = textAt(made.body, 'instance_id');
  await expect
    .poll(async () => at(await readInstance(instanceId), ['state']), {
      timeout: 60_000,
      interval: 2_000,
    })
    .toBe('running');
  expect(at(await readInstance(instanceId), ['door'])).toBe('open');
  return { accountId, instanceId };
}

async function checkSetUpCode(instanceId: string): Promise<void> {
  const made = await controlCall('POST', `/v1/instances/${instanceId}/set-up-code`);
  expect(made.status).toBe(200);
  const code = textAt(made.body, 'code');
  expect(code).toHaveLength(24);
  expect(code).not.toMatch(/[01iloILO]/u);
  expect(at(made.body, ['address'])).toBe(`https://harbour-yoga.${DOMAIN}/set-up`);
  const script = tell().world.scripts.get('harbour-yoga');
  expect(script?.secrets.get('SETUP_CODE')).toBe(code);
  const audit = await controlCall('GET', '/v1/audit?at_most=20');
  expect(audit.status).toBe(200);
  expect(audit.text).toContain('instance.set_up_code');
  expect(audit.text).toContain(instanceId);
  expect(audit.text).not.toContain(code);
}

async function checkForwarded(host: string): Promise<void> {
  // A studio's own Worker refuses old connections, so it has to hear how the visitor's was made.
  const asked = {
    method: 'POST',
    body: 'hello from the front',
    headers: { 'X-Made-Up': 'from-the-front' },
    cf: { tlsClientKeyExchangeGroup: 'X25519' },
  };
  const seen = await observe(worker(FRONT).fetch(`http://${host}/api/v1/tags/create`, asked));
  expect(seen.status).toBe(200);
  expect(seen.body).toMatchObject({
    script: 'harbour-yoga',
    method: 'POST',
    path: '/api/v1/tags/create',
    body: 'hello from the front',
    header: 'from-the-front',
    exchange: 'X25519',
  });
}

async function checkOpen(host: string): Promise<void> {
  const seen = await frontCall(host, 'GET', '/api/v1/people');
  expect(seen.status).toBe(200);
  expect(seen.body).toMatchObject({
    script: 'harbour-yoga',
    method: 'GET',
    path: '/api/v1/people',
  });
}

async function checkReadOnly(instanceId: string, host: string): Promise<void> {
  const changed = await controlCall(
    'POST',
    `/v1/instances/${instanceId}/door`,
    JSON.stringify({ door: 'read_only' }),
  );
  expect(changed.status).toBe(200);
  expect(at(changed.body, ['is_published'])).toBe(true);
  const staff = await frontCall(host, 'POST', '/api/v1/tags/create');
  expect(staff.status).toBe(503);
  expect(staff.body).toMatchObject({ code: 'studio_read_only', status: 503 });
  expect(staff.headers.get('Retry-After')).toBe('3600');
  expect(staff.headers.get('Cache-Control')).toBe('no-store');
  const booking = await frontCall(host, 'POST', '/api/v1/bookings/create');
  expect(booking.status).toBe(200);
  expect(booking.body).toMatchObject({
    script: 'harbour-yoga',
    path: '/api/v1/bookings/create',
  });
  const reopened = await controlCall(
    'POST',
    `/v1/instances/${instanceId}/door`,
    JSON.stringify({ door: 'open' }),
  );
  expect(reopened.status).toBe(200);
  expect(at(reopened.body, ['is_published'])).toBe(true);
  const staffAgain = await frontCall(host, 'POST', '/api/v1/tags/create');
  expect(staffAgain.status).toBe(200);
  expect(staffAgain.body).toMatchObject({
    script: 'harbour-yoga',
    path: '/api/v1/tags/create',
  });
}

async function checkSuspended(instanceId: string, host: string): Promise<void> {
  const suspended = await controlCall('POST', `/v1/instances/${instanceId}/suspend`);
  expect(suspended.status).toBe(200);
  await expect
    .poll(async () => at(await readInstance(instanceId), ['door']), {
      timeout: 30_000,
      interval: 1_000,
    })
    .toBe('closed');
  const staff = await frontCall(host, 'GET', '/api/v1/people');
  expect(staff.status).toBe(503);
  expect(staff.body).toMatchObject({ code: 'studio_closed', status: 503 });
  const exported = await frontCall(host, 'POST', '/api/v1/exports/start');
  expect(exported.status).toBe(200);
  expect(exported.body).toMatchObject({
    script: 'harbour-yoga',
    path: '/api/v1/exports/start',
  });
}

async function checkUnknownHost(): Promise<void> {
  const missing = await frontCall(`nobody.${DOMAIN}`, 'GET', '/');
  expect(missing.status).toBe(404);
}

async function checkSealedKeys(instanceId: string): Promise<void> {
  const answer = await controlCall('GET', '/v1/sealed-keys');
  expect(answer.status).toBe(200);
  const rows = answer.body;
  expect(Array.isArray(rows)).toBe(true);
  const list: unknown[] = Array.isArray(rows) ? rows : [];
  expect(list).toHaveLength(1);
  const row = list.at(0);
  expect(row).toMatchObject({ instance_id: instanceId, company: 'harbour-yoga' });
  expect(at(row, ['seen_at'])).toEqual(expect.any(String));
  const root = tell().world.scripts.get('harbour-yoga')?.secrets.get('ROOT_SECRET');
  expect(typeof root).toBe('string');
  expect(at(row, ['root_key'])).toBe(rootKeyName(root));
  expect(answer.text).not.toContain(root ?? 'not-a-root');
}

async function checkDeleted(instanceId: string, host: string): Promise<void> {
  const wrong = await controlCall(
    'POST',
    `/v1/instances/${instanceId}/delete`,
    JSON.stringify({ name: 'other-studio' }),
  );
  expect(wrong.status).toBe(409);
  expect(wrong.body).toEqual({ refusal: 'name_differs' });
  const deleted = await controlCall(
    'POST',
    `/v1/instances/${instanceId}/delete`,
    JSON.stringify({ name: 'harbour-yoga' }),
  );
  expect(deleted.status).toBe(200);
  await expect
    .poll(async () => at(await readInstance(instanceId), ['state']), {
      timeout: 30_000,
      interval: 1_000,
    })
    .toBe('deleted');
  const world = tell().world;
  expect(world.buckets.size).toBe(0);
  expect(world.scripts.size).toBe(0);
  expect(secretCount(world)).toBe(0);
  const gone = await frontCall(host, 'GET', '/api/v1/people');
  expect(gone.status).toBe(404);
  const sealed = await controlCall('GET', '/v1/sealed-keys');
  expect(sealed.status).toBe(200);
  expect(sealed.body).toEqual([]);
}

it('refuses an operator without a key or with a wrong one', async () => {
  const missing = await observe(worker(CONTROL).fetch('/v1/accounts'));
  expect(missing.status).toBe(401);
  const wrong = await observe(
    worker(CONTROL).fetch('/v1/accounts', {
      headers: { Authorization: `Bearer ${'W'.repeat(43)}` },
    }),
  );
  expect(wrong.status).toBe(401);
});

it('runs a company from a release to running, through its doors, then deletes it', async () => {
  await publishReleases();
  const { instanceId } = await makeRunningInstance();
  const host = `harbour-yoga.${DOMAIN}`;
  await checkSealedKeys(instanceId);
  await checkSetUpCode(instanceId);
  await checkOpen(host);
  await checkReadOnly(instanceId, host);
  await checkForwarded(host);
  await checkSuspended(instanceId, host);
  await checkUnknownHost();
  await checkDeleted(instanceId, host);
}, 120_000);

async function makeInstance(
  ownerEmail: string,
  name: string,
  ring: number,
  releaseVersion: string,
): Promise<string> {
  const account = await controlCall(
    'POST',
    '/v1/accounts',
    JSON.stringify({ company_name: 'Harbour Yoga', owner_email: ownerEmail }),
  );
  expect(account.status).toBe(200);
  const accountId = textAt(account.body, 'account_id');
  const made = await controlCall(
    'POST',
    '/v1/instances',
    JSON.stringify({ account_id: accountId, name, ring, release: releaseVersion }),
  );
  expect(made.status).toBe(200);
  const instanceId = textAt(made.body, 'instance_id');
  await expect
    .poll(async () => at(await readInstance(instanceId), ['state']), {
      timeout: 60_000,
      interval: 2_000,
    })
    .toBe('running');
  return instanceId;
}

function daysAgo(days: number): string {
  return new Date(performance.timeOrigin - days * 86_400_000).toISOString().slice(0, 10);
}

it('runs a rollout begun by an operator onto an instance by the cron', async () => {
  const instanceId = await makeInstance('rollout@example.com', 'rollout-yoga', 0, '1.0.0');
  const uploaded = await controlCall('PUT', '/v1/releases', NEXT.archive);
  expect(uploaded.status).toBe(200);
  const offered = await controlCall('POST', '/v1/releases/2.0.0/offer');
  expect(offered.status).toBe(200);
  const begun = await controlCall('POST', '/v1/rollout', JSON.stringify({ release: '2.0.0' }));
  expect(begun.status).toBe(200);
  expect(at(begun.body, ['state'])).toBe('running');
  expect(at(begun.body, ['ring'])).toBe(0);
  await worker(CONTROL).scheduled({
    cron: '*/10 * * * *',
    scheduledTime: new Date(performance.timeOrigin),
  });
  await expect
    .poll(async () => at(await readInstance(instanceId), ['release']), {
      timeout: 60_000,
      interval: 2_000,
    })
    .toBe('2.0.0');
}, 120_000);

it('drafts only lived use and takes use for today but not for a day to come', async () => {
  const instanceId = await makeInstance('usage@example.com', 'usage-yoga', 1, '1.0.0');
  const rows = Array.from({ length: 31 }, (_unused, index) => ({
    instance_id: instanceId,
    on_day: `2020-01-${String(index + 1).padStart(2, '0')}`,
    meter: 'requests',
    amount: 0,
  }));
  const counted = await controlCall('PUT', '/v1/usage', JSON.stringify(rows));
  expect(counted.status).toBe(200);
  const past = await controlCall('POST', '/v1/invoices', JSON.stringify({ month: '2020-01' }));
  expect(past.status).toBe(200);
  expect(past.body).toEqual({ invoices: [], faults: [] });
  const today = daysAgo(0);
  const currentMonth = today.slice(0, 7);
  // Two days ahead, because midnight in UTC may pass while the tests run.
  const later = daysAgo(-2);
  const early = await controlCall(
    'POST',
    '/v1/invoices',
    JSON.stringify({ month: later.slice(0, 7) }),
  );
  expect(early.status).toBe(409);
  expect(early.body).toEqual({ refusal: 'month_not_over' });
  const put = await controlCall(
    'PUT',
    '/v1/usage',
    JSON.stringify([{ instance_id: instanceId, on_day: today, meter: 'requests', amount: 3 }]),
  );
  expect(put.status).toBe(200);
  const shown = await controlCall('GET', `/v1/usage?month=${currentMonth}`);
  expect(shown.status).toBe(200);
  expect(shown.text).toContain(instanceId);
  expect(shown.text).toContain(today);
  const future = await controlCall(
    'PUT',
    '/v1/usage',
    JSON.stringify([{ instance_id: instanceId, on_day: later, meter: 'requests', amount: 3 }]),
  );
  expect(future.status).toBe(409);
  expect(future.body).toEqual({ refusal: 'not_allowed' });
}, 120_000);

it('takes a studio in with moves_in, refuses a bad ticket and set-up code, then lets it go and deletes it', async () => {
  const account = await controlCall(
    'POST',
    '/v1/accounts',
    JSON.stringify({ company_name: 'Harbour Yoga', owner_email: 'move-in@example.com' }),
  );
  expect(account.status).toBe(200);
  const accountId = textAt(account.body, 'account_id');
  const made = await controlCall(
    'POST',
    '/v1/instances',
    JSON.stringify({
      account_id: accountId,
      name: 'move-in-yoga',
      ring: 1,
      release: '1.0.0',
      moves_in: true,
    }),
  );
  expect(made.status).toBe(200);
  expect(at(made.body, ['state'])).toBe('making');
  const instanceId = textAt(made.body, 'instance_id');
  await expect
    .poll(async () => at(await readInstance(instanceId), ['operations', 0, 'step']), {
      timeout: 60_000,
      interval: 2_000,
    })
    .toBe('wait_for_ticket');
  const instance = await readInstance(instanceId);
  expect(at(instance, ['operations', 0, 'kind'])).toBe('move_in');
  expect(at(instance, ['operations', 0, 'state'])).toBe('waiting');
  const bad = await controlCall(
    'POST',
    `/v1/instances/${instanceId}/ticket`,
    JSON.stringify({ ticket: 'not-a-ticket' }),
  );
  expect(bad.status).toBe(409);
  expect(bad.body).toEqual({ refusal: 'ticket_not_good' });
  const code = await controlCall('POST', `/v1/instances/${instanceId}/set-up-code`);
  expect(code.status).toBe(409);
  expect(code.body).toEqual({ refusal: 'moving' });
  const operationId = textAt(instance, 'operations', 0, 'operation_id');
  const left = await controlCall('POST', `/v1/operations/${operationId}/let-go`);
  expect(left.status).toBe(200);
  await expect
    .poll(async () => at(await readInstance(instanceId), ['operations', 0, 'state']), {
      timeout: 30_000,
      interval: 1_000,
    })
    .toBe('failed');
  const deleted = await controlCall(
    'POST',
    `/v1/instances/${instanceId}/delete`,
    JSON.stringify({ name: 'move-in-yoga' }),
  );
  expect(deleted.status).toBe(200);
  await expect
    .poll(async () => at(await readInstance(instanceId), ['state']), {
      timeout: 30_000,
      interval: 1_000,
    })
    .toBe('deleted');
}, 120_000);
