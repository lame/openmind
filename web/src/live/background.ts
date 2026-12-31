import { held, quietly } from './held.ts';
import type { Answered, Backdrop, Changer, Meeting } from './kit.ts';

/** Our own pictures. They have no people and no place in them, so they fit every studio. */
export const PICTURES = { warm: 'warm', cool: 'cool', leaf: 'leaf', plain: 'plain' } as const;
export type Background = 'none' | 'blur' | keyof typeof PICTURES;
export const BACKGROUNDS: readonly Background[] = ['none', 'blur', 'warm', 'cool', 'leaf', 'plain'];
const BLUR = 50;

export const pictureOf = (one: Background): string | undefined =>
  one === 'none' || one === 'blur' ? undefined : `/live-backgrounds/${PICTURES[one]}.webp`;

export interface BackgroundState {
  /** Whether this browser can do it. No iPhone and no iPad can. */
  readonly isThere: boolean;
  /** What the camera shows now. */
  readonly chosen: Background;
  readonly isBusy: boolean;
  readonly hasFailed: boolean;
}

function check(answer: Answered | undefined): void {
  if (answer?.success === false) {
    throw new Error(answer.message ?? 'The kit said no');
  }
}

/** Blur or a picture behind someone. It is made in their own browser, and nobody else's video changes. */
export class Backgrounds {
  readonly state = held<BackgroundState>({
    isThere: false,
    chosen: 'none',
    isBusy: false,
    hasFailed: false,
  });
  readonly #meeting: Meeting;
  readonly #origin: string;
  #backdrop: Backdrop | undefined;
  /** Its model is large, so it comes with the first choice. */
  #coming: Promise<Changer> | undefined;
  #running: unknown;

  constructor(
    meeting: Meeting,
    { load, origin }: { load: () => Promise<Backdrop>; origin: string },
  ) {
    this.#meeting = meeting;
    this.#origin = origin;
    quietly(async () => {
      const found = await load();
      if (found.isSupported()) {
        this.#backdrop = found;
        this.#tell({ isThere: true });
      }
    });
  }

  readonly choose = async (one: Background): Promise<void> => {
    const { isBusy, chosen } = this.state.now();
    if (isBusy || one === chosen) {
      return;
    }
    this.#tell({ isBusy: true, hasFailed: false });
    try {
      await this.#change(one);
      this.#tell({ isBusy: false });
    } catch {
      this.#tell({ isBusy: false, hasFailed: true });
    }
  };

  #tell(more: Partial<BackgroundState>): void {
    this.state.tell({ ...this.state.now(), ...more });
  }

  async #changer(backdrop: Backdrop): Promise<Changer> {
    this.#coming ??= backdrop.init({ meeting: this.#meeting });
    try {
      return await this.#coming;
    } catch (fault) {
      this.#coming = undefined;
      throw fault;
    }
  }

  async #make(one: Background): Promise<unknown> {
    if (one === 'none' || this.#backdrop === undefined) {
      return undefined;
    }
    const changer = await this.#changer(this.#backdrop);
    const picture = pictureOf(one);
    return picture === undefined
      ? changer.createBackgroundBlurVideoMiddleware(BLUR)
      : changer.createStaticBackgroundVideoMiddleware(`${this.#origin}${picture}`);
  }

  /** The new one is ready before the old one goes, so the room behind shows only for a moment. */
  async #change(one: Background): Promise<void> {
    const { self } = this.#meeting;
    const next = await this.#make(one);
    if (this.#running !== undefined) {
      check(await self.removeVideoMiddleware(this.#running));
      this.#running = undefined;
      this.#tell({ chosen: 'none' });
    }
    if (next !== undefined) {
      check(await self.addVideoMiddleware(next));
      this.#running = next;
      this.#tell({ chosen: one });
    }
  }
}
