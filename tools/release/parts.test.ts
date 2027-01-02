import { describe, expect, it } from 'vitest';
import { experimental_readRawConfig } from 'wrangler';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { isFields, isList, parseJson, type Fields } from '../../deploy/src/json.ts';
import {
  isInsideRepository,
  leftovers,
  refuseUnknownKey,
  schemaVersion,
  SETTINGS,
  sha256Hex,
  workerSettings,
} from './parts.ts';

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);

const realWorkerSettings = (): Fields => {
  const { rawConfig } = experimental_readRawConfig({ config: 'crates/api/wrangler.jsonc' });
  const parsed = parseJson(JSON.stringify(rawConfig));
  if (!isFields(parsed)) {
    throw new Error('Could not read crates/api/wrangler.jsonc.');
  }
  return workerSettings(parsed);
};

describe('workerSettings', () => {
  it('takes the real wrangler.jsonc and leaves out per-instance values', () => {
    const settings = realWorkerSettings();
    expect(JSON.stringify(settings)).not.toContain('openmind-files');
    expect(settings['$schema']).toBeUndefined();
    expect(settings['name']).toBeUndefined();
    expect(settings['main']).toBeUndefined();
    expect(settings['workers_dev']).toBeUndefined();
    expect(settings['preview_urls']).toBeUndefined();
    expect(settings['previews']).toBeUndefined();
    expect(settings['build']).toBeUndefined();
    expect(settings['compatibility_date']).toBe('2026-12-01');
    const assets = settings['assets'];
    if (!isFields(assets)) {
      throw new Error('The worker settings have no assets.');
    }
    expect(assets['directory']).toBeUndefined();
    expect(assets['binding']).toBe('ASSETS');
    const buckets = settings['r2_buckets'];
    if (!isList(buckets)) {
      throw new Error('The worker settings have no r2_buckets.');
    }
    expect(buckets).toEqual([{ binding: 'FILES' }]);
  });

  it('keeps every other field as it is and does not change the input', () => {
    const raw: Fields = {
      $schema: 'x',
      name: 'n',
      main: 'm',
      workers_dev: false,
      preview_urls: false,
      previews: {},
      build: {},
      assets: { directory: 'd', binding: 'ASSETS', run_worker_first: ['/api/*'] },
      r2_buckets: [{ binding: 'FILES', bucket_name: 'b' }, { binding: 'OTHER' }],
      compatibility_date: '2026-12-01',
      limits: { cpu_ms: 300_000 },
      observability: { enabled: true },
      durable_objects: { bindings: [] },
      migrations: [],
      send_email: [],
      ratelimits: [],
    };
    expect(workerSettings(raw)).toEqual({
      assets: { binding: 'ASSETS', run_worker_first: ['/api/*'] },
      r2_buckets: [{ binding: 'FILES' }, { binding: 'OTHER' }],
      compatibility_date: '2026-12-01',
      limits: { cpu_ms: 300_000 },
      observability: { enabled: true },
      durable_objects: { bindings: [] },
      migrations: [],
      send_email: [],
      ratelimits: [],
    });
    const assets = raw['assets'];
    if (!isFields(assets)) {
      throw new Error('The test assets are missing.');
    }
    expect(assets['directory']).toBe('d');
  });

  it('throws on a top-level field it does not know', () => {
    expect(() => workerSettings({ compatibility_date: '2026-12-01', mystery: true })).toThrow(
      'mystery',
    );
  });
});

describe('schemaVersion', () => {
  const include = (name: string): string => `include_str!("../migrations/${name}")`;

  it('counts the SQL steps and checks migrations.rs names them all', () => {
    const rs = [include('0001_a.sql'), include('0002_b.sql')].join('\n');
    expect(schemaVersion(['0001_a.sql', '0002_b.sql', 'README.md'], rs)).toBe(2);
    expect(() => schemaVersion(['0001_a.sql'], rs)).toThrow(BrokenRelease);
    expect(() => schemaVersion(['0001_a.sql', '0002_b.sql'], include('0001_a.sql'))).toThrow(
      'migrations.rs',
    );
  });
});

describe('release parts', () => {
  it('names the two settings a person must give', () => {
    expect(SETTINGS.map((setting) => setting.name)).toEqual(['ROOT_SECRET', 'SETUP_CODE']);
    expect(SETTINGS.every((setting) => setting.is_secret)).toBe(true);
    expect(SETTINGS.every((setting) => setting.description.length > 0)).toBe(true);
  });

  it('knows a path inside a folder, and hashes bytes', () => {
    expect(isInsideRepository('/made-up/repo', '/made-up/repo/a')).toBe(true);
    expect(isInsideRepository('/made-up/repo', '/made-up/repo')).toBe(true);
    expect(isInsideRepository('/made-up/repo', '/made-up/repo2/a')).toBe(false);
    expect(isInsideRepository('/made-up/repo', '/made-up/repo/../other')).toBe(false);
    expect(sha256Hex(encode(''))).toBe(
      'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    );
  });
});

describe('refuseUnknownKey', () => {
  const trusted = [{ name: 'the first', public_key: 'made-up-key' }];

  it('takes a key that installers trust, and none while they name none', () => {
    expect(() => {
      refuseUnknownKey(trusted, 'made-up-key');
    }).not.toThrow();
    expect(() => {
      refuseUnknownKey([], 'made-up-key');
    }).toThrow(BrokenRelease);
  });

  it('names the public half of any other', () => {
    expect(() => {
      refuseUnknownKey(trusted, 'another-key');
    }).toThrow(/public half is another-key/);
  });
});

describe('leftovers', () => {
  it('finds a program of an earlier build, which no script names', () => {
    const script = new TextEncoder().encode('import a from "./new-index_bg.wasm";');
    const worker = new Map([
      ['worker/index.js', script],
      ['worker/new-index_bg.wasm', new Uint8Array()],
      ['worker/old-index_bg.wasm', new Uint8Array()],
    ]);
    expect(leftovers(worker)).toEqual(['worker/old-index_bg.wasm']);
  });
});
