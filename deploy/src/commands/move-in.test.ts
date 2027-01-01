import { createCipheriv, hkdfSync } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { isFields, parseJson, type Fields } from '../json.ts';
import { run } from '../main.ts';
import { makeRelease, type BuiltRelease } from '../release-fixture.ts';
import { createFakeWorld, type FakeCloudflare } from '../testing.ts';
import type { World } from '../world.ts';

const OLD = 'https://old.example.com';
const NEW = 'https://openmind.made-up.workers.dev';
const SECRET = Buffer.alloc(32, 1).toString('base64url');
const ROOT = Buffer.alloc(32, 2).toString('base64url');
const TICKET = `openmind-move-1.${SECRET}.${OLD}`;
const CODE = '246810';

function sealRoot(secret = SECRET, origin = OLD, root = ROOT): string {
  const key = Buffer.from(
    hkdfSync('sha256', Buffer.from(secret, 'base64url'), 'openmind move', 'root key', 32),
  );
  const nonce = Buffer.alloc(12, 3);
  const cipher = createCipheriv('chacha20-poly1305', key, nonce, { authTagLength: 16 });
  cipher.setAAD(Buffer.from(`openmind-move-1\n${origin}`, 'utf8'), { plaintextLength: 32 });
  const hidden = Buffer.concat([cipher.update(Buffer.from(root, 'base64url')), cipher.final()]);
  return Buffer.concat([nonce, hidden, cipher.getAuthTag()]).toString('base64url');
}

function fakeFor(release: BuiltRelease, withOld = true): FakeCloudflare {
  const fake = createFakeWorld();
  fake.registerRelease(release.manifest.version, {
    schema_version: release.manifest.schema_version,
    readable_from: release.manifest.schema_version,
  });
  fake.setFile('release.tar.gz', release.archive);
  fake.setFile('trust.txt', release.public_key);
  if (withOld) {
    fake.setOldMove({ origin: OLD, secret: SECRET, root: ROOT, sealed: sealRoot() });
  }
  return fake;
}

function args(extra: readonly string[] = []): readonly string[] {
  return [
    'move-in',
    '--near',
    'enam',
    '--release',
    'release.tar.gz',
    '--trust',
    'trust.txt',
    ...extra,
  ];
}

function said(fake: FakeCloudflare): string {
  return fake.lines.join('\n');
}

function doorKeyPuts(fake: FakeCloudflare): number {
  return fake.wranglerCalls.filter(
    (call) =>
      call.args[0] === 'r2' &&
      call.args[1] === 'object' &&
      call.args[2] === 'put' &&
      (call.args[3] ?? '').includes('/upkeep/door/'),
  ).length;
}

function advancingAtRead(fake: FakeCloudflare, line: number, ms: number): World {
  let reads = 0;
  return {
    ...fake,
    read_line: async () => {
      reads += 1;
      if (reads === line) {
        fake.advance(ms);
      }
      return await fake.read_line();
    },
  };
}

function advancingAtWait(fake: FakeCloudflare, line: number, ms: number): World {
  let waits = 0;
  return {
    ...fake,
    wait: async (asked) => {
      waits += 1;
      if (waits === line) {
        fake.advance(ms);
      }
      await fake.wait(asked);
    },
  };
}

function rootSets(fake: FakeCloudflare): readonly string[] {
  const values: string[] = [];
  for (const event of fake.events) {
    if (event.kind !== 'wrangler' || event.args[0] !== 'secret' || event.args[1] !== 'bulk') {
      continue;
    }
    const parsed = event.stdin === null ? undefined : parseJson(event.stdin);
    if (isFields(parsed)) {
      const value = parsed['ROOT_SECRET'];
      if (typeof value === 'string') {
        values.push(value);
      }
    }
  }
  return values;
}

function beginBodies(fake: FakeCloudflare): readonly Fields[] {
  const found: Fields[] = [];
  for (const call of fake.askCalls) {
    if (!call.address.endsWith('/api/upkeep/move/begin') || call.body === null) {
      continue;
    }
    const parsed = parseJson(call.body);
    if (isFields(parsed)) {
      found.push(parsed);
    }
  }
  return found;
}

function claimOf(fake: FakeCloudflare): string {
  const first = beginBodies(fake)[0];
  const claim = first?.['claim'];
  if (typeof claim !== 'string') {
    throw new Error('No claim was sent to begin.');
  }
  return claim;
}

function assertHygiene(fake: FakeCloudflare): void {
  const lines = said(fake);
  const argsAll = fake.wranglerCalls.flatMap((call) => [...call.args]);
  const stdins = fake.wranglerCalls.map((call) => call.stdin ?? '');
  const asks = fake.askCalls.map((call) => call.body ?? '');
  expect(lines).not.toContain(TICKET);
  expect([...argsAll, ...stdins, ...asks].filter((text) => text.includes(TICKET))).toEqual([]);
  const claim = claimOf(fake);
  expect(lines).not.toContain(claim);
  expect([...argsAll, ...stdins].filter((text) => text.includes(claim))).toEqual([]);
  expect(asks.filter((text) => text.includes(claim))).toHaveLength(1);
  const roots = rootSets(fake);
  expect(roots.length).toBeGreaterThan(0);
  expect(roots.every((value) => value === ROOT)).toBe(true);
  const rootLines = fake.lines.filter((line) => line.includes(ROOT));
  expect(rootLines.length).toBeGreaterThan(0);
  expect(rootLines.every((line) => line === `Root secret: ${ROOT}`)).toBe(true);
  expect([...argsAll, ...asks].filter((text) => text.includes(ROOT))).toEqual([]);
  for (const call of fake.wranglerCalls) {
    if (call.stdin?.includes(ROOT) !== true) {
      continue;
    }
    expect(call.args[0]).toBe('secret');
    expect(call.args[1]).toBe('bulk');
    const parsed = parseJson(call.stdin);
    expect(isFields(parsed) ? parsed['ROOT_SECRET'] : undefined).toBe(ROOT);
  }
  expect(fake.secretNames('openmind')).not.toContain('SETUP_CODE');
  expect(stdins.some((text) => text.includes('SETUP_CODE'))).toBe(false);
}

function problemAnswer(code: string, reason?: string, status = 422) {
  const params = reason === undefined ? {} : { reason };
  return {
    status,
    body: JSON.stringify({ code, status, params, reference: 'ref_test_made_up' }),
  };
}

function simpleFake(withOld = true): FakeCloudflare {
  return fakeFor(makeRelease({ version: '1.2.3', schema_version: 4 }), withOld);
}

function installedFake(
  state?: 'ready' | 'rehearsing' | 'rehearsed' | 'going' | 'copying' | 'arrived',
): FakeCloudflare {
  const fake = simpleFake();
  fake.addInstance('openmind', { release: '1.2.3', secrets: { ROOT_SECRET: ROOT } });
  if (state !== undefined) {
    fake.setMoveState('openmind', state);
  }
  return fake;
}

describe('move-in', () => {
  it('moves the studio with an email address and a code, and shows the report', async () => {
    const fake = simpleFake();
    fake.setMoveReport({
      tables: [
        { table: 'people', rows: 118, sha256: 'a'.repeat(64) },
        { table: 'bookings', rows: 42, sha256: 'b'.repeat(64) },
      ],
      files: 7,
      bytes: 1234,
      backup_seconds: 95,
      trial_seconds: 130,
      settings_not_travelling: ['EMAIL_FROM', 'CLOUDFLARE_ACCOUNT_ID'],
      passkey_only_people: 2,
    });
    fake.type(TICKET, 'hello@example.com', 'move', CODE);
    expect(await run(args(), fake)).toBe(0);
    const text = said(fake);
    expect(text).toContain(
      'The rehearsal compared 2 tables with 160 rows in all, 7 files and 1.2 KB.',
    );
    expect(text).toContain('stand still for about 4 minutes');
    expect(text).toContain('EMAIL_FROM, CLOUDFLARE_ACCOUNT_ID');
    expect(text).toContain('2 people can sign in only with a passkey');
    expect(text).toContain('Sign-in with Google and others');
    expect(text).toContain(`The studio is now at ${NEW}`);
    expect(text).toContain('Everyone signs in again');
    expect(text).toContain('The old address passes visitors on');
    expect(text).toContain('Keep the old instance for 90 days');
    expect(fake.isSetUp('openmind')).toBe(true);
    expect(fake.moveState('openmind')).toBeNull();
    expect(fake.moveBeginCount()).toBe(1);
    expect(fake.moveTakeCount()).toBe(1);
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toBe(ROOT);
    expect(doorKeyPuts(fake)).toBe(1);
    expect(fake.objects()).toEqual([]);
    assertHygiene(fake);
  });

  it('moves without email and asks for no code', async () => {
    const fake = simpleFake();
    fake.type(TICKET, '', 'move');
    expect(await run(args(), fake)).toBe(0);
    const text = said(fake);
    expect(text).toContain('leave the line empty');
    expect(text).not.toContain('Type the code from the test email');
    expect(text).toContain('1 person can sign in only with a passkey');
    expect(text).not.toContain('1 people');
    expect(fake.isSetUp('openmind')).toBe(true);
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toBe(ROOT);
    assertHygiene(fake);
  });

  it('keeps the ticket, the claim and the root secret where they belong', async () => {
    const fake = simpleFake();
    fake.setMoveReport({ bytes: 1_258_291, passkey_only_people: 0 });
    fake.type(TICKET, 'hello@example.com', 'move', CODE);
    expect(await run(args(), fake)).toBe(0);
    const claim = claimOf(fake);
    expect(claim).toHaveLength(43);
    expect(said(fake)).toContain('1.2 MB');
    expect(said(fake)).not.toContain('passkey');
    assertHygiene(fake);
  });

  it('renews the door key when a person reads the email for 65 minutes', async () => {
    const fake = simpleFake();
    fake.type(TICKET, 'hello@example.com', 'move', CODE);
    const world = advancingAtRead(fake, 3, 65 * 60 * 1000);
    expect(await run(args(), world)).toBe(0);
    expect(fake.isSetUp('openmind')).toBe(true);
    expect(doorKeyPuts(fake)).toBe(2);
    expect(fake.objects()).toEqual([]);
  });

  it('renews the door key when the rehearsal lasts 65 minutes', async () => {
    const fake = simpleFake();
    fake.type(TICKET, '', 'move');
    const world = advancingAtWait(fake, 1, 65 * 60 * 1000);
    expect(await run(args(), world)).toBe(0);
    expect(fake.isSetUp('openmind')).toBe(true);
    expect(doorKeyPuts(fake)).toBe(2);
    expect(fake.objects()).toEqual([]);
  });

  it('goes on after a cut at each outside call and ends with the studio moved', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const baseline = fakeFor(release);
    baseline.type(TICKET, 'hello@example.com', 'move', CODE);
    expect(await run(args(), baseline)).toBe(0);
    const total = baseline.externalCalls();
    expect(total).toBeGreaterThan(20);
    for (let cut = 0; cut <= total; cut += 1) {
      const fake = fakeFor(release);
      fake.type(TICKET, 'hello@example.com', 'move', CODE);
      fake.cutOffAfter(cut);
      const first = await run(args(), fake);
      if (cut < total) {
        expect(first, `cut ${cut}`).toBe(1);
      }
      const wasDone = fake.isSetUp('openmind') && fake.moveState('openmind') === null;
      fake.cutOffAfter(null);
      fake.clearTyped();
      const move = fake.moveState('openmind');
      if (move === null && !wasDone) {
        fake.type(TICKET, 'hello@example.com', 'move', CODE);
      } else if (move === 'ready') {
        fake.type('hello@example.com', 'move', CODE);
      } else if (move === 'rehearsing' || move === 'rehearsed') {
        fake.type('move', CODE);
      }
      const again = await run(args(), fake);
      expect(again, `again ${cut}`).toBe(wasDone ? 1 : 0);
      expect(fake.isSetUp('openmind'), `moved ${cut}`).toBe(true);
      expect(fake.moveBeginCount(), `begin ${cut}`).toBe(1);
      expect(fake.secretValue('openmind', 'ROOT_SECRET'), `root ${cut}`).toBe(ROOT);
      expect(
        rootSets(fake).every((value) => value === ROOT),
        `sets ${cut}`,
      ).toBe(true);
    }
  });

  it('recovers when the answers to take, begin, rehearse or go are lost', async () => {
    for (const [what, typed] of [
      ['begin', [TICKET, 'hello@example.com', 'move', CODE]],
      ['rehearse', [TICKET, 'hello@example.com', 'hello@example.com', 'move', CODE]],
      ['go', [TICKET, 'hello@example.com', 'move', CODE]],
    ] as const) {
      const fake = simpleFake();
      fake.silenceNextMove(what);
      fake.type(...typed);
      expect(await run(args(), fake), what).toBe(0);
      expect(fake.isSetUp('openmind'), what).toBe(true);
      expect(fake.moveBeginCount(), what).toBe(1);
    }
    const lostTake = simpleFake();
    lostTake.silenceNextMove('take');
    lostTake.type(TICKET);
    expect(await run(args(), lostTake)).toBe(1);
    expect(said(lostTake)).toContain('same command again with the same ticket');
    lostTake.clearTyped();
    lostTake.type(TICKET, 'hello@example.com', 'move', CODE);
    expect(await run(args(), lostTake)).toBe(0);
    expect(lostTake.isSetUp('openmind')).toBe(true);
    expect(lostTake.moveTakeCount()).toBe(2);
    expect(lostTake.moveBeginCount()).toBe(1);
  });
});

describe('move-in refusals and faults', () => {
  it.each([
    ['not_found', problemAnswer('not_found', undefined, 404), 'no such ticket'],
    ['taken', problemAnswer('wrong_moment', 'taken'), 'already used'],
    ['wrong_place', problemAnswer('wrong_moment', 'wrong_place'), 'another address'],
    ['over', problemAnswer('wrong_moment', 'over'), 'too old'],
    ['moved', problemAnswer('wrong_moment', 'moved'), 'moved already'],
    ['other', problemAnswer('weird_code'), 'weird_code'],
  ])('stops with what to do when take is refused: %s', async (_name, answer, text) => {
    const fake = simpleFake();
    fake.setHttp(`${OLD}/api/move/take`, answer);
    fake.type(TICKET);
    expect(await run(args(), fake)).toBe(1);
    expect(said(fake)).toContain(text);
    expect(fake.moveBeginCount()).toBe(0);
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toBeUndefined();
  });

  it('asks three times for a ticket of a wrong form, and refuses its own address', async () => {
    const fake = simpleFake();
    fake.type('bad ticket one', 'bad ticket two', 'bad ticket three');
    expect(await run(args(), fake)).toBe(1);
    expect(said(fake)).toContain('That is not a move ticket');
    expect(said(fake)).not.toContain('bad ticket one');
    expect(fake.askCalls.filter((call) => call.address.includes('/api/move/take'))).toEqual([]);
    const own = simpleFake();
    own.type(`openmind-move-1.${SECRET}.${NEW}`);
    expect(await run(args(), own)).toBe(1);
    expect(said(own)).toContain('this instance itself');
    expect(own.askCalls.filter((call) => call.address.includes('/api/move/take'))).toEqual([]);
  });

  it('stops for a studio that is already here, the old side, or backups in the bucket', async () => {
    const studio = simpleFake();
    studio.addInstance('openmind', {
      release: '1.2.3',
      secrets: { ROOT_SECRET: ROOT },
      is_set_up: true,
    });
    expect(await run(args(), studio)).toBe(1);
    expect(said(studio)).toContain('move is finished');
    const oldSide = simpleFake();
    oldSide.addInstance('openmind', {
      release: '1.2.3',
      secrets: { ROOT_SECRET: ROOT },
      is_set_up: true,
      moving: { side: 'old', state: 'taken', other: OLD, may_be_deleted: false },
    });
    expect(await run(args(), oldSide)).toBe(1);
    expect(said(oldSide)).toContain('old side of a move');
    const backups = simpleFake();
    backups.addInstance('openmind', { release: '1.2.3' });
    const item = { backup_id: 'bak_1', made_at: '2026-12-20T08:00:00Z', can: 'not_open' };
    backups.setHttp(`${NEW}/api/upkeep/backups`, {
      status: 200,
      body: JSON.stringify({ items: [item] }),
    });
    expect(await run(args(), backups)).toBe(1);
    expect(said(backups)).toContain('holds backups of an earlier Openmind');
    expect(said(backups)).toContain('--name');
  });

  it('stops with the fault sentence for needs_newer_release, tables_differ, and stop_ended', async () => {
    const newer = simpleFake();
    newer.setRehearsalFault('needs_newer_release');
    newer.type(TICKET, '');
    expect(await run(args(), newer)).toBe(1);
    expect(said(newer)).toContain('seen more migrations than this release knows');
    expect(said(newer)).toContain('npx openmind-host upgrade');

    const tables = simpleFake();
    tables.setRehearsalFault('tables_differ');
    tables.type(TICKET, 'hello@example.com', 'hello@example.com', 'move', CODE);
    expect(await run(args(), tables)).toBe(0);
    expect(said(tables)).toContain('tables did not come back the same');
    expect(said(tables).split('tables did not come back the same')).toHaveLength(2);
    expect(tables.isSetUp('openmind')).toBe(true);

    const stopped = simpleFake();
    stopped.setGoingFault('stop_ended');
    stopped.type(TICKET, 'hello@example.com', 'move', CODE, '');
    expect(await run(args(), stopped)).toBe(0);
    expect(said(stopped)).toContain('stop of the old instance has already ended');
    expect(said(stopped)).toContain('old studio goes on working as before');
    expect(stopped.isSetUp('openmind')).toBe(false);
  });

  it('stops after 15 minutes of silence, and the move goes on', async () => {
    const fake = installedFake('ready');
    for (let at = 0; at < 500; at += 1) {
      fake.silenceNextMove('standing');
    }
    expect(await run(args(), fake)).toBe(1);
    expect(said(fake)).toContain(
      'The instance does not answer. Run npx openmind-host move-in again to look at where it stands. The move itself goes on without this command.',
    );
    expect(fake.moveState('openmind')).toBe('ready');
  });

  it('asks again for a wrong code, and a new rehearsal when the codes are over', async () => {
    const wrong = simpleFake();
    wrong.type(TICKET, 'hello@example.com', 'move', '000000', CODE);
    expect(await run(args(), wrong)).toBe(0);
    expect(said(wrong)).toContain('That code is not right');
    expect(wrong.isSetUp('openmind')).toBe(true);

    const over = simpleFake();
    const wrongs = ['000000', '000000', '000000', '000000', '000000', '000000'];
    over.type(TICKET, 'hello@example.com', 'move', ...wrongs, 'hello@example.com', 'move', CODE);
    expect(await run(args(), over)).toBe(0);
    expect(said(over)).toContain('The code has run out');
    expect(said(over)).toContain('new rehearsal');
    expect(over.isSetUp('openmind')).toBe(true);
  });
});

describe('move-in call-off and forget', () => {
  it.each(['rehearsing', 'going', 'copying', 'arrived'] as const)(
    'calls off a move in state %s and the old studio goes on',
    async (state) => {
      const fake = installedFake(state);
      expect(await run(['move-in', '--call-off'], fake)).toBe(0);
      expect(said(fake)).toContain('called off');
      expect(said(fake)).toContain('old studio goes on');
    },
  );

  it('says nothing runs for ready, and too late after giving over', async () => {
    const ready = installedFake('ready');
    expect(await run(['move-in', '--call-off'], ready)).toBe(0);
    expect(said(ready)).toContain('nothing to call off');
    expect(said(ready)).toContain('old studio goes on');
    const late = installedFake('arrived');
    late.setOldMoved(true);
    expect(await run(['move-in', '--call-off'], late)).toBe(1);
    expect(said(late)).toContain('too late');
    expect(said(late)).toContain('finishes by itself');
    const none = installedFake();
    expect(await run(['move-in', '--call-off'], none)).toBe(0);
    expect(said(none)).toContain('no move here');
  });

  it('forgets a move that is not under way, and refuses while it is', async () => {
    for (const state of ['ready', 'rehearsed'] as const) {
      const fake = installedFake(state);
      expect(await run(['move-in', '--forget'], fake), state).toBe(0);
      expect(said(fake)).toContain('forgotten');
      expect(fake.moveState('openmind')).toBeNull();
    }
    for (const state of ['rehearsing', 'going', 'copying', 'arrived'] as const) {
      const fake = installedFake(state);
      expect(await run(['move-in', '--forget'], fake), state).toBe(1);
      expect(said(fake)).toContain('--call-off');
    }
    const none = installedFake();
    expect(await run(['move-in', '--forget'], none)).toBe(0);
    expect(said(none)).toContain('no move here');
  });

  it('says when the old instance has not heard that the move was called off', async () => {
    const fake = installedFake('rehearsed');
    fake.setHttp(`${NEW}/api/upkeep/move/forget`, problemAnswer('wrong_moment', 'let_go_owed'));
    expect(await run(['move-in', '--forget'], fake)).toBe(1);
    expect(said(fake)).toContain('not heard yet');
    expect(said(fake)).toContain('at the latest after the hour');
  });

  it('accepts a new ticket after a move was forgotten', async () => {
    const fake = installedFake('ready');
    expect(await run(['move-in', '--forget'], fake)).toBe(0);
    fake.setOldMove({ origin: OLD, secret: SECRET, root: ROOT, sealed: sealRoot() });
    fake.clearTyped();
    fake.type(TICKET, '', 'move');
    expect(await run(args(), fake)).toBe(0);
    expect(fake.isSetUp('openmind')).toBe(true);
  });

  it('refuses call-off or forget together or with install options', async () => {
    const cases: readonly (readonly string[])[] = [
      ['move-in', '--call-off', '--forget'],
      ['move-in', '--call-off', '--domain', 'book.example.com'],
      ['move-in', '--call-off', '--release', 'release.tar.gz'],
      ['move-in', '--forget', '--trust', 'trust.txt'],
    ];
    for (const one of cases) {
      const fake = createFakeWorld();
      expect(await run(one, fake), one.join(' ')).toBe(2);
      expect(fake.wranglerCalls, one.join(' ')).toEqual([]);
    }
  });
});
