import { describe, expect, it } from 'vitest';
import { run } from '../main.ts';
import { createFakeWorld, type FakeCloudflare } from '../testing.ts';
import { momentOf } from './ledger.ts';

const DOOR = 'https://openmind.made-up.workers.dev/api/upkeep';
const ID = 'bak_00000000010000000000000000';
const AT = '2027-01-05T14:30:00.000Z';
const REBUILD = `${DOOR}/ledger/rebuild`;
const DONE = {
  outcome: 'rebuilt',
  backup_id: ID,
  shows_at: '2027-01-05T14:29:58Z',
  begins_anew_at: null,
  erased_since: 0,
  has_doubles: false,
  is_passed_over: false,
};

const json = (body: unknown, status = 200) => ({
  status,
  body: JSON.stringify(body),
});

function instance(): FakeCloudflare {
  const fake = createFakeWorld();
  fake.registerRelease('1.2.0', { schema_version: 1, readable_from: 1 });
  fake.addInstance('openmind', {
    release: '1.2.0',
    secrets: {
      ROOT_SECRET: 'r'.repeat(43),
      SETUP_CODE: 'long-enough-code-for-tests',
    },
    is_set_up: true,
  });
  fake.setHttp(
    `${DOOR}/restore?backup=${ID}`,
    json({
      backup: {
        backup_id: ID,
        made_at: '2027-01-05T14:29:58Z',
        can: 'restore',
      },
      tables: [{ table: 'people', rows_then: 118, rows_now: 2 }],
    }),
  );
  fake.setHttp(REBUILD, json(DONE));
  fake.setHttp(`${REBUILD}?at=${encodeURIComponent(AT)}`, json(DONE));
  return fake;
}

const said = (fake: FakeCloudflare) => fake.lines.join('\n');
const posts = (fake: FakeCloudflare) =>
  fake.askCalls.filter((call) => call.method === 'POST').map((call) => call.address);

describe('rebuild', () => {
  it('makes a backup of the newest state or of a moment, shows it and restores nothing', async () => {
    const fake = instance();
    expect(await run(['rebuild'], fake)).toBe(0);
    expect(said(fake)).toContain('The last change in it is from 2027-01-05T14:29:58Z');
    expect(said(fake)).toContain('people: 2 now, 118 in the backup');
    expect(said(fake)).toContain(`npx openmind-host restore --backup ${ID} --yes`);
    expect(said(fake)).not.toContain('deleted after that');
    expect(await run(['rebuild', '--at', '2027-01-05 14:30Z'], fake)).toBe(0);
    expect(posts(fake)).toEqual([REBUILD, `${REBUILD}?at=${encodeURIComponent(AT)}`]);
    expect(fake.objects()).toEqual([]);
  });

  it('says what is not in it, and what is odd', async () => {
    const fake = instance();
    const odd = {
      begins_anew_at: '2027-01-04T00:00:00Z',
      erased_since: 2,
      has_doubles: true,
      is_passed_over: true,
    };
    fake.setHttp(REBUILD, json({ ...DONE, ...odd }));
    expect(await run(['rebuild'], fake)).toBe(0);
    const parts = ['began anew at 2027-01-04', '2 clients were deleted', 'a second file'];
    for (const part of [...parts, 'does not open with the root secret']) {
      expect(said(fake)).toContain(part);
    }
  });

  it.each([
    ['running', 'Wait some minutes'],
    ['no_ledger', 'no copy with another company'],
    ['no_copy', 'Choose a later moment'],
    ['needs_newer_release', 'upgrade first'],
    ['something_new', 'The instance refused: something_new'],
  ])('says why it was refused: %s', async (why, text) => {
    const fake = instance();
    fake.setHttp(REBUILD, json({ outcome: 'refused', why, file: null, good_until: null }));
    expect(await run(['rebuild'], fake)).toBe(1);
    expect(said(fake)).toContain(text);
    expect(said(fake)).toContain('Nothing was changed.');
  });

  it('names the file that is missing and the time until which all is there', async () => {
    const fake = instance();
    const torn = {
      why: 'torn',
      file: 'gen_1/changes/000000000007',
      good_until: AT,
    };
    fake.setHttp(REBUILD, json({ outcome: 'refused', ...torn }));
    expect(await run(['rebuild'], fake)).toBe(1);
    expect(said(fake)).toContain('gen_1/changes/000000000007');
    expect(said(fake)).toContain(`try --at ${AT}`);
  });

  it('takes only a whole time, and an answer that it knows', async () => {
    const fake = instance();
    expect(await run(['rebuild', '--at', 'yesterday'], fake)).toBe(1);
    expect(said(fake)).toContain('such as "2027-01-05 14:30"');
    expect(posts(fake)).toEqual([]);
    for (const odd of [7, { outcome: 'rebuilt' }, { ...DONE, outcome: 'new' }]) {
      fake.setHttp(REBUILD, json(odd));
      expect(await run(['rebuild'], fake)).toBe(1);
    }
    fake.setHttp(REBUILD, json({}, 404));
    expect(await run(['rebuild'], fake)).toBe(1);
    expect(said(fake)).toContain('cannot do this yet');
  });

  it('reads a time without a zone by the clock of this computer', () => {
    const here = new Date(2027, 0, 5, 14, 30).toISOString();
    expect(momentOf('2027-01-05 14:30')).toBe(here);
    expect(momentOf('2027-01-05T14:30:00')).toBe(here);
    expect(momentOf('2027-01-05T14:30:00+02:00')).toBe('2027-01-05T12:30:00.000Z');
    expect(momentOf('2027-13-45 14:30')).toBeNull();
    expect(momentOf('2027-02-31 14:30')).toBeNull();
    // As the instance says it.
    expect(momentOf('2027-01-05T14:29:58.123456Z')).toBe('2027-01-05T14:29:58.123Z');
  });
});

describe('ledger-anew', () => {
  it('explains itself first, and begins with --yes', async () => {
    const fake = instance();
    fake.setHttp(`${DOOR}/ledger/anew`, json({ has_begun: true }));
    expect(await run(['ledger-anew'], fake)).toBe(0);
    expect(said(fake)).toContain('Nothing was changed yet.');
    expect(posts(fake)).toEqual([]);
    expect(await run(['ledger-anew', '--yes'], fake)).toBe(0);
    expect(posts(fake)).toEqual([`${DOOR}/ledger/anew`]);
    fake.setHttp(`${DOOR}/ledger/anew`, json({ has_begun: false }));
    expect(await run(['ledger-anew', '--yes'], fake)).toBe(1);
    expect(said(fake)).toContain('has no copy with another company');
  });
});
