import { spawn } from 'node:child_process';
import { mkdtempSync, readdirSync, rmSync, statSync } from 'node:fs';
import { get } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { text } from 'node:stream/consumers';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { type Owner, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
const folder = mkdtempSync(join(tmpdir(), 'openmind-cli-'));
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(async () => {
  rmSync(folder, { recursive: true });
  await server.close();
});

/** Runs the tool as another program does. `onErr` sees what it says while it still runs. */
function run(
  typed: readonly string[],
  { env = {}, onErr }: { env?: Record<string, string>; onErr?: (text: string) => void } = {},
): Promise<{ exit: number | null; answer: unknown; err: string }> {
  return new Promise((resolve, reject) => {
    const own = { PATH: process.env['PATH'] ?? '', OPENMIND_CONFIG_DIR: folder, ...env };
    const started = spawn(process.execPath, ['packages/cli/src/main.ts', ...typed], { env: own });
    let out = '';
    let err = '';
    started.stdout.on('data', (part: Buffer) => {
      out += part.toString();
    });
    started.stderr.on('data', (part: Buffer) => {
      err += part.toString();
      onErr?.(err);
    });
    started.on('error', reject);
    started.on('close', (exit) => {
      const answer: unknown = out.startsWith('{') ? JSON.parse(out) : out;
      resolve({ exit, answer, err });
    });
    started.stdin.end();
  });
}

/** The owner opens the link, and says yes. Gives the address that the browser goes to then. */
async function agree(link: string, scopes: readonly string[]): Promise<string> {
  const asked = Object.fromEntries(new URL(link).searchParams);
  const query = new URLSearchParams(asked).toString();
  expect(await owner.get(`/api/v1/agents/asked?${query}`)).toMatchObject({
    type: 'ask',
    is_built_in: true,
  });
  return textAt(await owner.post('/api/v1/agents/allow', { asked, scopes, days: 30 }), 'address');
}

/** What the browser gets from the tool when it comes back. */
const open = (address: string) =>
  new Promise<string>((resolve, reject) => {
    get(address, (response) => {
      text(response).then(resolve, reject);
    }).on('error', reject);
  });

const SCOPES = [
  'read_public',
  'read_studio',
  'read_people',
  'draft',
  'edit_people',
  'edit_schedule',
];

it('signs in with a code, changes something, and leaves the rest to a person', async () => {
  const begun = await run(['auth', 'login', owner.origin, '--no-browser']);
  expect(begun.exit, begun.err).toBe(4);
  const back = new URL(await agree(textAt(begun.answer, 'address'), SCOPES));
  expect(back.origin + back.pathname).toBe(`${owner.origin}/oauth/code`);
  // It is a page of the app, which shows the code.
  expect(await (await server.fetch(back.pathname + back.search)).text()).toContain('id="app"');
  const signedIn = await run(['auth', 'finish', back.searchParams.get('code') ?? '']);
  expect(signedIn, signedIn.err).toMatchObject({ exit: 0, answer: { person: 'Ana Diaz' } });
  // Only the person can read what is kept.
  for (const name of readdirSync(join(folder, 'profiles'))) {
    expect(statSync(join(folder, 'profiles', name)).mode & 0o077).toBe(0);
  }

  const found = await run(['search', 'tag', 'create']);
  expect(JSON.stringify(found.answer)).toContain('"create_tag"');
  const tag = ['create-tag', '--name', 'Regulars', '--color', '#336699'];
  const tried = await run([...tag, '--dry-run']);
  expect(tried, tried.err).toMatchObject({ exit: 0, answer: { needs_person: false } });
  expect(await run(['list-tags'])).toMatchObject({ exit: 0, answer: { items: [] } });
  const key = ['--idempotency-key', 'the-same-key'];
  const made = await run([...tag, ...key]);
  expect(made.exit, made.err).toBe(0);
  expect(await run([...tag, ...key])).toMatchObject({ exit: 0, answer: made.answer });
  expect(await run(['list-tags'])).toMatchObject({ answer: { items: [{ name: 'Regulars' }] } });

  const flow = {
    kind: 'class',
    copy: { en: { name: 'Slow Flow', summary: '', description: '' } },
    minutes: 60,
    default_capacity: 12,
    delivery: 'in_person',
  };
  const service_id = textAt(await owner.post('/api/v1/services/create', flow), 'service_id');
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  const day = new Date(performance.timeOrigin + 7 * 86_400_000).toISOString().slice(0, 10);
  const proposed = await run([
    ...['create-session', '--studio-id', studio_id, '--service-id', service_id, '--day', day],
    ...['--plan.time', '09:30', '--plan.minutes', '60', '--plan.capacity', '12'],
  ]);
  expect(proposed, proposed.err).toMatchObject({ exit: 4, answer: { type: 'proposed' } });
  const change_set_id = textAt(proposed.answer, 'change_set_id');
  const waiting = run(['wait', change_set_id]);
  const preview_hash = textAt(proposed.answer, 'preview_hash');
  await owner.post('/api/v1/change-sets/apply', { change_set_id, preview_hash });
  expect(await waiting).toMatchObject({ exit: 0, answer: { state: 'applied' } });

  const refused = await run(['create-tag', '--name', '', '--color', 'red']);
  expect(refused.exit).toBe(1);
  expect(JSON.parse(refused.err)).toMatchObject({ error: { code: 'wrong_fields' } });
  await owner.post('/api/v1/agents/grants/stop-all', { everyone: true });
  const stopped = await run(['list-tags']);
  expect(stopped.exit).toBe(3);
  expect(stopped.err).toContain(`openmind auth login ${owner.origin}`);
});

it('signs in through the browser of this computer', async () => {
  let isAsked = false;
  const page: { text: string } = { text: '' };
  const signedIn = await run(['auth', 'login', owner.origin, '--as', 'mine'], {
    // It believes there is a screen, and finds no browser to open.
    env: { DISPLAY: ':99', PATH: '' },
    onErr: (err) => {
      const link = /http[^\s"\\]+/.exec(err)?.[0];
      if (link !== undefined && err.endsWith('\n') && !isAsked) {
        isAsked = true;
        void agree(link, ['read_studio'])
          .then(open)
          .then((shown) => (page.text = shown));
      }
    },
  });
  expect(signedIn, signedIn.err).toMatchObject({
    exit: 0,
    answer: { profile: 'mine', scopes: ['read_studio'] },
  });
  expect(page.text).toContain('You can close this page');
  const narrow = await run(['create-tag', '--name', 'New', '--color', '#336699']);
  expect(narrow.exit).toBe(1);
  expect(narrow.err).toContain('This sign-in was not given \\"edit_people\\"');
  expect(await run(['auth', 'logout'])).toMatchObject({ exit: 0, answer: { ended_there: true } });
  expect((await run(['list-tags'])).exit).toBe(3);
});
