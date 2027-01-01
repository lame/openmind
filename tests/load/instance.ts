import { readdirSync } from 'node:fs';
import { Agent, type ClientRequest, type IncomingMessage, request } from 'node:http';
import { Agent as SecureAgent, request as requestSecurely } from 'node:https';
import { join, resolve } from 'node:path';
import { convertV4MiniflareOptions, Miniflare } from 'miniflare';
import { experimental_readRawConfig } from 'wrangler';
import { ROOT_SECRET, SETUP_CODE } from '../worker/server.ts';
import type { Reachable } from '../worker/studio.ts';
import type { Budget } from './budget.ts';

const PORT = 8790;
const ORIGIN = `http://127.0.0.1:${String(PORT)}`;
const agent = new Agent({ keepAlive: true, maxSockets: 256 });
/** As many people as there are, each with a connection of their own. */
const crowd = new Agent({ keepAlive: true, maxSockets: 4_096 });
const secureCrowd = new SecureAgent({ keepAlive: true, maxSockets: 4_096 });

interface Asked {
  readonly method?: string;
  readonly headers?: Readonly<Record<string, string>>;
  readonly body?: string | Uint8Array<ArrayBuffer>;
}

/** One request to the instance on this machine, with its answer read to the end. */
export const send = async (path: string, asked: Asked = {}) =>
  answerTo(request(`${ORIGIN}${path}`, { ...asked, agent }), asked.body);

let budget: Budget | null = null;

/** From now on, each request elsewhere counts against this. */
export function keepWithin(most: Budget): void {
  budget = most;
}

/** The same from a crowd, and to wherever the instance runs. */
export const sendTo = async (origin: string, path: string, asked: Asked = {}) => {
  const isSecure = origin.startsWith('https:');
  budget?.spend();
  const asking = isSecure
    ? requestSecurely(`${origin}${path}`, { ...asked, agent: secureCrowd })
    : request(`${origin}${path}`, { ...asked, agent: crowd });
  return answerTo(asking, asked.body);
};

async function answerTo(asking: ClientRequest, body?: Asked['body']) {
  asking.end(body);
  const answer = await new Promise<IncomingMessage>((done, failed) => {
    asking.once('response', done).once('error', failed);
  });
  let text = '';
  answer.setEncoding('utf8');
  for await (const piece of answer) {
    text += String(piece);
  }
  const named = (name: string): string | null => {
    const value = answer.headers[name.toLowerCase()];
    return value === undefined ? null : [value].flat().join('; ');
  };
  return {
    status: Number(answer.statusCode),
    headers: { get: named },
    json: (): Promise<unknown> => Promise.resolve(JSON.parse(text)),
  };
}

export const instance: Reachable = {
  listen: () => Promise.resolve({ url: new URL(ORIGIN) }),
  fetch: send,
};

const BUILT = resolve('crates/api/build');

/** What `worker-build` made. The first one is where it starts. */
function modules() {
  const files = readdirSync(BUILT, { recursive: true, encoding: 'utf8' });
  const used = files.filter((file) => /^(index|snippets).*\.(js|wasm)$/.test(file));
  return ['index.js', ...used.filter((file) => file !== 'index.js')].map((file) => ({
    type: file.endsWith('.wasm') ? ('CompiledWasm' as const) : ('ESModule' as const),
    path: join(BUILT, file),
  }));
}

/** Our Worker as it was built, with its data in `folder`. `more` are variables of its own. */
export function serverIn(
  folder: string,
  {
    more,
    port,
    hasBucket,
  }: {
    readonly more: Readonly<Record<string, string>>;
    readonly port: number | null;
    readonly hasBucket: boolean;
  },
): Miniflare {
  const { rawConfig } = experimental_readRawConfig({ config: 'crates/api/wrangler.jsonc' });
  const objects = rawConfig.durable_objects?.bindings ?? [];
  const buckets = hasBucket ? (rawConfig.r2_buckets ?? []) : [];
  const limits = rawConfig.ratelimits ?? [];
  return new Miniflare(
    convertV4MiniflareOptions({
      resourcePersistencePath: join(folder, 'state'),
      cf: false,
      workers: [
        {
          name: 'openmind',
          compatibilityDate: rawConfig.compatibility_date ?? '',
          modules: modules(),
          modulesRoot: BUILT,
          ...(port === null ? {} : { unsafeDirectSockets: [{ host: '127.0.0.1', port }] }),
          bindings: { ROOT_SECRET, SETUP_CODE, EMAIL_FROM: 'studio@example.com', ...more },
          durableObjects: Object.fromEntries(
            objects.map((one) => [one.name, { className: one.class_name, useSQLite: true }]),
          ),
          r2Buckets: buckets.map(({ binding }) => binding),
          ratelimits: Object.fromEntries(limits.map((limit) => [limit.name, limit])),
          email: { send_email: [{ name: 'EMAIL' }] },
        },
      ],
    }),
  );
}

/**
 * Runs the release build on this machine, with its data in `folder`. Answers how to stop it.
 * It listens itself: `wrangler dev` would add about 4 ms of work of its own to each request, on the
 * one thread that the Worker and its object share here.
 */
export async function start(
  folder: string,
  more: Readonly<Record<string, string>> = {},
): Promise<() => Promise<void>> {
  const server = serverIn(folder, { more, port: PORT, hasBucket: true });
  await server.ready;
  return () => server.dispose();
}

/** The files of the databases that a stopped server left. */
export function databases(folder: string): string[] {
  const place = join(folder, 'state');
  const files = readdirSync(place, { recursive: true, encoding: 'utf8' });
  return files.filter((file) => file.endsWith('.sqlite')).map((file) => join(place, file));
}
