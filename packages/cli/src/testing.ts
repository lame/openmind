import type { Browser } from './check/browser.ts';
import { cli } from './cli.ts';
import type { Exit } from './failure.ts';
import { type Fields, fieldsOf, type Json, parse, textOf } from './json.ts';
import type { Answer, Asked, World } from './world.ts';

export const STUDIO = 'https://studio.example';

/** What the made-up instance says to each tool, or to an address that is not `/mcp`. */
export type Says = Readonly<Record<string, (input: Fields, asked: Asked) => Answer | Json>>;

export const problem = (code: string, more: Fields = {}): Answer =>
  said({ code, status: 409, reference: 'ref_1', ...more }, true);

const said = (value: Json, isError: boolean): Answer => ({
  status: 200,
  retryAfter: null,
  body: JSON.stringify({
    result: { content: [{ type: 'text', text: JSON.stringify(value) }], isError },
  }),
});

const isAnswer = (value: Answer | Json): value is Answer =>
  typeof value === 'object' && value !== null && 'retryAfter' in value;

/** A computer that is made up, with a clock that only moves when someone waits. */
export class Computer {
  readonly files = new Map<string, string>();
  readonly out: string[] = [];
  readonly err: string[] = [];
  /** Each request, by its tool or path. */
  readonly sent: { readonly name: string; readonly input: Fields; readonly asked: Asked }[] = [];
  env: Record<string, string | undefined> = {};
  isWatched = false;
  knowsHybrid = true;
  piped = '';
  /** What happens while someone waits. */
  onWait: () => void = () => undefined;
  /** Nothing can be written. */
  isFull = false;
  time = 1_000_000;
  browser: Browser = {
    visit: () => Promise.reject(new Error('no browser here')),
    close: () => Promise.resolve(),
  };
  says: Says = {};
  #chance = 0;

  readonly #ask = (address: string, asked: Asked): Promise<Answer> => {
    const { pathname } = new URL(address);
    const params = fieldsOf(fieldsOf(parse(asked.body ?? ''))['params']);
    const isTool = pathname === '/mcp';
    const name = isTool ? textOf(params['name']) : pathname;
    const input = isTool
      ? fieldsOf(params['arguments'])
      : Object.fromEntries(new URLSearchParams(asked.body));
    this.sent.push({ name, input, asked });
    const answer = this.says[name];
    if (answer === undefined) {
      return Promise.reject(new Error(`nothing answers to ${name}`));
    }
    const value = answer(input, asked);
    if (isAnswer(value)) {
      return Promise.resolve(value);
    }
    return Promise.resolve(
      isTool ? said(value, false) : { status: 200, retryAfter: null, body: JSON.stringify(value) },
    );
  };

  get world(): World {
    return {
      env: this.env,
      isWatched: this.isWatched,
      canAnswer: false,
      out: (text) => void this.out.push(text),
      err: (text) => void this.err.push(text),
      input: () => Promise.resolve(this.piped),
      question: () => Promise.resolve(''),
      read: (path) => this.files.get(path) ?? null,
      keep: (path, text) => {
        if (this.isFull) {
          throw new Error('no space');
        }
        if (text === null) {
          this.files.delete(path);
        } else {
          this.files.set(path, text);
        }
      },
      list: (folder) =>
        [...this.files.keys()]
          .filter((path) => path.startsWith(`${folder}/`))
          .map((path) => path.slice(folder.length + 1)),
      folders: { settings: 'settings', cache: 'cache' },
      join: (...parts) => parts.join('/'),
      knowsHybrid: () => this.knowsHybrid,
      ask: this.#ask,
      now: () => this.time,
      wait: (milliseconds) => {
        this.time += milliseconds;
        this.onWait();
        return Promise.resolve();
      },
      random: () => {
        this.#chance += 1;
        return `chance-${this.#chance}`;
      },
      hash: (text) => `hash of ${text}`,
      browse: () => undefined,
      openBrowser: () => Promise.resolve(this.browser),
      listen: () => Promise.reject(new Error('no browser here')),
    };
  }

  run(...typed: readonly string[]): Promise<Exit> {
    this.out.length = 0;
    this.err.length = 0;
    return cli(this.world, '1.2.3', typed);
  }

  /** What was printed, as another program reads it. */
  get printed(): Json | undefined {
    return parse(this.out.join('\n'));
  }

  get told(): Fields {
    return fieldsOf(fieldsOf(parse(this.err.at(-1) ?? ''))['error']);
  }

  sentTo(name: string): readonly Fields[] {
    return this.sent.filter((one) => one.name === name).map((one) => one.input);
  }
}

const tokens = (number: number, person = 'Ana Diaz'): Fields => ({
  access_token: `access-${number}`,
  refresh_token: `refresh-${number}`,
  expires_in: 3600,
  scope: 'read_studio draft edit_offer',
  person,
  ends_at: '2027-03-31T00:00:00Z',
});

const TAG: Fields = {
  name: 'create_tag',
  description: 'Makes a tag.',
  topic: 'tags',
  scope: 'edit_offer',
  changes_something: true,
  input_schema: {
    type: 'object',
    properties: { name: { type: 'string' }, color: { type: 'string' } },
    required: ['name', 'color'],
  },
  example: { name: "Ana's", color: '#336699' },
};
const TAGS: Fields = {
  name: 'list_tags',
  description: 'All tags.',
  topic: 'tags',
  scope: 'read_studio',
  changes_something: false,
  input_schema: { type: 'object' },
  example: {},
};

/** An instance with tags, and nothing else. */
export const harbour: Says = {
  '/.well-known/oauth-authorization-server': () => ({ issuer: STUDIO }),
  '/oauth/token': ({ refresh_token }) =>
    tokens(refresh_token === undefined ? 1 : Number(textOf(refresh_token).slice(8)) + 1),
  '/oauth/revoke': () => ({}),
  find_actions: ({ words }) => ({
    actions: [TAG, TAGS]
      .filter((one) => textOf(one['name']).includes(textOf(words)))
      .map((one) => ({ ...one, title: textOf(one['description']) })),
  }),
  describe_action: ({ name }) =>
    [TAG, TAGS].find((one) => one['name'] === name) ?? problem('not_found'),
  run_action: () => ({ type: 'done', answer: { items: [{ name: 'Regulars' }] } }),
};

/** A computer on which Ana has signed in. */
export async function signedIn(says: Says = {}): Promise<Computer> {
  const computer = new Computer();
  computer.says = { ...harbour, ...says };
  await computer.run('auth', 'login', 'studio.example', '--no-browser');
  await computer.run('auth', 'finish', 'a-code');
  computer.sent.length = 0;
  return computer;
}
