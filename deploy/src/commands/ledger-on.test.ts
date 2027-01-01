import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { run } from '../main.ts';
import { createFakeWorld, type FakeCloudflare } from '../testing.ts';

const DOOR = 'https://openmind.made-up.workers.dev/api/upkeep';
const ROOT = 'r'.repeat(43);
const KEY_ID = 'AKIAMADEUPMADEUP0001';
const KEY = 'made/up+secret'.repeat(3);
const CSV = `\uFEFFAccess key ID,Secret access key\r\n${KEY_ID},${KEY}\r\n`;
const ON = ['ledger-on', '--bucket', 'copy-1', '--region', 'us-east-1', '--key-file', 'key.csv'];
const to = (bucket: string) => ON.with(2, bucket);
const RULES = [
  'takes_files',
  'each_name_once',
  'only_locked',
  'no_longer_lock',
  'marked_stays',
  'nothing_removed',
  'marked_goes_later',
];

const json = (body: unknown) => ({ status: 200, body: JSON.stringify(body) });
const holds = (not: Readonly<Record<string, string>> = {}) =>
  json({ rules: RULES.map((rule) => ({ rule, holds: not[rule] ?? 'yes' })) });

function instance(csv = CSV, root = ROOT, is_set_up = true): FakeCloudflare {
  const fake = createFakeWorld();
  fake.registerRelease('1.2.0', { schema_version: 1, readable_from: 1 });
  const secrets = { ROOT_SECRET: root, SETUP_CODE: 'long-enough-code-for-tests' };
  fake.addInstance('openmind', { release: '1.2.0', secrets, is_set_up });
  fake.setFile('key.csv', csv);
  fake.setHttp(`${DOOR}/ledger/try`, holds());
  fake.setHttp(`${DOOR}/ledger/anew`, json({ has_begun: true }));
  return fake;
}

const said = (fake: FakeCloudflare) => fake.lines.join('\n');
const put = (fake: FakeCloudflare) =>
  fake.wranglerCalls.filter(({ args }) => args[0] === 'secret' && args[1] === 'bulk');
const began = (fake: FakeCloudflare) =>
  fake.askCalls.filter(({ address }) => address.endsWith('/ledger/anew')).length;

describe('ledger-on', () => {
  it('compares the sheet, gives the Worker the settings and tries each rule', async () => {
    const fake = instance();
    fake.type(ROOT);
    expect(await run(ON, fake)).toBe(0);
    const settings = {
      LEDGER_BUCKET: 'copy-1',
      LEDGER_REGION: 'us-east-1',
      LEDGER_KEY_ID: KEY_ID,
      LEDGER_KEY: KEY,
    };
    expect(put(fake).map(({ stdin }) => stdin)).toEqual([JSON.stringify(settings)]);
    expect(said(fake)).toContain('All rules hold');
    expect(said(fake)).toContain('Delete the file key.csv');
    expect(said(fake)).not.toContain(KEY);
    expect(said(fake)).not.toContain(ROOT);
    expect(began(fake)).toBe(0);
    expect(said(fake)).toContain('From now on each change is copied there');
    // A new key for the same bucket goes on where it was. Another bucket has nothing of it.
    fake.type(ROOT);
    expect(await run(ON, fake)).toBe(0);
    expect(began(fake)).toBe(0);
    fake.type(ROOT);
    expect(await run(to('copy-2'), fake)).toBe(0);
    expect(began(fake)).toBe(1);
  });

  it('begins anew also when a wrong name came between two buckets', async () => {
    const fake = instance();
    fake.type(ROOT, ROOT, ROOT);
    expect(await run(ON, fake)).toBe(0);
    expect(await run(to('Copy 2'), fake)).toBe(1);
    expect(said(fake)).toContain('they can’t be right');
    expect(await run(to('copy-2'), fake)).toBe(0);
    expect(began(fake)).toBe(1);
  });

  it('says what is left to do when it could not begin anew with another bucket', async () => {
    const fake = instance();
    fake.type(ROOT, ROOT, ROOT);
    fake.setHttp(`${DOOR}/ledger/anew`, null);
    expect(await run(ON, fake)).toBe(0);
    expect(said(fake)).not.toContain('ledger-anew');
    expect(await run(to('copy-2'), fake)).toBe(1);
    expect(said(fake)).toContain('ledger-anew --yes');
  });

  it('can be run again before a new installation has its data back', async () => {
    const fake = instance(CSV, ROOT, false);
    fake.type(ROOT, ROOT);
    expect(await run(ON, fake)).toBe(0);
    expect(await run(to('copy-2'), fake)).toBe(0);
    expect(began(fake)).toBe(0);
    expect(said(fake)).toContain('run npx openmind-host rebuild now');
    expect(said(fake)).not.toContain('From now on');
  });

  it('is not turned on with another sheet, before there is one, or without a whole key', async () => {
    const other = instance();
    other.type('s'.repeat(43));
    expect(await run(ON, other)).toBe(1);
    expect(said(other)).toContain('not the root secret of this instance');
    const early = instance(CSV, '');
    expect(await run(ON, early)).toBe(1);
    expect(said(early)).toContain('has no root secret yet');
    const broken = instance('Access key ID,Secret access key');
    expect(await run(ON, broken)).toBe(1);
    expect(said(broken)).toContain('holds no access key');
    const half = instance();
    expect(await run(ON.slice(0, 5), half)).toBe(1);
    expect(said(half)).toContain('together');
    for (const fake of [other, early, broken, half]) {
      expect(put(fake)).toEqual([]);
    }
  });

  it('only tries the rules without options, and names each that does not hold', async () => {
    const fake = instance();
    fake.setHttp(
      `${DOOR}/ledger/try`,
      holds({ nothing_removed: 'no', marked_goes_later: 'unknown' }),
    );
    expect(await run(['ledger-on'], fake)).toBe(1);
    expect(put(fake)).toEqual([]);
    expect(said(fake)).toContain('WRONG The key of Openmind can remove files for good');
    expect(said(fake)).toContain('gave no answer that tells this: What is marked goes');
    expect(said(fake)).toContain('don’t count on this copy');
    fake.setHttp(`${DOOR}/ledger/try`, json({ rules: [] }));
    expect(await run(['ledger-on'], fake)).toBe(1);
    expect(said(fake)).toContain('has no copy with another company yet');
  });

  it('gives a new key some time before it says that it does not work', async () => {
    const fake = instance();
    fake.setHttp(
      `${DOOR}/ledger/try`,
      json({ rules: [{ rule: 'takes_files', holds: 'unknown' }] }),
    );
    expect(await run(['ledger-on'], fake)).toBe(1);
    const tries = fake.askCalls.filter(({ address }) => address.endsWith('/ledger/try'));
    expect(tries).toHaveLength(4);
  });
});

describe('the template for Amazon', () => {
  const text = readFileSync(new URL('../../storage/amazon.yaml', import.meta.url), 'utf8');

  /** Without what is only for people. */
  const between = (from: string, until: string) =>
    text
      .slice(text.indexOf(from), text.indexOf(until))
      .replaceAll(/^ *#.*\n/gmu, '')
      .replaceAll('"', "'")
      .replaceAll(/\s+/gu, ' ');

  it('lets our key add and mark, and remove nothing', () => {
    expect(between('  Sender:', '  Messages:')).toBe(
      " Sender: Type: AWS::IAM::User Properties: Policies: - PolicyName: adds-and-never-deletes PolicyDocument: Version: '2012-10-17' Statement: - Effect: Allow Action: - s3:PutObject - s3:PutObjectRetention - s3:GetObject - s3:GetObjectVersion - s3:DeleteObject Resource: !Sub '${Bucket.Arn}/*' - Effect: Allow Action: [s3:ListBucket, s3:ListBucketVersions, s3:GetLifecycleConfiguration] Resource: !GetAtt Bucket.Arn ",
    );
  });

  it('has each rule that ledger-on tries', () => {
    const files = "Resource: !Sub '${Bucket.Arn}/*'";
    const no = "Effect: Deny Principal: '*'";
    const rules = between('  Rules:\n    Type: AWS::S3::BucketPolicy', '  Sender:');
    for (const rule of [
      `EachNameOnlyOnce ${no} Action: s3:PutObject ${files} Condition: { 'Null': { 's3:if-none-match': 'true' } }`,
      `NothingWithoutALock ${no} Action: s3:PutObject ${files} Condition: { StringNotEquals: { 's3:object-lock-mode': COMPLIANCE } }`,
      `NoLockForLonger ${no} Action: [s3:PutObject, s3:PutObjectRetention] ${files} Condition: { NumericGreaterThan: { 's3:object-lock-remaining-retention-days': '91' } }`,
    ]) {
      expect(rules).toContain(rule);
    }
    expect(rules).not.toContain('Allow');
    expect(between('  CopyMarked:', '  ManyMarked:')).toContain(
      'deletion-type: [Delete Marker Created]',
    );
  });

  it('keeps the bucket when someone deletes the rest', () => {
    const bucket = text.slice(text.indexOf('  Bucket:\n'), text.indexOf('  Sender:'));
    expect(bucket.match(/DeletionPolicy: Retain/gu)).toHaveLength(2);
    expect(bucket).toContain('ObjectLockEnabled: true');
    expect(bucket).toContain('NoncurrentDays: 90');
  });
});
