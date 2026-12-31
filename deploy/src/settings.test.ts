import { describe, expect, it } from 'vitest';
import { isFields, isList, parseJson } from './json.ts';
import { makeRelease } from './release-fixture.ts';
import { configFor, httpBase, readHosted, setUpAddress, type Hosted } from './settings.ts';
import { Stopped } from './stopped.ts';

const MANIFEST = makeRelease({ version: '1.2.3', schema_version: 4 }).manifest;

const HOSTED: Hosted = {
  address: 'book.example.com',
  domain: 'book.example.com',
  bucket: 'openmind-files',
  previous: { version_id: 'v1', release: '1.2.2' },
};

function configOf(hosted: Hosted): Record<string, unknown> {
  const raw = configFor(MANIFEST, { name: 'openmind', hosted, release: '1.2.3' });
  const parsed = parseJson(JSON.stringify(raw));
  if (!isFields(parsed)) {
    throw new Error('The test config is not an object.');
  }
  return parsed;
}

function field(value: unknown): Record<string, unknown> {
  const parsed = parseJson(JSON.stringify(value));
  if (!isFields(parsed)) {
    throw new Error('The test field is not an object.');
  }
  return parsed;
}

describe('hosted', () => {
  it('reads HOSTED strictly and writes it back', () => {
    expect(readHosted(JSON.stringify(HOSTED))).toEqual(HOSTED);
    const first = {
      address: '',
      domain: null,
      bucket: 'openmind-files',
      previous: null,
    };
    expect(readHosted(JSON.stringify(first))).toEqual(first);
  });

  it('refuses any unknown, missing or wrongly typed field', () => {
    const extra = { ...HOSTED, extra: true };
    expect(() => readHosted(JSON.stringify(extra))).toThrow(Stopped);
    const missing = { address: '', domain: null, bucket: 'b' };
    expect(() => readHosted(JSON.stringify(missing))).toThrow('previous');
    expect(() => readHosted('not json')).toThrow('not valid JSON');
    expect(() => readHosted(JSON.stringify({ ...HOSTED, domain: 3 }))).toThrow('domain');
    expect(() => readHosted(JSON.stringify({ ...HOSTED, bucket: '' }))).toThrow('bucket');
    expect(() =>
      readHosted(JSON.stringify({ ...HOSTED, previous: { version_id: 'v1', release: '' } })),
    ).toThrow('previous release');
  });

  it('turns an address into an address with a scheme and the set-up page', () => {
    expect(httpBase('book.example.com')).toBe('https://book.example.com');
    expect(httpBase('https://book.example.com/')).toBe('https://book.example.com');
    expect(setUpAddress('book.example.com')).toBe('https://book.example.com/set-up');
    expect(setUpAddress('https://book.example.com')).toBe('https://book.example.com/set-up');
  });
});

describe('configFor', () => {
  it('puts the release, assets, bucket and HOSTED in the wrangler config with a domain', () => {
    const config = configOf(HOSTED);
    expect(config['name']).toBe('openmind');
    expect(config['main']).toBe('worker/index.js');
    expect(config['no_bundle']).toBe(true);
    expect(config['find_additional_modules']).toBe(true);
    expect(config['keep_vars']).toBe(true);
    expect(config['preview_urls']).toBe(false);
    expect(config['compatibility_date']).toBe('2026-12-01');
    expect(config['workers_dev']).toBe(false);
    expect(config['routes']).toEqual([{ pattern: 'book.example.com', custom_domain: true }]);
    expect(config['rules']).toEqual([{ type: 'CompiledWasm', globs: ['**/*.wasm'] }]);
    const assets = field(config['assets']);
    expect(assets['directory']).toBe('web');
    expect(assets['binding']).toBe('ASSETS');
    expect(assets['run_worker_first']).toEqual(['/api/*']);
    expect(config['r2_buckets']).toEqual([{ binding: 'FILES', bucket_name: 'openmind-files' }]);
    const vars = field(config['vars']);
    expect(vars['RELEASE']).toBe('1.2.3');
    expect(readHosted(String(vars['HOSTED']))).toEqual(HOSTED);
    const buckets = config['r2_buckets'];
    expect(isList(buckets)).toBe(true);
  });

  it('uses workers_dev when there is no domain', () => {
    const hosted: Hosted = {
      address: 'https://openmind.made-up.workers.dev',
      domain: null,
      bucket: 'openmind-files',
      previous: null,
    };
    const config = configOf(hosted);
    expect(config['workers_dev']).toBe(true);
    expect(config['routes']).toBeUndefined();
    expect(readHosted(String(field(config['vars'])['HOSTED']))).toEqual(hosted);
  });
});
