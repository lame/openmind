import { EXIT, Failure } from './failure.ts';
import { type Fields, fieldsOf, parse, textOf } from './json.ts';
import { ask } from './net.ts';
import { loginAt, type Profile, type Way } from './profiles.ts';
import { SECOND } from './time.ts';
import type { World } from './world.ts';

/** Every instance knows this program: `COMMAND_LINE` in crates/core/src/agent.rs. */
const CLIENT = 'openmind-cli';
/** The page of the instance that shows a code to type here. */
export const codePage = (address: string) => `${address}/oauth/code`;

type SignedIn = Extract<Way, { type: 'sign_in' }>;

/** A sign-in that has begun. */
export interface Begun {
  readonly address: string;
  readonly profile: string;
  readonly verifier: string;
  readonly returns_to: string;
}

/** Says no before anyone types a password there, if this is no Openmind. */
export async function checkInstance(world: World, address: string): Promise<void> {
  const about = `${address}/.well-known/oauth-authorization-server`;
  const { body, status } = await ask(world, about, { method: 'GET' });
  if (status === 429 || status >= 500) {
    const message = `${address} does not answer as it should now (${status}). Try again later.`;
    throw new Failure(EXIT.unreachable, 'no_answer', message);
  }
  if (textOf(fieldsOf(parse(body))['issuer']) !== address) {
    throw new Failure(EXIT.usage, 'not_openmind', `There is no Openmind at ${address}.`, {
      next: ['Give the address at which the studio opens its own Openmind.'],
    });
  }
}

/** The page on which the person decides. */
export function question(
  world: World,
  begun: Begun,
  more: Readonly<Record<string, string>>,
): string {
  const query = new URLSearchParams({
    client_id: CLIENT,
    redirect_uri: begun.returns_to,
    response_type: 'code',
    code_challenge: world.hash(begun.verifier),
    code_challenge_method: 'S256',
    resource: `${begun.address}/mcp`,
    ...more,
  });
  return `${begun.address}/oauth/authorize?${query.toString()}`;
}

async function post(
  world: World,
  address: string,
  form: Readonly<Record<string, string>>,
  tries: number,
) {
  const headers = { 'Content-Type': 'application/x-www-form-urlencoded' };
  const body = new URLSearchParams(form).toString();
  const answer = await ask(world, address, { method: 'POST', headers, body }, tries);
  return { status: answer.status, fields: fieldsOf(parse(answer.body)) };
}

function read(world: World, fields: Fields, before?: SignedIn): SignedIn {
  const lasts = fields['expires_in'];
  return {
    type: 'sign_in',
    person: textOf(fields['person']) || (before?.person ?? ''),
    scopes: textOf(fields['scope']).split(' ').filter(Boolean),
    ends_at: textOf(fields['ends_at']) || (before?.ends_at ?? ''),
    refresh: textOf(fields['refresh_token']),
    access: textOf(fields['access_token']),
    access_until: world.now() + (typeof lasts === 'number' ? lasts : 0) * SECOND,
  };
}

function trouble(status: number, fields: Fields, message: string, next: string): Failure {
  // Anything else than a clear no says nothing about the sign-in, which may still be good.
  return status === 400 && textOf(fields['error']) !== ''
    ? new Failure(EXIT.signIn, 'not_signed_in', message, { next: [next] })
    : new Failure(EXIT.unreachable, 'no_answer', `The sign-in got no useful answer (${status}).`);
}

export async function finish(world: World, begun: Begun, code: string): Promise<SignedIn> {
  const form = {
    grant_type: 'authorization_code',
    client_id: CLIENT,
    redirect_uri: begun.returns_to,
    code_verifier: begun.verifier,
    resource: `${begun.address}/mcp`,
    code,
  };
  // Once: a code that comes twice ends the sign-in.
  const { status, fields } = await post(world, `${begun.address}/oauth/token`, form, 1);
  if (status !== 200) {
    const message = 'This code is wrong, too old, was used before, or is from an earlier link.';
    throw trouble(status, fields, message, `Begin again: ${loginAt(begun.profile, begun.address)}`);
  }
  return read(world, fields);
}

export async function refresh(world: World, profile: Profile, way: SignedIn): Promise<SignedIn> {
  const { address, name } = profile;
  const form = {
    grant_type: 'refresh_token',
    client_id: CLIENT,
    refresh_token: way.refresh,
  };
  // Openmind takes the same one again for a minute, and later ends the sign-in. Two tries fit.
  const { status, fields } = await post(world, `${address}/oauth/token`, form, 2);
  if (status !== 200) {
    const message = `The sign-in at ${address} has ended, or someone stopped it.`;
    throw trouble(status, fields, message, `Sign in again: ${loginAt(name, address)}`);
  }
  return read(world, fields, way);
}

/** Ends it at the instance too. Whether that worked is said, and stops nothing. */
export async function revoke(world: World, address: string, way: SignedIn): Promise<boolean> {
  try {
    const form = { token: way.refresh };
    return (await post(world, `${address}/oauth/revoke`, form, 2)).status === 200;
  } catch {
    return false;
  }
}
