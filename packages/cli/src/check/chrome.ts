import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Readable, Writable } from 'node:stream';
import { setTimeout as pause } from 'node:timers/promises';
import { type Fields, fieldsOf, type Json, listOf, parse, textOf } from '../json.ts';
import type { Browser, Send, Shown, Tried, Visit } from './browser.ts';
import { ABOUT, DOUBTFUL, SHOW } from './in-page.ts';

const { env, platform } = process;

const PLACES: Readonly<Partial<Record<NodeJS.Platform, readonly string[]>>> = {
  darwin: [
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/Applications/Chromium.app/Contents/MacOS/Chromium',
    '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge',
    join(homedir(), 'Applications/Google Chrome.app/Contents/MacOS/Google Chrome'),
  ],
  win32: ['PROGRAMFILES', 'PROGRAMFILES(X86)', 'LOCALAPPDATA'].flatMap((folder) => [
    join(env[folder] ?? '', 'Google/Chrome/Application/chrome.exe'),
    join(env[folder] ?? '', 'Microsoft/Edge/Application/msedge.exe'),
  ]),
  linux: [
    'google-chrome',
    'google-chrome-stable',
    'chromium',
    'chromium-browser',
    'microsoft-edge',
  ].flatMap((name) => ['/usr/bin', '/usr/local/bin', '/snap/bin'].map((at) => join(at, name))),
};

/** `null` if there is none where they usually are. */
export function findChrome(named: string | undefined): string | null {
  const own = named ?? env['CHROME_PATH'];
  const places = own === undefined ? (PLACES[platform] ?? []) : [own];
  return places.find((path) => existsSync(path)) ?? null;
}

/** Half an hour beside most clocks, so a page that shows the visitor's own time is found out. */
const VISITOR = 'Asia/Kolkata';
const QUIET = 1_000;
/** For one answer of the browser, and for a page that never stops loading. */
const PATIENCE = 20_000;
const MOST = 5_000_000;

type Hear = (method: string, params: Fields) => void;

/** Speaks with the browser through two pipes, so that nothing else on this computer can. */
class Line {
  readonly #to: Writable;
  readonly patience: number;
  readonly #waiting = new Map<number, { good: (said: Json) => void; bad: (why: Error) => void }>();
  readonly #ears = new Map<string, Hear>();
  #number = 0;
  #ended: Error | null = null;
  #rest = '';

  constructor(to: Writable, from: Readable, patience: number) {
    this.#to = to;
    this.patience = patience;
    to.on('error', () => undefined);
    from.setEncoding('utf8');
    from.on('data', (part: string) => {
      const texts = (this.#rest + part).split('\0');
      this.#rest = texts.pop() ?? '';
      texts.forEach((text) => {
        this.#take(fieldsOf(parse(text)));
      });
    });
  }

  #take(said: Fields): void {
    const waiting = this.#waiting.get(Number(said['id']));
    if (waiting === undefined) {
      this.#ears.get(textOf(said['sessionId']))?.(textOf(said['method']), fieldsOf(said['params']));
      return;
    }
    this.#waiting.delete(Number(said['id']));
    const { error, result } = said;
    if (error === undefined) {
      waiting.good(result ?? null);
    } else {
      waiting.bad(new Error(textOf(fieldsOf(error)['message'])));
    }
  }

  /** Never waits without end: a page can keep its tab busy for as long as it likes. */
  async send(method: string, params: Fields = {}, sessionId?: string): Promise<Json> {
    if (this.#ended !== null) {
      throw this.#ended;
    }
    this.#number += 1;
    const id = this.#number;
    const { promise, resolve, reject } = Promise.withResolvers<Json>();
    this.#waiting.set(id, { good: resolve, bad: reject });
    this.#to.write(`${JSON.stringify({ id, method, params, ...(sessionId && { sessionId }) })}\0`);
    const late = setTimeout(() => {
      this.#waiting.delete(id);
      reject(new Error(`it does not answer (${method})`));
    }, this.patience);
    return promise.finally(() => {
      clearTimeout(late);
    });
  }

  hear(sessionId: string, ear: Hear): void {
    this.#ears.set(sessionId, ear);
  }

  end(why: Error): void {
    this.#ended ??= why;
    this.#waiting.forEach(({ bad }) => {
      bad(why);
    });
    this.#waiting.clear();
  }
}

/** What happens on the network while the page loads. */
class Traffic {
  readonly #asked = new Map<string, string>();
  readonly #errors = new Map<number, { text: string; address: string }>();
  readonly blocked: Tried[] = [];
  readonly policies: string[] = [];
  readonly bodies = new Map<string, { address: string; status: number; kind: string }>();
  open = new Set<string>();
  isLoaded = false;
  changes = 0;
  readonly #frame: string;

  constructor(frame: string) {
    this.#frame = frame;
  }

  readonly hear: Hear = (method, params) => {
    const id = textOf(params['requestId']);
    this.changes += 1;
    switch (method) {
      case 'Network.requestWillBeSent':
        this.#asked.set(id, textOf(fieldsOf(params['request'])['url']));
        this.open.add(id);
        return;
      case 'Network.responseReceived':
        this.#answered(id, params);
        return;
      case 'Network.loadingFailed':
        this.#failed(id, params);
        return;
      case 'Network.loadingFinished':
        this.open.delete(id);
        return;
      case 'Runtime.exceptionRevoked':
        // The page took care of it after all.
        this.#errors.delete(Number(params['exceptionId']));
        return;
      case 'Runtime.exceptionThrown':
        this.#broke(fieldsOf(params['exceptionDetails']));
        return;
      case 'Page.loadEventFired':
        this.isLoaded = true;
        return;
      default:
    }
  };

  get asked(): readonly string[] {
    return [...this.#asked.values()];
  }

  /** Those of the page itself. Nobody can mend what a script of someone else does. */
  errorsOf(page: string): readonly string[] {
    const origin = URL.parse(page)?.origin;
    return [...this.#errors.values()]
      .filter(({ address }) => address === '' || URL.parse(address)?.origin === origin)
      .map(({ text }) => text);
  }

  #failed(id: string, params: Fields): void {
    this.open.delete(id);
    if (params['blockedReason'] === 'csp') {
      this.blocked.push({ kind: textOf(params['type']), address: this.#asked.get(id) ?? '' });
    }
  }

  #broke(details: Fields): void {
    const said = textOf(fieldsOf(details['exception'])['description']) || textOf(details['text']);
    const frames = listOf(fieldsOf(details['stackTrace'])['callFrames']);
    const address = textOf(details['url']) || textOf(fieldsOf(frames[0])['url']);
    this.#errors.set(Number(details['exceptionId']), { text: said.split('\n')[0] ?? '', address });
  }

  #answered(id: string, params: Fields): void {
    const response = fieldsOf(params['response']);
    const kind = textOf(params['type']);
    const isPage = kind === 'Document' && params['frameId'] === this.#frame;
    this.bodies.set(id, {
      address: textOf(response['url']),
      status: Number(response['status']),
      kind: isPage ? 'Page' : kind,
    });
    for (const [name, value] of Object.entries(fieldsOf(response['headers']))) {
      if (isPage && name.toLowerCase() === 'content-security-policy') {
        this.policies.push(...textOf(value).split('\n'));
      }
    }
  }

  /** Until the page is there, and asks for nothing more. */
  async settle(longest: number): Promise<void> {
    let before = -1;
    for (let waited = 0; waited < longest; waited += QUIET) {
      if (this.isLoaded && this.open.size === 0 && before === this.changes) {
        return;
      }
      before = this.changes;
      await pause(QUIET);
    }
  }
}

async function evaluate(send: Send, expression: string): Promise<Json> {
  const said = fieldsOf(await send('Runtime.evaluate', { expression, returnByValue: true }));
  if (said['exceptionDetails'] !== undefined) {
    throw new Error(
      textOf(fieldsOf(fieldsOf(said['exceptionDetails'])['exception'])['description']),
    );
  }
  return fieldsOf(said['result'])['value'] ?? null;
}

/** Those that something listens to, so that a mere look is no reproach. */
async function unreachable(send: Send): Promise<readonly string[]> {
  const list = fieldsOf(await send('Runtime.evaluate', { expression: DOUBTFUL }));
  const objectId = textOf(fieldsOf(list['result'])['objectId']);
  const own = fieldsOf(await send('Runtime.getProperties', { objectId, ownProperties: true }));
  const found: string[] = [];
  for (const one of listOf(own['result']).map(fieldsOf)) {
    const id = textOf(fieldsOf(one['value'])['objectId']);
    if (!/^\d+$/.test(textOf(one['name'])) || id === '') {
      continue;
    }
    const asked = { objectId: id, functionDeclaration: ABOUT, returnByValue: true };
    const said = fieldsOf(await send('Runtime.callFunctionOn', asked));
    const about = fieldsOf(fieldsOf(said['result'])['value']);
    const heard = fieldsOf(await send('DOMDebugger.getEventListeners', { objectId: id }));
    const isPressed = listOf(heard['listeners']).some((ear) => fieldsOf(ear)['type'] === 'click');
    if (isPressed || about['isHeard'] === true) {
      found.push(textOf(about['where']));
    }
  }
  return found;
}

const isShown = (value: Json | Shown): value is Shown =>
  typeof value === 'object' && value !== null && 'spots' in value;

async function shown(send: Send, names: readonly string[]): Promise<Shown> {
  const all: Json | Shown = await evaluate(send, SHOW(names));
  if (!isShown(all)) {
    throw new Error('the page can not be read');
  }
  return all;
}

/** The body, or nothing if the browser no longer has it. */
async function bodyOf(send: Send, requestId: string): Promise<string> {
  try {
    const said = fieldsOf(await send('Network.getResponseBody', { requestId }));
    return said['base64Encoded'] === true ? '' : textOf(said['body']).slice(0, MOST);
  } catch {
    return '';
  }
}

async function bodies(send: Send, traffic: Traffic): Promise<Pick<Visit, 'sources' | 'refused'>> {
  const sources: { address: string; text: string }[] = [];
  const refused: { address: string; status: number; body: string }[] = [];
  for (const [id, { address, status, kind }] of traffic.bodies) {
    if (kind === 'Page' || kind === 'Script') {
      sources.push({ address, text: await bodyOf(send, id) });
    } else if (status >= 400) {
      refused.push({ address, status, body: await bodyOf(send, id) });
    }
  }
  return { sources, refused };
}

async function open(line: Line): Promise<{ send: Send; traffic: Traffic }> {
  const made = fieldsOf(await line.send('Target.createTarget', { url: 'about:blank' }));
  const targetId = textOf(made['targetId']);
  const joined = await line.send('Target.attachToTarget', { targetId, flatten: true });
  const session = textOf(fieldsOf(joined)['sessionId']);
  const send: Send = (method, params) => line.send(method, params, session);
  const traffic = new Traffic(targetId);
  line.hear(session, (method, params) => {
    traffic.hear(method, params);
    if (method === 'Page.javascriptDialogOpening') {
      // It holds up the whole page until somebody answers.
      send('Page.handleJavaScriptDialog', { accept: false }).catch(() => undefined);
    }
  });
  await Promise.all(['Page.enable', 'Runtime.enable', 'Network.enable'].map((one) => send(one)));
  await send('Emulation.setTimezoneOverride', { timezoneId: VISITOR });
  return { send, traffic };
}

async function look(line: Line, address: string): Promise<Visit> {
  const { send, traffic } = await open(line);
  const went = fieldsOf(await send('Page.navigate', { url: address }));
  const failed = textOf(went['errorText']);
  if (failed !== '') {
    return lost(address, failed);
  }
  await traffic.settle(line.patience);
  const all = [...traffic.bodies.values()];
  const page = all.find(({ kind }) => kind === 'Page');
  const now = textOf(await evaluate(send, 'location.href'));
  return {
    address: now,
    failed: page !== undefined && page.status >= 400 ? `it answers ${page.status}` : null,
    ...(await bodies(send, traffic)),
    asked: traffic.asked,
    came: all.map(({ kind, address: from }) => ({ kind, address: from })),
    blocked: traffic.blocked,
    errors: traffic.errorsOf(now),
    policies: traffic.policies,
    unreachable: await unreachable(send),
    look: (names) => shown(send, names),
  };
}

const lost = (address: string, failed: string): Visit => ({
  ...{ address, failed, sources: [], asked: [], came: [], blocked: [], refused: [] },
  ...{ errors: [], policies: [], unreachable: [] },
  look: () => Promise.reject(new Error(failed)),
});

/** A page that can't be looked at does not keep us from the others. */
const visit = (line: Line, address: string): Promise<Visit> =>
  look(line, address).catch((failure: unknown) =>
    lost(address, failure instanceof Error ? failure.message : String(failure)),
  );

const FLAGS = [
  ...['--headless=new', '--remote-debugging-pipe', '--no-first-run', '--no-default-browser-check'],
  // It has less to ask for by itself then.
  ...['--disable-extensions', '--disable-background-networking', '--disable-component-update'],
  ...['--disable-sync', '--disable-default-apps'],
  // As root, which is how most containers run, it does not start in its own sandbox.
  ...(process.getuid?.() === 0 ? ['--no-sandbox'] : []),
];
const STOPS = ['SIGINT', 'SIGTERM', 'SIGHUP'] as const;

/** Starts it with a profile of its own, which is gone afterwards, also when we are stopped. */
export async function openChrome(path: string, patience = PATIENCE): Promise<Browser> {
  const folder = mkdtempSync(join(tmpdir(), 'openmind-check-'));
  const started = spawn(path, [...FLAGS, `--user-data-dir=${folder}`], {
    stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'],
  });
  const clear = () => {
    started.kill('SIGKILL');
    rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
  };
  const stop = () => {
    clear();
    process.exit(130);
  };
  STOPS.forEach((one) => process.once(one, stop));
  const [, , , to, from] = started.stdio;
  if (!(to && 'write' in to && from && 'read' in from)) {
    throw new Error('no way to speak with the browser');
  }
  const line = new Line(to, from, patience);
  const { promise: ended, resolve } = Promise.withResolvers<undefined>();
  const end = (why: string) => {
    line.end(new Error(why));
    resolve(undefined);
  };
  started.on('error', ({ message }) => {
    end(message);
  });
  started.on('exit', () => {
    end('it ended by itself');
  });
  const close = async () => {
    line.send('Browser.close').catch(() => undefined);
    await Promise.race([ended, pause(3_000)]);
    STOPS.forEach((one) => process.off(one, stop));
    clear();
  };
  await line.send('Browser.getVersion').catch(async (failure: unknown) => {
    await close();
    throw failure;
  });
  return { visit: (address) => visit(line, address), close };
}
