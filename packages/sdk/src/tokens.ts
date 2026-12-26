import { type Around, type Caller, isProblemOf, type Schemas } from './calls.ts';
import type { Keep } from './keep.ts';
import { type Kept, readKept } from './kept.ts';

type SignedIn = Schemas['SignedInOnSite'];

export const SESSION = '/api/v1/sites/session';
/** A token that is over in less than this is changed for a new one first. */
const SOON = 60_000;

export interface Stores {
  /** For this tab: the token itself. */
  readonly tab: Keep;
  /** For the next visit: only that there may be a sign-in to renew. */
  readonly browser: Keep;
}

export interface Tokens {
  /** The one to send now, after a renewal if that is due. */
  readonly now: () => Promise<string | undefined>;
  /** After one was refused: a new one of the same sign-in, or nothing. */
  readonly afterRefusal: (refused: string) => Promise<string | undefined>;
  readonly keep: (signedIn: SignedIn) => void;
  readonly forget: () => void;
}

function shelf(name: string, { tab, browser }: Stores, now: () => number) {
  return {
    read: () => readKept(tab.getItem(name)),
    mayRenew: () => browser.getItem(name) !== null,
    keep: ({ token, site_session_id, ends_at, renews }: SignedIn): void => {
      const endsAt = Date.parse(ends_at);
      // A new one that is over already: the clock of this device is wrong.
      const isKnown = endsAt > now() + SOON;
      const kept: Kept = {
        token,
        session: site_session_id,
        endsAt: isKnown ? endsAt : null,
        renews,
      };
      tab.setItem(name, JSON.stringify(kept));
      if (renews) {
        browser.setItem(name, 'renews');
      } else {
        browser.removeItem(name);
      }
    },
    forgetTab: (): void => {
      tab.removeItem(name);
    },
    forget: (): void => {
      tab.removeItem(name);
      browser.removeItem(name);
    },
  };
}

export function tokens(address: string, calls: Caller, around: Around, stores: Stores): Tokens {
  const kept = shelf(`openmind ${address}`, stores, around.now);
  let renewing: Promise<SignedIn | undefined> | undefined;

  async function askForNext(): Promise<SignedIn | undefined> {
    const sent = { withCookie: true };
    const outcome = await calls.act<SignedIn>(`${SESSION}/renew`, {}, around.newKey(), sent);
    if (outcome.type === 'ok') {
      return outcome.value;
    }
    // Only a clear no ends it. After a lost connection the next call tries again.
    if (isProblemOf(outcome, 'needs_sign_in')) {
      kept.forget();
    }
    return undefined;
  }

  /**
   * Each renewal replaces the one before, so calls at the same moment share one. In another tab
   * someone else may have signed in meanwhile. Then what this page shows is not theirs, so this
   * call goes without a sign-in, and is refused.
   */
  async function renew(before: Kept | undefined): Promise<string | undefined> {
    renewing ??= askForNext().finally(() => {
      renewing = undefined;
    });
    const next = await renewing;
    if (next === undefined) {
      return undefined;
    }
    if (before !== undefined && before.session !== next.site_session_id) {
      kept.forgetTab();
      return undefined;
    }
    kept.keep(next);
    return next.token;
  }
  const isGoodFor = ({ endsAt }: Kept, time: number): boolean =>
    endsAt === null || endsAt > around.now() + time;

  return {
    keep: kept.keep,
    forget: kept.forget,
    now: async () => {
      const before = kept.read();
      if (before !== undefined && isGoodFor(before, SOON)) {
        return before.token;
      }
      const mayRenew = kept.mayRenew() || before?.renews === true;
      const next = mayRenew ? await renew(before) : undefined;
      const still = kept.read();
      return next ?? (still !== undefined && isGoodFor(still, 0) ? still.token : undefined);
    },
    afterRefusal: async (refused) => {
      const before = kept.read();
      if (before !== undefined && before.token !== refused) {
        return before.token;
      }
      if (before?.renews === true) {
        return renew(before);
      }
      kept.forget();
      return undefined;
    },
  };
}
