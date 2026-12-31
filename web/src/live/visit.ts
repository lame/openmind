import type { ActInput, ActPath, Api, Failure, Schemas } from '../api/client.ts';
import type { Platform } from '../platform/platform.ts';
import { held } from './held.ts';
import type { PageLink } from './link.ts';
import type { InviteFrom, RoomAsk } from './room.ts';

export type Entry = Schemas['LiveEntry'];
export type EventInfo = Schemas['LiveEventInfo'];

const SECOND = 1_000;
const MINUTE = 60 * SECOND;
export const HOUR = 60 * MINUTE;
/** A room that is not ready is asked for again this often, and this many times. */
const AGAIN = 15 * SECOND;
const AGAIN_SPREAD = 5 * SECOND;
const MOST_TRIES = 6;
/** How often the waiting page looks whether the host has begun: in the last hour, and before. */
const LOOK_SOON = 15 * SECOND;
const LOOK_LATER = MINUTE;
/** Not everyone comes in within the same second. */
const SPREAD = 10 * SECOND;
/** How often the page of the host says that they are in the room. */
const TELL = 30 * SECOND;
const NAME = 'live-name';

/** What the page shows. */
export type View = Dead | BeforeRoom | Alive;
/** Where the page has nothing more to do by itself. */
export type Dead =
  | { readonly at: 'no-link' }
  | { readonly at: 'problem' }
  | { readonly at: 'gone' }
  | { readonly at: 'called-off' }
  | { readonly at: 'elsewhere'; readonly address: string };
export type BeforeRoom =
  | { readonly at: 'waiting'; readonly event: EventInfo; readonly isShared: boolean }
  | { readonly at: 'name'; readonly event: EventInfo; readonly isRefused: boolean }
  | { readonly at: 'door'; readonly event: EventInfo; readonly open: () => void };
type Alive =
  | { readonly at: 'opening' }
  | { readonly at: 'busy' }
  | { readonly at: 'room' }
  | { readonly at: 'stop' }
  | { readonly at: 'stopped' }
  | {
      readonly at: 'after';
      readonly entry: Entry;
      /** They left, and it goes on without them. */
      readonly isStillOn: boolean;
      readonly canGoBack: boolean;
    };

export interface Around {
  readonly api: Api;
  readonly page: PageLink | null;
  readonly platform: Pick<Platform, 'chance' | 'copy' | 'kept' | 'now' | 'origin'>;
  /** Takes what stands after the link out of the address, or a reload would ask again. */
  readonly forgetStop: () => void;
  readonly openRoom: (
    ask: Pick<
      RoomAsk,
      'pass' | 'role' | 'invite' | 'isOver' | 'door' | 'onIn' | 'onShown' | 'onOut'
    >,
  ) => Promise<void>;
}

type LivePath = Extract<ActPath, `/api/v1/live/${string}`>;

/** One person's visit to the live page, from the link to the goodbye. */
export class Visit {
  readonly view = held<View>({ at: 'opening' });
  readonly #around: Around;
  readonly #link: string;
  #name: string;
  #ahead = 0;
  #tries = 0;
  /** This visit waited here or typed a name, so nothing is left to press. */
  #isStraight = false;
  #waits: ReturnType<typeof setTimeout> | undefined;
  #telling: ReturnType<typeof setInterval> | undefined;
  /** Only the answer to the last question counts. */
  #turn = 0;

  constructor(around: Around) {
    this.#around = around;
    this.#link = around.page?.link ?? '';
    this.#name = around.platform.kept.take(NAME) ?? '';
    if (this.#name !== '') {
      // A reload does not ask again.
      around.platform.kept.put(NAME, this.#name);
    }
    if (around.page === null) {
      this.view.tell({ at: 'no-link' });
    } else if (around.page.wantsToStop) {
      // It asks first, because some programs for email open every link by themselves.
      this.view.tell({ at: 'stop' });
    } else {
      void this.#enter();
    }
  }

  /** By our server's clock, whatever that of the phone says. */
  readonly now = (): number => this.#around.platform.now().getTime() + this.#ahead;

  readonly enter = (): void => {
    this.view.tell({ at: 'opening' });
    void this.#enter();
  };

  readonly sayName = (typed: string): void => {
    this.#name = typed;
    this.#around.platform.kept.put(NAME, typed);
    // A phone plays sound after this press, so the room needs no other.
    this.#isStraight = true;
    this.enter();
  };

  /** Whether it worked. */
  readonly cannotCome = async (isSo: boolean): Promise<boolean> => {
    const answer = await this.#act('/api/v1/live/cannot-come', {
      link: this.#link,
      cannot_come: isSo,
    });
    if (answer.type !== 'ok') {
      return false;
    }
    this.end();
    this.#around.forgetStop();
    if (isSo) {
      this.view.tell({ at: 'stopped' });
    } else {
      this.enter();
    }
    return true;
  };

  readonly keepPlace = (): void => {
    this.#around.forgetStop();
    this.enter();
  };

  /** `newsWords`: the very words someone agreed to, if they ticked the box. */
  readonly claim = async (newsWords: string | null): Promise<'asked' | 'needs-news' | 'failed'> => {
    const answer = await this.#act('/api/v1/live/gift', {
      link: this.#link,
      news_words: newsWords,
    });
    if (answer.type !== 'ok') {
      return 'failed';
    }
    return answer.value.needs_news ? 'needs-news' : 'asked';
  };

  /** Nothing asks or tells any more. */
  end(): void {
    this.#turn += 1;
    clearTimeout(this.#waits);
    clearInterval(this.#telling);
  }

  #act<Path extends LivePath>(path: Path, input: ActInput<Path>) {
    return this.#around.api.act(path, input, crypto.randomUUID());
  }

  #later(time: number, step: () => void): void {
    clearTimeout(this.#waits);
    this.#waits = setTimeout(step, time);
  }

  #report(what: Schemas['LiveTrouble']): void {
    void this.#act('/api/v1/live/trouble', { link: this.#link, what });
  }

  /** `null` without an answer, `undefined` if something else was asked meanwhile. */
  async #ask(): Promise<Entry | null | undefined> {
    this.#turn += 1;
    const own = this.#turn;
    const answer = await this.#act('/api/v1/live/enter', {
      link: this.#link,
      name: this.#name || null,
    });
    if (own !== this.#turn) {
      return undefined;
    }
    if (answer.type !== 'ok') {
      return null;
    }
    const { event } = answer.value;
    if (event != null) {
      this.#ahead = Date.parse(event.now) - this.#around.platform.now().getTime();
    }
    return answer.value;
  }

  async #enter(): Promise<void> {
    clearTimeout(this.#waits);
    const entry = await this.#ask();
    if (entry === null) {
      this.view.tell({ at: 'problem' });
    } else if (entry !== undefined) {
      this.#follow(entry);
    }
  }

  #follow(entry: Entry): void {
    const { state, event, elsewhere } = entry;
    const view = plainView(state);
    if (view !== undefined) {
      this.view.tell(view);
    } else if (state === 'try_again') {
      this.#tryAgain();
    } else if (elsewhere != null) {
      this.view.tell({ at: 'elsewhere', address: elsewhere });
    } else if (event == null) {
      this.view.tell({ at: 'problem' });
    } else {
      this.#followEvent(entry, event);
    }
  }

  #followEvent(entry: Entry, event: EventInfo): void {
    if (entry.state === 'early') {
      this.#waitFor(entry, event);
    } else if (entry.state === 'needs_name') {
      this.view.tell({ at: 'name', event, isRefused: entry.name_refused });
    } else if (entry.state === 'over') {
      this.view.tell({ at: 'after', entry, isStillOn: false, canGoBack: false });
    } else if (entry.pass != null) {
      void this.#goIn(entry, event, entry.pass);
    } else {
      this.view.tell({ at: 'problem' });
    }
  }

  #tryAgain(): void {
    this.#tries += 1;
    if (this.#tries >= MOST_TRIES) {
      this.#tries = 0;
      this.view.tell({ at: 'problem' });
      return;
    }
    this.view.tell({ at: 'busy' });
    this.#later(AGAIN + this.#around.platform.chance() * AGAIN_SPREAD, () => void this.#enter());
  }

  #waitFor(entry: Entry, event: EventInfo): void {
    if (entry.cannot_come) {
      this.view.tell({ at: 'stopped' });
      return;
    }
    this.view.tell({ at: 'waiting', event, isShared: event.kind === 'meeting' });
    this.#wait(event);
  }

  #wait(event: EventInfo): void {
    const opensIn = Date.parse(event.opens_at) - this.now();
    if (opensIn <= 0) {
      this.#later(this.#around.platform.chance() * SPREAD, () => {
        this.#isStraight = true;
        void this.#enter();
      });
      return;
    }
    this.#later(Math.min(opensIn, opensIn <= HOUR ? LOOK_SOON : LOOK_LATER), () => {
      void this.#look(event);
    });
  }

  /** The host may begin before the time. No answer changes nothing: the page asks again. */
  async #look(event: EventInfo): Promise<void> {
    if (this.now() >= Date.parse(event.opens_at)) {
      this.#wait(event);
      return;
    }
    const entry = await this.#ask();
    if (entry === null || entry?.state === 'early') {
      this.#wait(entry?.event ?? event);
    } else if (entry !== undefined) {
      this.#isStraight = true;
      this.#follow(entry);
    }
  }

  async #goIn(entry: Entry, event: EventInfo, pass: string): Promise<void> {
    this.#tries = 0;
    const role = entry.role ?? 'guest';
    this.view.tell({ at: 'opening' });
    try {
      await this.#around.openRoom({
        pass,
        role,
        invite: this.#inviteOf(entry),
        isOver: () => this.now() > Date.parse(event.ends_at),
        door: this.#isStraight ? undefined : () => this.#door(event),
        onIn: () => {
          if (role === 'host') {
            this.#tellHostIsHere(event);
          }
        },
        onShown: () => {
          this.view.tell({ at: 'room' });
        },
        onOut: (how) => {
          this.#goOut(how, entry, event);
        },
      });
    } catch (fault) {
      // Whoever helps them needs to know. It says nothing about the person.
      console.error('The live room did not open', fault);
      this.#report('join');
      this.view.tell({ at: 'problem' });
    }
  }

  #door(event: EventInfo): Promise<void> {
    return new Promise((resolve) => {
      const open = () => {
        this.view.tell({ at: 'opening' });
        resolve();
      };
      this.view.tell({ at: 'door', event, open });
    });
  }

  #goOut(how: 'left' | 'ended' | 'lost', entry: Entry, event: EventInfo): void {
    clearInterval(this.#telling);
    if (how === 'lost') {
      this.#report('drop');
      this.view.tell({ at: 'problem' });
      return;
    }
    const hasLeft = how === 'left';
    const isStillOn = hasLeft && this.now() < Date.parse(event.ends_at);
    this.view.tell({
      at: 'after',
      entry: { ...entry, came: true },
      isStillOn,
      canGoBack: hasLeft,
    });
  }

  /** That lets the guests in, until the time comes at which they get in anyway. */
  #tellHostIsHere(event: EventInfo): void {
    const say = () => {
      if (this.now() < Date.parse(event.opens_at)) {
        void this.#act('/api/v1/live/host-is-here', { link: this.#link });
      } else {
        clearInterval(this.#telling);
      }
    };
    clearInterval(this.#telling);
    this.#telling = setInterval(say, TELL);
    say();
  }

  #inviteOf({ invite_link }: Entry): InviteFrom | undefined {
    const { origin, copy } = this.#around.platform;
    return invite_link == null
      ? undefined
      : {
          link: `${origin}/live#${invite_link}`,
          copy,
          send: async (email) => {
            const answer = await this.#act('/api/v1/live/invite', { link: this.#link, email });
            return answer.type === 'ok' ? 'sent' : notSent(answer);
          },
        };
  }
}

function notSent(failure: Failure): 'address' | 'too-many' | 'not-sent' {
  const code = failure.type === 'problem' ? failure.problem.code : undefined;
  if (code === 'wrong_fields') {
    return 'address';
  }
  return code === 'too_many_requests' ? 'too-many' : 'not-sent';
}

/** What needs to know nothing more. */
function plainView(state: Entry['state']): View | undefined {
  const views: Partial<Record<Entry['state'], View>> = {
    unknown: { at: 'no-link' },
    gone: { at: 'gone' },
    called_off: { at: 'called-off' },
  };
  return views[state];
}
