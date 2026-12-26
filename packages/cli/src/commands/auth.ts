import { type Call, type Command, instanceOf, note, only, print } from '../command.ts';
import { EXIT, type Exit, Failure, usage } from '../failure.ts';
import { Instance } from '../instance.ts';
import { type Fields, fieldsOf, parse, textOf } from '../json.ts';
import { type Begun, checkInstance, codePage, finish, question, revoke } from '../oauth.ts';
import {
  addressOf,
  checkName,
  chosen,
  forget,
  known,
  load,
  nameFor,
  type Profile,
  save,
  setCurrent,
  type Way,
} from '../profiles.ts';
import { MINUTE } from '../time.ts';
import type { World } from '../world.ts';

const LOGIN_WAITS = 5 * MINUTE;

/** What may be shown of a sign-in: never a token or a key. */
function shown({ name, address, way }: Profile): Fields {
  const about = { profile: name, address };
  return way.type === 'key'
    ? { ...about, signed_in_with: 'key' }
    : { ...about, person: way.person, scopes: way.scopes, ends_at: way.ends_at };
}

async function keep(call: Call, profile: Profile): Promise<Exit> {
  const { world } = call;
  const before = load(world, profile.name);
  save(world, profile);
  setCurrent(world, profile.name);
  if (before?.way.type === 'sign_in') {
    // Nobody can use the old one from here any more, so it should not go on.
    await revoke(world, before.address, before.way);
  }
  print(call, { type: 'signed_in', ...shown(profile) });
  return EXIT.done;
}

function hasBrowser({ env }: World): boolean {
  const isElsewhere = env['SSH_CONNECTION'] !== undefined || env['CI'] !== undefined;
  const hasScreen =
    env['DISPLAY'] !== undefined ||
    env['WAYLAND_DISPLAY'] !== undefined ||
    env['OPENMIND_OS'] !== 'linux';
  return !isElsewhere && hasScreen;
}

const late = () =>
  new Failure(EXIT.signIn, 'not_signed_in', 'Nobody answered in the browser.', {
    next: [
      'Is the browser on another machine? Then use: openmind auth login <address> --no-browser',
    ],
  });

function codeIn(answer: URLSearchParams, address: string): string {
  if (answer.get('iss') !== address) {
    throw new Failure(EXIT.signIn, 'not_signed_in', 'The browser came back with another sign-in.');
  }
  const code = answer.get('code');
  if (code === null) {
    const why = answer.get('error') === 'access_denied' ? 'You said no.' : 'Openmind said no.';
    throw new Failure(EXIT.signIn, 'not_signed_in', `${why} Nobody is signed in.`);
  }
  return code;
}

async function inBrowser(call: Call, begun: Begun, more: Readonly<Record<string, string>>) {
  const { world } = call;
  const state = world.random();
  const listening = await world.listen(state, LOGIN_WAITS);
  try {
    const here = { ...begun, returns_to: listening.address };
    const page = question(world, here, { ...more, state });
    note(call, `Opening your browser. If it does not open, go to:\n${page}`);
    world.browse(page);
    const answer = await listening.answer;
    if (answer === null) {
      throw late();
    }
    return await finish(world, here, codeIn(answer, begun.address));
  } finally {
    listening.close();
  }
}

/** One file for each, so that two sign-ins can be under way at once. */
const pending = (world: World, name: string) =>
  world.join(world.folders.settings, 'begun', `${name}.json`);

async function byHand(call: Call, begun: Begun, more: Readonly<Record<string, string>>) {
  const { world } = call;
  const page = question(world, begun, more);
  if (world.canAnswer) {
    world.err(`Open this page in any browser:\n${page}\n`);
    const code = await world.question('Then type the code that it shows: ');
    return finish(world, begun, code.trim());
  }
  // An assistant can't wait for a person here. It hands over the link, and comes back later.
  world.keep(pending(world, begun.profile), JSON.stringify(begun));
  const next = `openmind auth finish <code> --as ${begun.profile}`;
  print(call, { type: 'open_this', address: page, next });
  note(call, `Give the person this link. It shows them a code. Then run: ${next}`);
  return null;
}

async function withKey(call: Call, address: string, profile: string): Promise<Exit> {
  const key = (await call.world.input()).trim();
  if (!key.startsWith('omk.')) {
    throw usage(
      'An API key begins with omk. and is piped in.',
      `openmind auth login ${address} --with-key < key.txt`,
    );
  }
  const way: Way = { type: 'key', key };
  const kept = { name: profile, address, way };
  await new Instance(call.world, kept).search('get_instance');
  return keep(call, kept);
}

async function login(call: Call): Promise<Exit> {
  const { world, options } = call;
  const address = addressOf(only(call, 'address, such as studio.example'));
  const profile = checkName(options.get('as') ?? call.common.profile ?? nameFor(address));
  await checkInstance(world, address);
  if (options.has('with-key')) {
    return withKey(call, address, profile);
  }
  const verifier = world.random();
  const begun = { address, profile, verifier, returns_to: codePage(address) };
  const scopes = options.get('scopes');
  const more = scopes === undefined ? {} : { scope: scopes.replaceAll(',', ' ') };
  const isByHand = options.has('no-browser') || !hasBrowser(world);
  const way = await (isByHand ? byHand(call, begun, more) : inBrowser(call, begun, more));
  return way === null ? EXIT.waits : keep(call, { name: profile, address, way });
}

/** Which sign-in the code is for. It never goes to a studio that it might not be from. */
function begunAs({ world, options, common }: Call): string {
  const named = options.get('as') ?? common.profile;
  if (named !== undefined) {
    return checkName(named);
  }
  const all = world
    .list(world.join(world.folders.settings, 'begun'))
    .filter((name) => name.endsWith('.json'))
    .map((name) => name.slice(0, -'.json'.length));
  if (all.length > 1) {
    throw usage(`Several sign-ins have begun: ${all.join(', ')}.`, 'Say which one with --as.');
  }
  return all[0] ?? 'none';
}

async function finishLogin(call: Call): Promise<Exit> {
  const { world } = call;
  const code = only(call, 'code, from the page');
  const name = begunAs(call);
  const kept = fieldsOf(parse(world.read(pending(world, name)) ?? ''));
  const begun = {
    address: textOf(kept['address']),
    profile: textOf(kept['profile']),
    verifier: textOf(kept['verifier']),
    returns_to: textOf(kept['returns_to']),
  };
  if (begun.verifier === '') {
    throw usage('No sign-in has begun here.', 'Begin with: openmind auth login <address>');
  }
  const way = await finish(world, begun, code);
  world.keep(pending(world, name), null);
  return keep(call, { name: begun.profile, address: begun.address, way });
}

async function status(call: Call): Promise<Exit> {
  const instance = instanceOf(call);
  await instance.search('get_instance');
  print(call, { ...shown(instance.profile), works: true });
  return EXIT.done;
}

function list(call: Call): Promise<Exit> {
  const { names, current } = known(call.world);
  const items = names
    .map((name) => load(call.world, name))
    .filter((profile) => profile !== null)
    .map((profile) => ({ ...shown(profile), current: profile.name === current }));
  print(call, { items });
  return Promise.resolve(EXIT.done);
}

function use(call: Call): Promise<Exit> {
  const profile = chosen(call.world, only(call, 'profile'));
  setCurrent(call.world, profile.name);
  print(call, { type: 'uses', ...shown(profile) });
  return Promise.resolve(EXIT.done);
}

async function logout(call: Call): Promise<Exit> {
  const { world } = call;
  const { name, address, way } = chosen(world, call.common.profile);
  if (name === 'environment' && way.type === 'key') {
    throw usage('This key comes from OPENMIND_KEY. Take it out of the environment.');
  }
  const isEnded = way.type === 'sign_in' && (await revoke(world, address, way));
  forget(world, name);
  if (!isEnded) {
    const what = way.type === 'key' ? 'The key still works' : 'It may still be allowed there';
    note(call, `${what}. End it in Openmind, in your account under assistants and programs.`);
  }
  print(call, { type: 'signed_out', profile: name, address, ended_there: isEnded });
  return EXIT.done;
}

export const auth: readonly Command[] = [
  {
    name: 'auth login',
    takes: '<address>',
    about: "Signs in to a studio's Openmind, hosted for it or by itself, in your browser.",
    options: [
      { name: 'no-browser', about: 'Shows a link, and takes the code that it leads to' },
      { name: 'scopes', value: '<a,b>', about: 'Asks for no more than these, such as read_studio' },
      { name: 'as', value: '<profile>', about: 'The name to keep it under. Otherwise the address' },
      { name: 'with-key', about: 'Takes an API key that is piped in, for a server' },
    ],
    run: login,
  },
  {
    name: 'auth finish',
    takes: '<code>',
    about: 'Ends a sign-in that began without a browser.',
    takesAny: true,
    options: [{ name: 'as', value: '<profile>', about: 'Which one, if several have begun' }],
    run: finishLogin,
  },
  { name: 'auth status', about: 'Says as whom you act, where, and what you may do.', run: status },
  { name: 'auth list', about: 'Lists all sign-ins on this computer.', run: list },
  {
    name: 'auth use',
    takes: '<profile>',
    about: 'Picks the sign-in that counts when --profile is not given.',
    run: use,
  },
  { name: 'auth logout', about: 'Ends the sign-in, here and at the studio.', run: logout },
];
