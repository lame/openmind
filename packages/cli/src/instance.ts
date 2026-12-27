import { EXIT, Failure } from './failure.ts';
import { type Fields, fieldsOf, isFields, type Json, listOf, parse, textOf } from './json.ts';
import { ask } from './net.ts';
import { refresh } from './oauth.ts';
import { explain } from './problems.ts';
import { load, type Profile, save, type Way } from './profiles.ts';
import { MINUTE } from './time.ts';
import type { Answer, World } from './world.ts';

const VERSION = '2026-07-28';
/** Actions change only with a release, and the server says the same to other programs. */
const KEEP = 5 * MINUTE;

/** An action, as a list shows it. */
export interface Listed {
  readonly name: string;
  readonly title: string;
  readonly topic: string;
  readonly changes: boolean;
}

export interface Action {
  readonly name: string;
  readonly changes: boolean;
  readonly scope: string;
  readonly schema: Fields;
  /** All that the instance says of it. */
  readonly all: Fields;
}

/** What came of an action. */
export type Ran =
  | { readonly type: 'done'; readonly answer: Json }
  /** A person has to agree at its address first. */
  | { readonly type: 'proposed'; readonly set: Fields };

type SignedIn = Extract<Way, { type: 'sign_in' }>;

/** What stays the same in `omr.<grant>.<number>.<proof>` until someone signs in anew. */
const grantOf = ({ refresh }: SignedIn) => refresh.split('.')[1];

function envelope(name: string, input: Fields): string {
  const meta = {
    'io.modelcontextprotocol/protocolVersion': VERSION,
    'io.modelcontextprotocol/clientCapabilities': {},
  };
  const params = { name, arguments: input, _meta: meta };
  return JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params });
}

/** One instance, asked as one person. It speaks to the same door as every other assistant. */
export class Instance {
  readonly #world: World;
  #profile: Profile;

  constructor(world: World, profile: Profile) {
    this.#world = world;
    this.#profile = profile;
  }

  get profile(): Profile {
    return this.#profile;
  }

  /**
   * The sign-in as it stands on the disk now. A token goes only to the address it is for, and a
   * command that began as one person never goes on as another.
   */
  #kept(before: SignedIn): SignedIn {
    const { name, address } = this.#profile;
    const kept = load(this.#world, name);
    const isSame = kept?.address === address && kept.way.type === 'sign_in';
    if (!isSame || grantOf(kept.way) !== grantOf(before)) {
      throw new Failure(EXIT.signIn, 'profile_changed', `Someone changed "${name}" meanwhile.`, {
        next: ['See: openmind auth list'],
      });
    }
    return kept.way;
  }

  async #token(isStale: boolean): Promise<string> {
    const { name, address, way } = this.#profile;
    if (way.type === 'key') {
      return way.key;
    }
    if (!isStale && way.access_until - MINUTE > this.#world.now()) {
      return way.access;
    }
    // Another command may have got a newer one since.
    const newest = this.#kept(way);
    const isNewer = newest.access !== way.access;
    const next = isNewer ? newest : await refresh(this.#world, this.#profile, newest);
    this.#profile = { name, address, way: next };
    // Meanwhile someone may have signed in anew under this name, or signed out. That stays.
    if (!isNewer && this.#kept(way).refresh === newest.refresh) {
      save(this.#world, this.#profile);
    }
    return next.access;
  }

  async #send(tool: string, input: Fields, isStale: boolean): Promise<Answer> {
    const token = await this.#token(isStale);
    return ask(this.#world, `${this.#profile.address}/mcp`, {
      method: 'POST',
      headers: {
        Authorization: `Bearer ${token}`,
        'Content-Type': 'application/json',
        Accept: 'application/json, text/event-stream',
        'MCP-Protocol-Version': VERSION,
        'Mcp-Method': 'tools/call',
        'Mcp-Name': tool,
      },
      body: envelope(tool, input),
    });
  }

  async #call(tool: string, input: Fields): Promise<Json> {
    const first = await this.#send(tool, input, false);
    const answer = first.status === 401 ? await this.#send(tool, input, true) : first;
    const body = fieldsOf(parse(answer.body));
    const result = fieldsOf(body['result']);
    const said = parse(textOf(fieldsOf(listOf(result['content'])[0])['text']));
    if (answer.status !== 200 || said === undefined) {
      throw explain(body, answer.status, this.#profile);
    }
    if (result['isError'] === true) {
      throw explain(fieldsOf(said), answer.status, this.#profile);
    }
    return said;
  }

  /** What every program may know is kept for a few minutes, so that most commands ask only once. */
  async #known(name: string, tool: string, input: Fields): Promise<Fields> {
    const { host } = new URL(this.#profile.address);
    const path = this.#world.join(this.#world.folders.cache, encodeURIComponent(host), name);
    const kept = fieldsOf(parse(this.#world.read(path) ?? ''));
    const until = kept['until'];
    const now = this.#world.now();
    if (typeof until === 'number' && until > now && until <= now + KEEP && isFields(kept['said'])) {
      return kept['said'];
    }
    const said = fieldsOf(await this.#call(tool, input));
    try {
      this.#world.keep(path, JSON.stringify({ until: now + KEEP, said }));
    } catch {
      // Then it is asked again next time.
    }
    return said;
  }

  async actions(): Promise<readonly Listed[]> {
    const all = await this.#known('actions.json', 'find_actions', {});
    return listOf(all['actions'])
      .filter(isFields)
      .map((one) => ({
        name: textOf(one['name']),
        title: textOf(one['title']),
        topic: textOf(one['topic']) || 'other',
        changes: one['changes_something'] === true,
      }));
  }

  /** Those with all of these words. The instance also looks through what it says about each. */
  async search(words: string): Promise<readonly string[]> {
    const found = fieldsOf(await this.#call('find_actions', { words }));
    return listOf(found['actions']).map((one) => textOf(fieldsOf(one)['name']));
  }

  /** `null` if this instance has no such action for programs. */
  async describe(name: string): Promise<Action | null> {
    try {
      const all = await this.#known(`action-${name}.json`, 'describe_action', { name });
      return {
        name,
        changes: all['changes_something'] === true,
        scope: textOf(all['scope']),
        schema: fieldsOf(all['input_schema']),
        all,
      };
    } catch (failure) {
      if (failure instanceof Failure && failure.code === 'not_found') {
        return null;
      }
      throw failure;
    }
  }

  /** The key makes sure that a change is made once, however often it arrives. */
  async run(name: string, input: Fields, key: string): Promise<Ran> {
    const asked = { name, input, idempotency_key: key };
    const said = fieldsOf(await this.#call('run_action', asked));
    if (said['type'] === 'proposed') {
      return { type: 'proposed', set: fieldsOf(said['change_set']) };
    }
    if (said['type'] !== 'done') {
      throw new Failure(EXIT.refused, 'newer_instance', 'This Openmind answers in a new way.', {
        next: ['Update this tool.'],
      });
    }
    return { type: 'done', answer: said['answer'] ?? null };
  }
}
