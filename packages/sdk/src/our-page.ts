import type { Caller, Outcome, Page, Schemas } from './calls.ts';
import type { Keep } from './keep.ts';
import { type Away, readAway } from './kept.ts';
import { challengeOf, random } from './pkce.ts';

export interface OurPage {
  /**
   * The address of our own page, for a password, a passkey, another service or a second factor.
   * It comes back to `returnTo`, at an address of the website that the owner has listed.
   */
  readonly goToOurPage: (returnTo: string) => Promise<Outcome<{ readonly url: string }>>;
  /**
   * For the page they come back to: signs them in with what its address says, and takes that out of
   * the address. `null` if they do not come from our page. It has to be in the tab they left from.
   */
  readonly comeBack: () => Promise<Outcome<Schemas['SiteSignIn']> | null>;
}

type Grant = Extract<Schemas['FinishSiteSignIn'], { type: 'grant' }>;

async function asked(
  { state, verifier }: Away,
  about: { readonly site_id: string; readonly return_to: string },
): Promise<string> {
  const code_challenge = await challengeOf(verifier);
  const query = { ...about, state, code_challenge, code_challenge_method: 'S256' };
  return new URLSearchParams(query).toString();
}

/** The way to our own page and back. */
export function ourPage(
  address: string,
  { calls, tab, page }: { readonly calls: Caller; readonly tab: Keep; readonly page: Page },
  finish: (grant: Grant) => Promise<Outcome<Schemas['SiteSignIn']>>,
): OurPage {
  const awayName = `openmind away ${address}`;

  async function send(site_id: string, return_to: string): Promise<{ readonly url: string }> {
    const away: Away = { state: random(), verifier: random() };
    tab.setItem(awayName, JSON.stringify(away));
    const back = new URL(return_to);
    back.hash = '';
    return {
      url: `${address}/sign-in/for-site?${await asked(away, { site_id, return_to: back.href })}`,
    };
  }

  return {
    goToOurPage: async (returnTo) => {
      const here = await calls.read<Schemas['SiteHere']>(
        '/api/v1/public/sites/here',
        undefined,
        {},
      );
      if (here.type !== 'ok') {
        return here;
      }
      const { site_id, origin } = here.value;
      return site_id
        ? { type: 'ok', value: await send(site_id, returnTo) }
        : { type: 'not_listed', origin: origin ?? null };
    },
    comeBack: async () => {
      const here = page.address();
      if (here === null) {
        return null;
      }
      const address = new URL(here);
      const { searchParams } = address;
      const [grant, state] = [searchParams.get('grant_code'), searchParams.get('state')];
      const away = readAway(tab.getItem(awayName));
      // A link that someone else made could sign the visitor in to that person's account.
      if (grant === null || away?.state !== state) {
        return null;
      }
      const outcome = await finish({
        type: 'grant',
        grant_code: grant,
        verifier: away.verifier,
      });
      // After a lost connection the page can try the same again.
      if (outcome.type !== 'offline') {
        tab.removeItem(awayName);
        searchParams.delete('grant_code');
        searchParams.delete('state');
        page.become(address.href);
      }
      return outcome;
    },
  };
}
