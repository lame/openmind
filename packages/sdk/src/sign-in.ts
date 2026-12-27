import type { Around, Caller, Outcome, Schemas } from './calls.ts';
import type { Keep } from './keep.ts';
import { type OurPage, ourPage } from './our-page.ts';
import { SESSION, type Tokens } from './tokens.ts';

type Finished = Schemas['SiteSignIn'];

export interface SignIn extends OurPage {
  /** Sends a code to that address. The answer does not say whether we know it. */
  readonly start: (email: string, language?: string) => Promise<Outcome<Schemas['CodeSent']>>;
  /**
   * With the code that they typed. `continue` comes for a person with a second factor: send them
   * to `goToOurPage`.
   */
  readonly finish: (challengeId: string, code: string) => Promise<Outcome<Finished>>;
  /** Whether someone is signed in here, also from an earlier visit. */
  readonly isSignedIn: () => Promise<boolean>;
  readonly signOut: () => Promise<Outcome<Schemas['SiteSessionOver']>>;
}

export function signIn(
  address: string,
  { calls, tokens, tab }: { readonly calls: Caller; readonly tokens: Tokens; readonly tab: Keep },
  { newKey, page }: Pick<Around, 'newKey' | 'page'>,
): SignIn {
  async function finish(input: Schemas['FinishSiteSignIn']): Promise<Outcome<Finished>> {
    // Who was signed in here before is signed out with it.
    const sent = { withCookie: true, token: await tokens.now() };
    const outcome = await calls.act<Finished>(`${SESSION}/finish`, input, newKey(), sent);
    if (outcome.type === 'ok' && outcome.value.type === 'signed_in') {
      tokens.keep(outcome.value);
    }
    return outcome;
  }

  return {
    start: (email, language) =>
      calls.act(`${SESSION}/start`, { email, language: language ?? null }, newKey(), {}),
    finish: (challengeId, code) => finish({ type: 'code', challenge_id: challengeId, code }),
    ...ourPage(address, { calls, tab, page }, finish),
    isSignedIn: async () => (await tokens.now()) !== undefined,
    signOut: async () => {
      const token = await tokens.now();
      tokens.forget();
      return calls.act(`${SESSION}/end`, {}, newKey(), { token, withCookie: true });
    },
  };
}
