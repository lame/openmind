import { EXIT, Failure, usage } from './failure.ts';
import { type Fields, fieldsOf, isFields, parse, textOf, textsOf } from './json.ts';
import type { World } from './world.ts';

/** One sign-in, to one instance as one person. */
export interface Profile {
  readonly name: string;
  readonly address: string;
  readonly way: Way;
}

export type Way =
  | { readonly type: 'key'; readonly key: string }
  | {
      readonly type: 'sign_in';
      readonly person: string;
      readonly scopes: readonly string[];
      /** Until then the person let us act. */
      readonly ends_at: string;
      readonly refresh: string;
      readonly access: string;
      readonly access_until: number;
    };

const NAME = /^[a-z0-9][a-z0-9.-]{0,99}$/;

/** What a sign-in with a key from the environment is called. */
const ENVIRONMENT = 'environment';

export function checkName(name: string): string {
  if (name === ENVIRONMENT) {
    throw usage(`"${name}" stands for OPENMIND_KEY. Take another name.`);
  }
  if (!NAME.test(name)) {
    throw usage(`"${name}" can't name a profile.`, 'Use small letters, digits, dots and dashes.');
  }
  return name;
}

/** The command that signs in again under the same name. */
export const loginAt = (name: string, address: string) =>
  `openmind auth login ${address}${name === nameFor(address) || name === ENVIRONMENT ? '' : ` --as ${name}`}`;

/** Such as `studio.example`. */
export const nameFor = (address: string) =>
  new URL(address).host.replaceAll(/[^a-z0-9.-]+/g, '-').replace(/^-+/, '');

const file = (world: World, ...parts: readonly string[]) =>
  world.join(world.folders.settings, ...parts);
const place = (world: World, name: string) => file(world, 'profiles', `${checkName(name)}.json`);

function readWay(kept: Fields): Way | null {
  if (kept['type'] === 'key') {
    return { type: 'key', key: textOf(kept['key']) };
  }
  if (kept['type'] !== 'sign_in') {
    return null;
  }
  const until = kept['access_until'];
  return {
    type: 'sign_in',
    person: textOf(kept['person']),
    scopes: textsOf(kept['scopes']),
    ends_at: textOf(kept['ends_at']),
    refresh: textOf(kept['refresh']),
    access: textOf(kept['access']),
    access_until: typeof until === 'number' ? until : 0,
  };
}

export function load(world: World, name: string): Profile | null {
  const kept = parse(world.read(place(world, name)) ?? '');
  const way = isFields(kept) ? readWay(fieldsOf(kept['way'])) : null;
  return way === null ? null : { name, address: textOf(fieldsOf(kept)['address']), way };
}

const CURRENT = 'current.json';
const END = '.json';

/** The names of all profiles, and which one counts when none is named. */
export function known(world: World): {
  readonly names: readonly string[];
  readonly current: string;
} {
  const names = world
    .list(file(world, 'profiles'))
    .filter((name) => name.endsWith(END))
    .map((name) => name.slice(0, -END.length));
  const current = textOf(fieldsOf(parse(world.read(file(world, CURRENT)) ?? ''))['current']);
  return { names: names.toSorted(), current };
}

export function setCurrent(world: World, current: string): void {
  world.keep(file(world, CURRENT), JSON.stringify({ current }));
}

export function save(world: World, { name, address, way }: Profile): void {
  world.keep(place(world, name), JSON.stringify({ address, way }));
}

export function forget(world: World, name: string): void {
  world.keep(place(world, name), null);
  if (known(world).current === name) {
    // Never another one by itself: a change could then reach the wrong studio.
    setCurrent(world, '');
  }
}

const SIGN_IN = 'Sign in with: openmind auth login <address of the studio>';

/** The profile to act with: the one that was named, that of the environment, or the current one. */
export function chosen(world: World, named: string | undefined): Profile {
  const fromKey = named === undefined ? keyInEnvironment(world) : null;
  if (fromKey !== null) {
    return fromKey;
  }
  const { names, current } = known(world);
  const name = named ?? world.env['OPENMIND_PROFILE'] ?? current;
  const profile = name === '' ? null : load(world, name);
  if (profile !== null) {
    return profile;
  }
  const others =
    names.length === 0 ? [] : [`Profiles here: ${names.join(', ')}. Pick one with --profile.`];
  const message = name === '' ? 'No studio is picked.' : `There is no profile "${name}".`;
  throw new Failure(EXIT.signIn, 'not_signed_in', message, { next: [...others, SIGN_IN] });
}

/** For a server or a build, which has no person at a browser. */
function keyInEnvironment(world: World): Profile | null {
  const key = world.env['OPENMIND_KEY'] ?? '';
  const address = world.env['OPENMIND_ADDRESS'] ?? '';
  if (key === '' && address === '') {
    return null;
  }
  if (key === '' || address === '') {
    throw usage('OPENMIND_KEY and OPENMIND_ADDRESS belong together. Set both, or none.');
  }
  if ((world.env['OPENMIND_PROFILE'] ?? '') !== '') {
    throw usage('OPENMIND_KEY and OPENMIND_PROFILE name two sign-ins. Unset one of them.');
  }
  return { name: ENVIRONMENT, address: addressOf(address), way: { type: 'key', key } };
}

const HERE = ['localhost', '127.0.0.1', '[::1]'];

/** `studio.example`, or anything that begins so, becomes `https://studio.example`. */
export function addressOf(typed: string): string {
  const isHere = HERE.some((host) => typed === host || typed.startsWith(`${host}:`));
  const whole = /^https?:\/\//i.test(typed) ? typed : `${isHere ? 'http' : 'https'}://${typed}`;
  if (!URL.canParse(whole)) {
    throw usage(`"${typed}" is no address.`, 'It looks like studio.example.');
  }
  const url = new URL(whole);
  if (url.protocol !== 'https:' && !HERE.includes(url.hostname)) {
    throw usage('Only an instance on this computer may be reached without https.');
  }
  return url.origin;
}
