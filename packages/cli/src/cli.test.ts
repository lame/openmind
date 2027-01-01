import { expect, it } from 'vitest';
import type { Shown, Visit } from './check/browser.ts';
import { COMMANDS } from './commands/index.ts';
import { EXIT } from './failure.ts';
import { fieldsOf, textOf } from './json.ts';
import { Computer, harbour, problem, signedIn, STUDIO } from './testing.ts';

const tag = ['create-tag', '--name', 'Regulars', '--color', '#336699'] as const;
const SET = { change_set_id: 'chs_1', address: `${STUDIO}/proposals/chs_1`, state: 'open' };

it('signs in without a browser in two steps, and never shows a token', async () => {
  const computer = new Computer();
  computer.says = harbour;
  expect(await computer.run('auth', 'login', 'studio.example', '--no-browser')).toBe(EXIT.waits);
  const { address, next } = fieldsOf(computer.printed);
  expect(next).toBe('openmind auth finish <code> --as studio.example');
  const asked = new URL(textOf(address));
  expect(asked.origin + asked.pathname).toBe(`${STUDIO}/oauth/authorize`);
  expect(Object.fromEntries(asked.searchParams)).toEqual({
    client_id: 'openmind-cli',
    redirect_uri: `${STUDIO}/oauth/code`,
    response_type: 'code',
    code_challenge: 'hash of chance-1',
    code_challenge_method: 'S256',
    resource: `${STUDIO}/mcp`,
  });
  expect(await computer.run('auth', 'finish', 'a-code')).toBe(EXIT.done);
  expect(computer.sentTo('/oauth/token')[0]).toMatchObject({
    code: 'a-code',
    code_verifier: 'chance-1',
  });
  expect(computer.printed).toMatchObject({ person: 'Ana Diaz', profile: 'studio.example' });
  for (const command of ['status', 'list']) {
    expect(await computer.run('auth', command)).toBe(EXIT.done);
    expect(computer.out.join()).toContain('Ana Diaz');
    expect(computer.out.join()).not.toMatch(/access-|refresh-/);
  }
  expect(await computer.run('auth', 'finish', 'a-code')).toBe(EXIT.usage);
});

it('gives nothing to an address that is not an Openmind', async () => {
  const computer = new Computer();
  computer.says = {
    '/.well-known/oauth-authorization-server': () => ({ issuer: 'https://another.example' }),
  };
  expect(await computer.run('auth', 'login', 'studio.example')).toBe(EXIT.usage);
  expect(computer.told['code']).toBe('not_openmind');
  expect(await computer.run('auth', 'login', 'http://studio.example')).toBe(EXIT.usage);
  expect(computer.told['message']).toMatch(/without https/);
});

it('keeps several studios, and acts with the one that is named', async () => {
  const computer = await signedIn();
  computer.says = {
    ...computer.says,
    '/.well-known/oauth-authorization-server': () => ({ issuer: 'https://other.example' }),
  };
  await computer.run('auth', 'login', 'other.example', '--no-browser', '--as', 'other');
  await computer.run('auth', 'finish', 'a-code');
  await computer.run('auth', 'list');
  expect(computer.printed).toMatchObject({
    items: [
      { profile: 'other', current: true },
      { profile: 'studio.example', current: false },
    ],
  });
  await computer.run('auth', 'status', '--profile', 'studio.example');
  expect(computer.printed).toMatchObject({ address: STUDIO });
  computer.env = { OPENMIND_PROFILE: 'studio.example' };
  await computer.run('auth', 'status');
  expect(computer.printed).toMatchObject({ address: STUDIO });
  computer.env = {};
  await computer.run('auth', 'use', 'studio.example');
  await computer.run('auth', 'status');
  expect(computer.printed).toMatchObject({ address: STUDIO });
  // After signing out of the one in use, none is picked by itself.
  expect(await computer.run('auth', 'logout')).toBe(EXIT.done);
  expect(await computer.run('list-tags')).toBe(EXIT.signIn);
  expect(computer.told['next']).toEqual([
    'Profiles here: other. Pick one with --profile.',
    'Sign in with: openmind auth login <address of the studio>',
  ]);
});

it('acts with a key from the environment, for a server', async () => {
  const computer = new Computer();
  computer.says = harbour;
  computer.env = { OPENMIND_ADDRESS: 'studio.example', OPENMIND_KEY: 'omk.secret' };
  expect(await computer.run('list-tags')).toBe(EXIT.done);
  expect(computer.sent.at(-1)?.asked.headers?.['Authorization']).toBe('Bearer omk.secret');
  computer.env = { OPENMIND_KEY: 'omk.secret' };
  expect(await computer.run('list-tags')).toBe(EXIT.usage);
});

it('takes a key that is piped in, and only after it worked', async () => {
  const computer = new Computer();
  computer.says = { ...harbour, find_actions: () => problem('needs_sign_in') };
  const login = ['auth', 'login', 'studio.example', '--with-key'];
  computer.piped = 'omk.secret\n';
  expect(await computer.run(...login)).toBe(EXIT.signIn);
  expect(computer.files.size).toBe(0);
  computer.says = harbour;
  expect(await computer.run(...login)).toBe(EXIT.done);
  expect(computer.out.join()).not.toContain('secret');
  computer.piped = 'a password';
  expect(await computer.run(...login)).toBe(EXIT.usage);
});

it('runs an action, and prints its answer for a program', async () => {
  const computer = await signedIn();
  expect(await computer.run(...tag)).toBe(EXIT.done);
  expect(computer.printed).toEqual({ items: [{ name: 'Regulars' }] });
  const [sent] = computer.sentTo('run_action');
  expect(sent).toMatchObject({ name: 'create_tag', input: { name: 'Regulars', color: '#336699' } });
  // What it takes is asked once in a while, not each time.
  await computer.run(...tag);
  expect(computer.sentTo('describe_action')).toHaveLength(1);
  expect(computer.sentTo('run_action')[1]?.['idempotency_key']).not.toBe(sent?.['idempotency_key']);
});

it('takes all fields at once, with flags on top', async () => {
  const computer = await signedIn();
  computer.piped = '{"name":"Regulars","color":"#000000"}';
  await computer.run('create_tag', '--input', '-', '--color', '#336699');
  computer.files.set('tag.json', computer.piped);
  await computer.run('create_tag', '--input=@tag.json');
  expect(computer.sentTo('run_action').map((one) => one['input'])).toEqual([
    { name: 'Regulars', color: '#336699' },
    { name: 'Regulars', color: '#000000' },
  ]);
  expect(await computer.run('create_tag', '--input', '[1]')).toBe(EXIT.usage);
  expect(await computer.run('create_tag', '--input', '@none.json')).toBe(EXIT.usage);
});

it('only tries a change when asked for a dry run', async () => {
  const computer = await signedIn({
    run_action: () => ({ type: 'done', answer: { needs_person: true, changes: [] } }),
  });
  expect(await computer.run(...tag, '--dry-run')).toBe(EXIT.done);
  expect(computer.sentTo('run_action')).toMatchObject([
    { name: 'preview_changes', input: { changes: [{ action: 'create_tag' }] } },
  ]);
  expect(computer.err.join()).toMatch(/nothing is changed. A person would have to agree/);
  expect(await computer.run('list-tags', '--dry-run')).toBe(EXIT.usage);
});

it('says that a person has to agree, and can wait for them', async () => {
  let looks = 0;
  const computer = await signedIn({
    run_action: ({ name }) => {
      if (name !== 'get_change_set') {
        return { type: 'proposed', change_set: SET };
      }
      looks += 1;
      return { type: 'done', answer: { ...SET, state: looks < 4 ? 'open' : 'applied' } };
    },
  });
  expect(await computer.run(...tag)).toBe(EXIT.waits);
  expect(computer.printed).toMatchObject({ type: 'proposed', address: SET.address });
  expect(computer.err.join()).toContain('openmind wait chs_1');
  expect(await computer.run(...tag, '--wait-for-yes')).toBe(EXIT.done);
  expect(computer.printed).toMatchObject({ state: 'applied' });
  looks = -1000;
  expect(await computer.run('wait', 'chs_1', '--minutes', '1')).toBe(EXIT.waits);
  expect(await computer.run('wait', 'chs_1', '--minutes', 'x')).toBe(EXIT.usage);
});

it('says that a refused proposal was refused', async () => {
  const computer = await signedIn({
    run_action: () => ({ type: 'done', answer: { ...SET, state: 'refused' } }),
  });
  expect(await computer.run('wait', 'chs_1')).toBe(EXIT.refused);
});

it('sends the same key again when there was no answer, and hands it over in the end', async () => {
  const computer = await signedIn();
  const answers = Object.entries(harbour).filter(([name]) => name !== 'run_action');
  computer.says = Object.fromEntries(answers);
  expect(await computer.run(...tag)).toBe(EXIT.unreachable);
  const keys = computer.sentTo('run_action').map((one) => one['idempotency_key']);
  expect([keys.length, new Set(keys).size]).toEqual([3, 1]);
  expect(computer.told['idempotency_key']).toBe(keys[0]);
  computer.says = harbour;
  await computer.run(...tag, '--idempotency-key', textOf(keys[0]));
  expect(computer.sentTo('run_action').at(-1)?.['idempotency_key']).toBe(keys[0]);
});

it('waits as long as it is told when it asked too often', async () => {
  const busy = { status: 429, retryAfter: 7, body: '{"code":"too_many_requests"}' };
  const answers = [busy];
  const computer = await signedIn({
    run_action: () => answers.shift() ?? { type: 'done', answer: {} },
  });
  const before = computer.time;
  expect(await computer.run('list-tags')).toBe(EXIT.done);
  expect(computer.time - before).toBe(7000);
});

it('gets a new token before the old one ends, and keeps it', async () => {
  const computer = await signedIn();
  computer.time += 60 * 60 * 1000;
  await computer.run('list-tags');
  await computer.run('list-tags');
  expect(computer.sentTo('/oauth/token')).toEqual([
    { grant_type: 'refresh_token', client_id: 'openmind-cli', refresh_token: 'refresh-1' },
  ]);
  expect(computer.sent.at(-1)?.asked.headers?.['Authorization']).toBe('Bearer access-2');
});

it('tries a new token once when the old one was refused', async () => {
  const computer = await signedIn({
    run_action: (_, { headers }) =>
      headers?.['Authorization'] === 'Bearer access-1'
        ? { status: 401, retryAfter: null, body: '{"code":"needs_sign_in"}' }
        : { type: 'done', answer: {} },
  });
  expect(await computer.run('list-tags')).toBe(EXIT.done);
});

it('sends nothing from a computer that knows only the older connections', async () => {
  const computer = await signedIn();
  const before = computer.sent.length;
  computer.knowsHybrid = false;
  expect(await computer.run('list-tags')).toBe(EXIT.refused);
  expect(computer.told).toMatchObject({ code: 'old_node' });
  expect(computer.sent).toHaveLength(before);
});

it('says to sign in again when the person stopped it, and keeps it when nobody answers', async () => {
  const computer = await signedIn();
  computer.time += 60 * 60 * 1000;
  computer.says = {
    ...harbour,
    '/oauth/token': () => ({ status: 500, retryAfter: null, body: 'oops' }),
  };
  expect(await computer.run('list-tags')).toBe(EXIT.unreachable);
  computer.says = {
    ...harbour,
    '/oauth/token': () => ({ status: 400, retryAfter: null, body: '{"error":"invalid_grant"}' }),
  };
  expect(await computer.run('list-tags')).toBe(EXIT.signIn);
  expect(computer.told['next']).toEqual([`Sign in again: openmind auth login ${STUDIO}`]);
});

it('says which fields are wrong, as flags', async () => {
  const fields = [{ field: 'color', code: 'wrong_form' }];
  const computer = await signedIn({
    run_action: () => problem('wrong_fields', { status: 422, fields }),
  });
  expect(await computer.run(...tag)).toBe(EXIT.refused);
  expect(computer.told).toMatchObject({ code: 'wrong_fields', next: ['--color: wrong form'] });
});

it('uses the words of the API description for the other problems', async () => {
  const computer = await signedIn({ run_action: () => problem('session_full') });
  await computer.run('list-tags');
  expect(computer.told['message']).toMatch(/^Every place is taken/);
});

it('tells a sign-in that is too narrow from a person who may not', async () => {
  const computer = await signedIn({
    '/oauth/token': () => ({ access_token: 'a', refresh_token: 'r', expires_in: 3600, scope: '' }),
    run_action: () => problem('not_allowed'),
  });
  await computer.run('list-tags');
  expect(computer.told['message']).toBe('This sign-in was not given "read_studio".');
});

it('finds what was meant', async () => {
  const computer = await signedIn();
  expect(await computer.run('add-tag')).toBe(EXIT.usage);
  expect(computer.told['next']).toContain('Did you mean create-tag, list-tags?');
  expect(await computer.run('tags')).toBe(EXIT.done);
  expect(computer.out.join()).toContain('create_tag');
  expect(await computer.run('tags', 'list')).toBe(EXIT.usage);
  expect(computer.told['next']).toContain('Did you mean list-tags, create-tag?');
  expect(await computer.run('../secrets')).toBe(EXIT.usage);
});

it('searches and describes', async () => {
  const computer = await signedIn();
  await computer.run('search', 'create');
  expect(computer.printed).toMatchObject({ items: [{ name: 'create_tag', changes: true }] });
  await computer.run('search');
  expect(fieldsOf(computer.printed)['items']).toHaveLength(2);
  await computer.run('describe', 'create-tag');
  expect(computer.printed).toHaveProperty('input_schema');
  expect(await computer.run('describe', 'nothing')).toBe(EXIT.usage);
});

it('shows how to write an action, with an example that a shell reads', async () => {
  const computer = await signedIn();
  expect(await computer.run('create-tag', '--help')).toBe(EXIT.done);
  const help = computer.out.join();
  expect(help).toContain('--color  <string> Required.');
  expect(help).toContain(`openmind create-tag --name 'Ana'\\''s' --color '#336699'`);
  expect(computer.sentTo('run_action')).toEqual([]);
});

it('sends a field named version to the action, and not to itself', async () => {
  const computer = await signedIn();
  expect(await computer.run('--version')).toBe(EXIT.done);
  expect(computer.out).toEqual(['1.2.3']);
  expect(await computer.run('create-tag', '--version', '1')).toBe(EXIT.usage);
  expect(computer.told['message']).toBe('There is no --version here.');
});

it('shows a person a table, without what could move their screen', async () => {
  const answer = {
    items: [
      { name: 'Reg\u001b[2Julars', people: 12, note: null },
      { name: 'New\u202e', people: 3, note: null },
    ],
  };
  const computer = await signedIn({ run_action: () => ({ type: 'done', answer }) });
  computer.isWatched = true;
  await computer.run('list-tags');
  expect(computer.out.join()).toBe(
    [
      'items:',
      '  name          people  note',
      '  Reg [2Julars  12      -',
      '  New           3       -',
    ].join('\n'),
  );
  await computer.run('list-tags', '--json');
  expect(computer.printed).toEqual(answer);
});

it('explains each of its own commands without a sign-in', async () => {
  const computer = new Computer();
  for (const { name, about } of COMMANDS) {
    expect(await computer.run(...name.split(' '), '--help')).toBe(EXIT.done);
    expect(computer.out.join()).toContain(about);
  }
  expect(await computer.run()).toBe(EXIT.done);
  expect(await computer.run('guide')).toBe(EXIT.done);
  expect(await computer.run('auth')).toBe(EXIT.done);
  expect(await computer.run('auth', 'signin')).toBe(EXIT.usage);
  expect(await computer.run('auth', 'login', '--nope')).toBe(EXIT.usage);
  expect(computer.sent).toEqual([]);
});

/** Signs in to another studio under a name, as `signedIn` did to the first. */
async function signInElsewhere(computer: Computer, name: string): Promise<void> {
  const before = computer.says;
  computer.says = {
    ...harbour,
    '/.well-known/oauth-authorization-server': () => ({ issuer: 'https://other.example' }),
    '/oauth/token': () => ({
      access_token: 'access-elsewhere',
      refresh_token: 'refresh-elsewhere',
      expires_in: 3600,
      scope: 'read_studio',
    }),
  };
  await computer.run('auth', 'login', 'other.example', '--no-browser', '--as', name);
  await computer.run('auth', 'finish', 'a-code', '--as', name);
  computer.says = before;
}

it('never sends the token of one studio to another', async () => {
  let looks = 0;
  const computer = await signedIn({
    run_action: () => {
      looks += 1;
      return looks === 1
        ? { type: 'done', answer: SET }
        : { status: 401, retryAfter: null, body: '{"code":"needs_sign_in"}' };
    },
  });
  // While the command waits, someone signs in elsewhere under the same name.
  const other = await signedIn();
  await signInElsewhere(other, 'studio.example');
  computer.onWait = () => {
    for (const [path, text] of other.files) {
      computer.files.set(path, text);
    }
  };
  expect(await computer.run('wait', 'chs_1')).toBe(EXIT.signIn);
  expect(computer.told['code']).toBe('profile_changed');
  expect(JSON.stringify(computer.sent)).not.toContain('elsewhere');
});

it('does not bring back a sign-in that ended while it got a new token', async () => {
  const computer = await signedIn();
  computer.time += 60 * 60 * 1000;
  const path = 'settings/profiles/studio.example.json';
  computer.says = {
    ...harbour,
    '/oauth/token': () => {
      computer.files.delete(path);
      return { access_token: 'access-2', refresh_token: 'refresh-2', expires_in: 3600, scope: '' };
    },
  };
  await computer.run('list-tags');
  expect(computer.files.has(path)).toBe(false);
});

it('does not lose a proposal when the connection fails while it waits', async () => {
  let looks = 0;
  const computer = await signedIn({
    run_action: ({ name }) => {
      looks += name === 'get_change_set' ? 1 : 0;
      if (name === 'get_change_set' && looks < 8) {
        return { status: 503, retryAfter: null, body: '' };
      }
      return name === 'get_change_set'
        ? { type: 'done', answer: { ...SET, state: 'applied' } }
        : { type: 'proposed', change_set: SET };
    },
  });
  expect(await computer.run(...tag, '--wait-for-yes')).toBe(EXIT.done);
  expect(computer.err[0]).toContain('chs_1');
  looks = -1000;
  expect(await computer.run(...tag, '--wait-for-yes')).toBe(EXIT.waits);
  expect(computer.printed).toMatchObject({ change_set_id: 'chs_1' });
  expect(computer.err.join()).toContain('it may be decided by now');
  // This command never saw it, so it can't say that it waits.
  expect(await computer.run('wait', 'chs_1', '--minutes', '1')).toBe(EXIT.unreachable);
  expect(computer.told['message']).toContain('not known how chs_1 stands');
});

it('names the profile in what to do next', async () => {
  const computer = await signedIn({ run_action: () => ({ type: 'proposed', change_set: SET }) });
  await signInElsewhere(computer, 'work');
  await computer.run('create-tag', '--name', 'a', '--color', 'b', '--profile', 'studio.example');
  expect(computer.err.join()).toContain('openmind wait chs_1 --profile studio.example');
  computer.says = { ...harbour, run_action: () => problem('needs_sign_in') };
  await computer.run('list-tags', '--profile', 'work');
  expect(computer.told['next']).toEqual([
    'Sign in: openmind auth login https://other.example --as work',
  ]);
});

it('takes --profile at a sign-in for the name to keep it under', async () => {
  const computer = new Computer();
  computer.says = harbour;
  await computer.run('auth', 'login', 'studio.example', '--profile', 'work', '--no-browser');
  await computer.run('auth', 'finish', 'a-code');
  expect(computer.printed).toMatchObject({ profile: 'work' });
});

it('sends a code only to the studio that it is from', async () => {
  const computer = new Computer();
  computer.says = harbour;
  await computer.run('auth', 'login', 'studio.example', '--no-browser', '--as', 'one');
  await computer.run('auth', 'login', 'studio.example', '--no-browser', '--as', 'two');
  expect(await computer.run('auth', 'finish', '--a-code')).toBe(EXIT.usage);
  expect(computer.told['message']).toBe('Several sign-ins have begun: one, two.');
  expect(await computer.run('auth', 'finish', '--a-code', '--as', 'one')).toBe(EXIT.done);
  expect(computer.sentTo('/oauth/token')).toMatchObject([
    { code: '--a-code', code_verifier: 'chance-1' },
  ]);
});

it('sends a code once, because a second time would end the sign-in', async () => {
  const computer = new Computer();
  computer.says = harbour;
  await computer.run('auth', 'login', 'studio.example', '--no-browser');
  computer.says = {};
  expect(await computer.run('auth', 'finish', 'a-code')).toBe(EXIT.unreachable);
  expect(computer.sentTo('/oauth/token')).toHaveLength(1);
  expect(computer.told['message']).toBe(
    'studio.example does not answer: nothing answers to /oauth/token.',
  );
});

it('works where nothing can be kept', async () => {
  const computer = new Computer();
  computer.says = harbour;
  computer.env = { OPENMIND_ADDRESS: 'studio.example', OPENMIND_KEY: 'omk.secret' };
  computer.isFull = true;
  expect(await computer.run('list-tags')).toBe(EXIT.done);
});

it('refuses two sign-ins from the environment, and a name that stands for one of them', async () => {
  const computer = new Computer();
  computer.says = harbour;
  computer.env = {
    OPENMIND_ADDRESS: 'studio.example',
    OPENMIND_KEY: 'omk.secret',
    OPENMIND_PROFILE: 'other',
  };
  expect(await computer.run('list-tags')).toBe(EXIT.usage);
  computer.env = {};
  expect(await computer.run('auth', 'login', 'studio.example', '--as', 'environment')).toBe(
    EXIT.usage,
  );
});

it('says when a dry run lacks the right to propose', async () => {
  const computer = await signedIn({
    '/oauth/token': () => ({
      access_token: 'a',
      refresh_token: 'r',
      expires_in: 3600,
      scope: 'edit_offer',
    }),
    run_action: () => problem('not_allowed'),
  });
  await computer.run(...tag, '--dry-run');
  expect(computer.told['message']).toMatch(/not given "draft", which dry runs/);
});

it('says everything to a program as JSON, line by line', async () => {
  const computer = await signedIn({ run_action: () => ({ type: 'proposed', change_set: SET }) });
  await computer.run(...tag);
  await computer.run('tags');
  expect(computer.printed).toMatchObject({
    items: [{ name: 'create_tag' }, { name: 'list_tags' }],
  });
  await computer.run(...tag, '--wait-for-yes');
  for (const line of computer.err) {
    expect(() => {
      JSON.parse(line);
    }).not.toThrow();
  }
});

it('keeps what could move a cursor out of JSON too', async () => {
  const answer = { name: 'New\u009b\u202e' };
  const computer = await signedIn({ run_action: () => ({ type: 'done', answer }) });
  await computer.run('list-tags');
  expect(computer.out).toEqual(['{"name":"New\\u009b\\u202e"}']);
});

it('takes a switch that is turned off for what it says', async () => {
  const computer = await signedIn();
  await computer.run(...tag, '--dry-run=false');
  expect(computer.sentTo('run_action')).toMatchObject([{ name: 'create_tag' }]);
});

it('takes an address in capitals, and help before a command', async () => {
  const computer = await signedIn();
  const login = await computer.run('auth', 'login', 'HTTPS://Studio.example', '--no-browser');
  expect(login).toBe(EXIT.waits);
  await computer.run('help', 'create-tag');
  expect(computer.out.join()).toContain('openmind create-tag');
  expect(computer.out.join()).toContain('Makes a tag.');
});

it('never goes on as another person who signed in under the same name', async () => {
  const path = 'settings/profiles/studio.example.json';
  const grant = (id: string) => ({
    '/oauth/token': () => ({
      access_token: `access-${id}`,
      refresh_token: `omr.grt_${id}.1.proof`,
      expires_in: 3600,
      scope: '',
    }),
  });
  const other = await signedIn(grant('other'));
  const computer = await signedIn({
    ...grant('one'),
    run_action: () => {
      computer.files.set(path, other.files.get(path) ?? '');
      return { status: 401, retryAfter: null, body: '{"code":"needs_sign_in"}' };
    },
  });
  expect(await computer.run('list-tags')).toBe(EXIT.signIn);
  expect(computer.told['code']).toBe('profile_changed');
  expect(computer.sentTo('run_action')).toHaveLength(1);
});

it('tells an instance that is down from an address without one', async () => {
  const computer = new Computer();
  computer.says = {
    '/.well-known/oauth-authorization-server': () => ({ status: 503, retryAfter: null, body: '' }),
  };
  expect(await computer.run('auth', 'login', 'studio.example')).toBe(EXIT.unreachable);
});

it('takes a switch of its own that is turned off, and --version after --json', async () => {
  const computer = new Computer();
  computer.says = harbour;
  const login = ['auth', 'login', 'studio.example', '--no-browser'];
  expect(await computer.run(...login, '--with-key=false')).toBe(EXIT.waits);
  expect(await computer.run(...login, '--with-key=maybe')).toBe(EXIT.usage);
  expect(await computer.run('--json', '--version')).toBe(EXIT.done);
});

const WEBSITE = 'https://www.example.com';
const NOTHING = { spots: [], told: [], fields: [], frames: [], policies: [] };

/** A computer whose browser has seen this page. */
function looksAt(shown: Partial<Shown>, asked = [`${STUDIO}/sdk/v1.js`]) {
  const computer = new Computer();
  let isOpen = true;
  const visit = (address: string): Promise<Visit> =>
    Promise.resolve({
      ...{ address, failed: null, sources: [], asked, refused: [], errors: [] },
      ...{ came: [], blocked: [], policies: [], unreachable: [] },
      look: () => Promise.resolve({ ...NOTHING, ...shown }),
    });
  const close = () => {
    isOpen = false;
    return Promise.resolve();
  };
  computer.browser = { visit, close };
  computer.says = {
    '/api/v1/public/snapshot': () => ({ facts: {}, schedules: [] }),
    '/api/v1/public/sites/here': (_, { headers }) => ({ listed: headers?.['Origin'] === WEBSITE }),
  };
  return { computer, isOpen: () => isOpen };
}

it('checks a website without a sign-in, and says by its exit whether anything is left', async () => {
  const good = looksAt({});
  expect(await good.computer.run('check-site', 'www.example.com')).toBe(EXIT.done);
  expect(good.computer.printed).toMatchObject({ openmind: STUDIO, findings: [] });
  expect(good.isOpen()).toBe(false);

  const bad = looksAt({ fields: [{ where: '#card', about: 'autocomplete=cc-number' }] });
  const pages = [`${WEBSITE}/`, 'https://preview.example.net/'];
  expect(await bad.computer.run('check-site', ...pages)).toBe(EXIT.refused);
  expect(bad.computer.printed).toMatchObject({
    pages,
    guide: `${STUDIO}/developers/sites.md`,
    findings: [{ rule: 'no_card_field', where: '#card' }, { rule: 'website_listed' }],
  });
  expect(bad.computer.out.join()).toContain('origin=https%3A%2F%2Fpreview.example.net');
});

it('needs a page, and a studio that it belongs to', async () => {
  const { computer, isOpen } = looksAt({}, []);
  expect(await computer.run('check-site')).toBe(EXIT.usage);
  expect(await computer.run('check-site', 'ftp://www.example.com')).toBe(EXIT.usage);
  expect(await computer.run('check-site', WEBSITE)).toBe(EXIT.refused);
  expect(computer.printed).toMatchObject({ openmind: null, findings: [{ rule: 'uses_openmind' }] });
  expect(await computer.run('check-site', WEBSITE, '--openmind', STUDIO)).toBe(EXIT.done);
  computer.says = { '/api/v1/public/snapshot': () => ({ items: [] }) };
  expect(await computer.run('check-site', WEBSITE, '--openmind', STUDIO)).toBe(EXIT.usage);
  expect(computer.told['code']).toBe('not_openmind');
  computer.says = {};
  expect(await computer.run('check-site', WEBSITE, '--openmind', STUDIO)).toBe(EXIT.unreachable);
  expect(isOpen()).toBe(false);
});

it('takes no other service for an Openmind, and goes on after a page that can not be read', async () => {
  const { computer } = looksAt({}, ['https://forms.example/api/v1/send', `${STUDIO}/sdk/v1.js`]);
  expect(await computer.run('check-site', WEBSITE)).toBe(EXIT.done);
  expect(computer.printed).toMatchObject({ openmind: STUDIO });
  const other = looksAt({}, ['https://forms.example/api/v1/send']).computer;
  other.says = { '/api/v1/public/snapshot': () => ({ items: [] }) };
  await other.run('check-site', WEBSITE);
  expect(other.printed).toMatchObject({ openmind: null, findings: [{ rule: 'uses_openmind' }] });

  const { visit, close } = computer.browser;
  const odd = async (address: string): Promise<Visit> => ({
    ...(await visit(address)),
    ...(address.endsWith('/odd') && { look: () => Promise.reject(new Error('too odd')) }),
  });
  computer.browser = { visit: odd, close };
  await computer.run('check-site', `${WEBSITE}/odd`, 'https://preview.example.net');
  expect(computer.printed).toMatchObject({
    findings: [
      { rule: 'page_loads', where: `${WEBSITE}/odd`, seen: 'too odd' },
      { rule: 'website_listed', where: 'https://preview.example.net' },
    ],
  });
});

it('does not ask to list a page of this computer', async () => {
  const { computer } = looksAt({});
  expect(await computer.run('check-site', 'http://localhost:3000')).toBe(EXIT.done);
  expect(computer.err.join()).toContain("can't be listed");
});
