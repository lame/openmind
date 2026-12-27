import type { Schemas } from '../calls.ts';
import type { Around, Next } from './orders.ts';
import { resume } from './places.ts';

type SignedIn = Schemas['SiteSignIn'];

/** After a sign-in, here or on our page. */
const welcome = (around: Around, signedIn: SignedIn): Promise<Next> | Next =>
  signedIn.type === 'signed_in' && signedIn.new_here ? { type: 'name' } : resume(around);

export async function begin(around: Around): Promise<Next> {
  const { signIn } = around.studio;
  const back = await signIn.comeBack();
  if (back?.type === 'ok') {
    return welcome(around, back.value);
  }
  if (back?.type === 'offline') {
    return back;
  }
  return (await signIn.isSignedIn()) ? known(around) : { type: 'who' };
}

/** Someone who left before they said their name is asked again. */
async function known(around: Around): Promise<Next> {
  const who = await around.studio.read('/api/v1/sites/session/who');
  if (who.type !== 'ok') {
    return who;
  }
  return who.value.given_name === '' ? { type: 'name' } : resume(around);
}

export async function email({ studio }: Around, to: string, language?: string): Promise<Next> {
  const outcome = await studio.signIn.start(to, language);
  if (outcome.type !== 'ok') {
    return outcome;
  }
  const { challenge_id, minutes } = outcome.value;
  return { type: 'code', email: to, challengeId: challenge_id, minutes };
}

export async function code(
  around: Around,
  returnTo: () => string,
  challengeId: string,
  typed: string,
): Promise<Next> {
  const { signIn } = around.studio;
  const outcome = await signIn.finish(challengeId, typed);
  if (outcome.type !== 'ok') {
    return outcome;
  }
  if (outcome.value.type === 'signed_in') {
    return welcome(around, outcome.value);
  }
  const page = await signIn.goToOurPage(returnTo());
  return page.type === 'ok'
    ? { type: 'elsewhere', url: page.value.url, why: 'second_factor' }
    : page;
}

export async function name(around: Around, typed: Schemas['UpdateMe']): Promise<Next> {
  const outcome = await around.press('/api/v1/me/update', typed);
  return outcome.type === 'ok' ? resume(around) : outcome;
}
