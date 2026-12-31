import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseJson } from '../../deploy/src/json.ts';
import {
  createSeed,
  isReference,
  opEnvironment,
  readSeedItem,
  type Op,
  type Said,
} from './onepassword.ts';
import { readSeed } from './seed.ts';

const VAULT_NAME = 'made-up-vault';
const TITLE = 'made-up-title';
const VAULT_ID = 'zyxwvutsrqponmlkjihgfedcba';
const ITEM_ID = 'abcdefghijklmnopqrstuvwxyz';
const REFERENCE = `op://${VAULT_ID}/${ITEM_ID}/seed`;
const SEED = new Uint8Array(32).fill(5);
const SEED_TEXT = Buffer.from(SEED).toString('base64url');

interface Call {
  readonly args: readonly string[];
  readonly input: string;
}

function recording(answer: Said): { readonly calls: Call[]; readonly op: Op } {
  const calls: Call[] = [];
  const op: Op = (args, input) => {
    calls.push({ args, input });
    return answer;
  };
  return { calls, op };
}

function failure(run: () => unknown): string {
  try {
    run();
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
  throw new Error('The call should have failed.');
}

describe('isReference', () => {
  it('knows the references 1Password uses', () => {
    expect(isReference(REFERENCE)).toBe(true);
    expect(isReference('made-up-seed-file')).toBe(false);
  });
});

describe('opEnvironment', () => {
  it('removes the variables that would send the key elsewhere and keeps OP_ACCOUNT', () => {
    const env = opEnvironment({
      OP_SERVICE_ACCOUNT_TOKEN: 'made-up-token',
      OP_CONNECT_HOST: 'https://made-up.invalid',
      OP_CONNECT_TOKEN: 'made-up-connect',
      OP_DEBUG: '1',
      OP_FORMAT: 'json',
      op_service_account_token: 'made-up-lower-case',
      OP_ACCOUNT: 'made-up-account',
      PATH: '/made-up/bin',
    });
    expect(env['OP_SERVICE_ACCOUNT_TOKEN']).toBeUndefined();
    expect(env['OP_CONNECT_HOST']).toBeUndefined();
    expect(env['OP_CONNECT_TOKEN']).toBeUndefined();
    expect(env['OP_DEBUG']).toBeUndefined();
    expect(env['OP_FORMAT']).toBeUndefined();
    expect(env['op_service_account_token']).toBeUndefined();
    expect(env['OP_ACCOUNT']).toBe('made-up-account');
    expect(env['PATH']).toBe('/made-up/bin');
  });
});

describe('createSeed', () => {
  it('puts the seed only in the item on standard input and returns its reference', () => {
    const saved = { id: ITEM_ID, vault: { id: VAULT_ID } };
    const { calls, op } = recording({
      status: 0,
      stdout: JSON.stringify({ ...saved, fields: [{ value: SEED_TEXT }] }),
      stderr: '',
    });
    expect(createSeed(`op://${VAULT_NAME}/${TITLE}`, SEED, op)).toBe(REFERENCE);
    expect(calls).toHaveLength(1);
    const call = calls[0];
    if (call === undefined) {
      throw new Error('The made-up op was not called.');
    }
    expect(call.args).toEqual([
      'item',
      'create',
      '-',
      `--vault=${VAULT_NAME}`,
      '--format=json',
      '--cache=false',
    ]);
    for (const arg of call.args) {
      expect(arg).not.toContain(SEED_TEXT);
    }
    expect(call.input).toContain(SEED_TEXT);
    expect(parseJson(call.input)).toEqual({
      title: TITLE,
      category: 'SECURE_NOTE',
      fields: [{ id: 'seed', type: 'CONCEALED', label: 'seed', value: SEED_TEXT }],
    });
  });

  it('refuses a target that is not op://vault/title without calling op', () => {
    for (const target of ['op://vault', 'op://vault/', 'op:///x', 'op://a/b/c', 'made-up/vault']) {
      let calls = 0;
      const op: Op = () => {
        calls += 1;
        return { status: 0, stdout: '', stderr: '' };
      };
      const message = failure(() => createSeed(target, SEED, op));
      expect(message).toContain('op://vault/title');
      expect(calls).toBe(0);
    }
  });

  it('hides the seed in stderr and never includes stdout when the item fails', () => {
    const { op } = recording({
      status: 1,
      stdout: `stdout holds ${SEED_TEXT}`,
      stderr: `  could not save ${SEED_TEXT}; it was ${SEED_TEXT}  \n`,
    });
    const message = failure(() => createSeed(`op://${VAULT_NAME}/${TITLE}`, SEED, op));
    expect(message).toContain('could not save [hidden]; it was [hidden]');
    expect(message).not.toContain(SEED_TEXT);
    expect(message).not.toContain('stdout holds');
  });

  it('says the item may exist when op was stopped', () => {
    const { op } = recording({ status: null, stdout: SEED_TEXT, stderr: '' });
    const message = failure(() => createSeed(`op://${VAULT_NAME}/${TITLE}`, SEED, op));
    expect(message).toContain('may have made the item');
    expect(message).toContain('delete it');
    expect(message).not.toContain(SEED_TEXT);
  });

  it('asks to look in 1Password when the answer cannot be read', () => {
    const answers = [
      'not json',
      JSON.stringify([ITEM_ID]),
      JSON.stringify({ vault: { id: VAULT_ID } }),
      JSON.stringify({ id: ITEM_ID }),
      JSON.stringify({ id: 'short', vault: { id: VAULT_ID } }),
      JSON.stringify({ id: ITEM_ID, vault: { id: 'UPPER' } }),
      JSON.stringify({ id: ITEM_ID, vault: VAULT_ID }),
      JSON.stringify({ id: `${ITEM_ID}x`, vault: { id: VAULT_ID } }),
      JSON.stringify({
        id: 'bad',
        vault: { id: VAULT_ID, note: 'SECRET-OUTPUT' },
        fields: [{ value: SEED_TEXT }],
      }),
    ];
    for (const stdout of answers) {
      const { op } = recording({ status: 0, stdout, stderr: '' });
      const message = failure(() => createSeed(`op://${VAULT_NAME}/${TITLE}`, SEED, op));
      expect(message).toContain('may have made the item');
      expect(message).toContain('delete it');
      expect(message).not.toContain(SEED_TEXT);
      expect(message).not.toContain('SECRET-OUTPUT');
    }
  });
});

describe('readSeedItem', () => {
  it('reads the seed with the reference as the last argument', () => {
    const { calls, op } = recording({ status: 0, stdout: SEED_TEXT, stderr: '' });
    expect(readSeedItem(REFERENCE, op)).toBe(SEED_TEXT);
    expect(calls).toEqual([
      { args: ['read', '--no-newline', '--cache=false', REFERENCE], input: '' },
    ]);
  });

  it('fails with the trimmed stderr from op', () => {
    const { op } = recording({ status: 1, stdout: SEED_TEXT, stderr: '  not signed in \n' });
    const message = failure(() => readSeedItem(REFERENCE, op));
    expect(message).toContain('not signed in');
    expect(message).not.toContain(SEED_TEXT);
  });

  it('says op was stopped before it answered', () => {
    const { op } = recording({ status: null, stdout: SEED_TEXT, stderr: '' });
    const message = failure(() => readSeedItem(REFERENCE, op));
    expect(message).toContain('stopped before it answered');
    expect(message).not.toContain(SEED_TEXT);
  });
});

describe('readSeed', () => {
  it('checks a seed from 1Password without showing the text', () => {
    const wrong = 'wrong-seed-text-that-is-not-base64url!!';
    const { op } = recording({ status: 0, stdout: wrong, stderr: '' });
    const message = failure(() => readSeed(REFERENCE, process.cwd(), op));
    expect(message).toBe('The signing seed must be 32 bytes in base64url.');
    expect(message).not.toContain(wrong);
  });

  it('trims a seed file and returns its bytes', () => {
    const dir = mkdtempSync(join(tmpdir(), 'openmind-seed-test-'));
    try {
      const file = join(dir, 'seed');
      writeFileSync(file, `  ${SEED_TEXT}\n`, { mode: 0o600 });
      expect([...readSeed(file, process.cwd())]).toEqual([...SEED]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('refuses a seed file inside the root', () => {
    const root = mkdtempSync(join(tmpdir(), 'openmind-seed-root-'));
    try {
      const file = join(root, 'seed');
      writeFileSync(file, SEED_TEXT, { mode: 0o600 });
      chmodSync(file, 0o600);
      expect(() => readSeed(file, root)).toThrow('must stay outside the repository');
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('refuses a seed file others can read', () => {
    if (process.platform === 'win32') {
      return;
    }
    const dir = mkdtempSync(join(tmpdir(), 'openmind-seed-open-'));
    try {
      const file = join(dir, 'seed');
      writeFileSync(file, SEED_TEXT);
      chmodSync(file, 0o644);
      expect(() => readSeed(file, process.cwd())).toThrow('Other people can read');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('refuses a seed file that does not exist', () => {
    const dir = mkdtempSync(join(tmpdir(), 'openmind-seed-missing-'));
    try {
      expect(() => readSeed(join(dir, 'missing'), process.cwd())).toThrow('does not exist');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
