import { held, quietly } from './held.ts';
import { fieldOf, type Meeting, type Shared } from './kit.ts';
import { sharedIn } from './shared.ts';

export interface Hand {
  readonly id: string;
  readonly name: string;
  readonly isOwn: boolean;
}

const sinceOf = (value: unknown): number | undefined => {
  const on = fieldOf(value, 'on');
  return typeof on === 'number' ? on : undefined;
};

/** The hands of whoever is still there, in the order they went up. */
function raised(meeting: Meeting, store: Shared): Hand[] {
  const { self, participants } = meeting;
  const all = store.getAll() ?? {};
  return [self, ...participants.joined.toArray()]
    .flatMap(({ id, name }) => {
      const since = sinceOf(all[id]);
      return since === undefined ? [] : [{ id, name: name ?? '', since }];
    })
    .sort((a, b) => a.since - b.since || (a.id < b.id ? -1 : 1))
    .map(({ id, name }) => ({ id, name, isOwn: id === self.id }));
}

const isSame = (a: readonly Hand[], b: readonly Hand[]): boolean =>
  a.length === b.length && a.every(({ id, name }, at) => id === b[at]?.id && name === b[at].name);

/** Raised hands, which everyone's page shares through the room. Nobody keeps them after it. */
export class Hands {
  /** Everyone's who is in the room, the first one first. */
  readonly up = held<readonly Hand[]>([]);
  readonly #meeting: Meeting;
  readonly #now: () => Date;
  readonly #shared: () => Promise<Shared>;
  #isBusy = false;

  constructor(meeting: Meeting, now: () => Date) {
    this.#meeting = meeting;
    this.#now = now;
    this.#shared = sharedIn(meeting, 'raisedHands', (store) => {
      this.#read(store);
    });
    const { self, participants } = meeting;
    const look = () => {
      quietly(async () => {
        this.#read(await this.#shared());
      });
    };
    look();
    self.on('roomJoined', look);
    participants.joined.on('participantJoined', look);
    participants.joined.on('participantLeft', look);
    // Whoever speaks has been let in, so the hand comes down.
    self.on('audioUpdate', () => {
      if (self.audioEnabled && this.#isUp()) {
        this.lower(self.id);
      }
    });
  }

  readonly lower = (id: string): void => {
    quietly(() => this.#put(id, null));
  };

  /** Whether it worked. */
  readonly toggleOwn = async (): Promise<boolean> => {
    if (this.#isBusy) {
      return true;
    }
    this.#isBusy = true;
    try {
      const value = this.#isUp() ? null : { on: this.#now().getTime() };
      await this.#put(this.#meeting.self.id, value);
      return true;
    } catch {
      return false;
    } finally {
      this.#isBusy = false;
    }
  };

  #isUp(): boolean {
    return this.up.now().some(({ isOwn }) => isOwn);
  }

  #read(store: Shared): void {
    const next = raised(this.#meeting, store);
    if (!isSame(this.up.now(), next)) {
      this.up.tell(next);
    }
  }

  async #put(id: string, value: { on: number } | null): Promise<void> {
    const store = await this.#shared();
    await store.set(id, value, true, true);
    this.#read(store);
  }
}
