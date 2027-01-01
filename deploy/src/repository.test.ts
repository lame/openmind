import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';
import { isFields, isList, parseJson, type Fields, type Json } from './json.ts';
import { openRelease, type Release } from './release.ts';
import { makeRelease, OTHER_SEED, type BuiltRelease } from './release-fixture.ts';
import { repositoryFiles, updatedFiles, type RepositoryOptions } from './repository.ts';
import { Stopped } from './stopped.ts';
import type { Files } from './tar.ts';

const OPTIONS: RepositoryOptions = {
  repository: 'https://github.com/harbour-yoga/openmind-deploy',
  keys_page: 'https://book.example.com/openmind/keys.html',
  wrangler: '4.99.0',
};

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);

function encodeJson(value: Json): Uint8Array {
  return encode(`${JSON.stringify(value, null, 2)}\n`);
}

function opened(built: BuiltRelease, name = 'test key'): Release {
  return openRelease(built.archive, [{ name, public_key: built.public_key }]);
}

function bytesOf(files: Files, path: string): Uint8Array {
  const bytes = files.get(path);
  if (bytes === undefined) {
    throw new Error(`The test file ${path} is missing.`);
  }
  return bytes;
}

function textOf(files: Files, path: string): string {
  return new TextDecoder().decode(bytesOf(files, path));
}

function fieldsOf(bytes: Uint8Array, what: string): Fields {
  const parsed = parseJson(new TextDecoder().decode(bytes));
  if (!isFields(parsed)) {
    throw new Error(`${what} is not a JSON object in the test.`);
  }
  return parsed;
}

function changed(files: Files, path: string, bytes: Uint8Array): Files {
  const next = new Map(files);
  next.set(path, bytes);
  return next;
}

function without(files: Files, path: string): Files {
  const next = new Map(files);
  next.delete(path);
  return next;
}

const BASE_WORKER: Fields = {
  compatibility_date: '2026-12-01',
  assets: { binding: 'ASSETS', run_worker_first: ['/api/*'] },
  durable_objects: { bindings: [{ name: 'COMPANY_STORE', class_name: 'CompanyStore' }] },
  migrations: [{ tag: 'v1', new_sqlite_classes: ['CompanyStore'] }],
  r2_buckets: [{ binding: 'FILES' }],
  send_email: [{ name: 'EMAIL' }],
  ratelimits: [
    { name: 'SIGN_IN_LIMIT', namespace_id: '1001', simple: { limit: 30, period: 60 } },
    { name: 'PUBLIC_LIMIT', namespace_id: '1002', simple: { limit: 120, period: 60 } },
  ],
};

const NEW_WORKER: Fields = {
  ...BASE_WORKER,
  compatibility_date: '2026-12-02',
  ratelimits: [
    { name: 'SIGN_IN_LIMIT', namespace_id: '1001', simple: { limit: 40, period: 60 } },
    { name: 'PUBLIC_LIMIT', namespace_id: '1002', simple: { limit: 150, period: 60 } },
    { name: 'NEW_LIMIT', namespace_id: '1003', simple: { limit: 10, period: 60 } },
  ],
};

const BASE = opened(makeRelease({ version: '1.2.0', schema_version: 4, worker: BASE_WORKER }));
const NEW_FILES: Files = new Map([
  ['web/index.html', encode('<html><body>New Openmind</body></html>')],
  ['web/new.html', encode('new page')],
  ['worker/index.js', encode('export default { fetch() { return new Response("new"); } };')],
]);
const NEW = opened(
  makeRelease({
    version: '1.3.0',
    schema_version: 4,
    upgrades_from: '1.2.0',
    worker: NEW_WORKER,
    files: NEW_FILES,
  }),
);
const BASE_FILES = repositoryFiles(BASE, OPTIONS);

function fields(value: unknown): Fields {
  if (!isFields(value)) {
    throw new Error('The test value is not an object.');
  }
  return value;
}

function list(value: unknown): readonly unknown[] {
  if (!isList(value)) {
    throw new Error('The test value is not a list.');
  }
  return value;
}

describe('repositoryFiles', () => {
  it('writes the whole small repository for a made-up release', () => {
    const files = repositoryFiles(BASE, OPTIONS);
    expect([...files.keys()]).toEqual([
      '.dev.vars.example',
      '.github/workflows/new-release.yml',
      '.gitignore',
      'README.md',
      'openmind/manifest.json',
      'openmind/manifest.sig',
      'openmind/release-key.json',
      'package.json',
      'web/index.html',
      'worker/engine.wasm',
      'worker/index.js',
      'wrangler.jsonc',
    ]);
    expect(bytesOf(files, 'openmind/manifest.json')).toEqual(BASE.manifest_bytes);
    expect(textOf(files, 'openmind/manifest.sig')).toBe(`${BASE.signature}\n`);
    expect(fieldsOf(bytesOf(files, 'openmind/release-key.json'), 'release key')).toEqual({
      name: 'test key',
      public_key: BASE.public_key,
    });
    expect([...bytesOf(files, 'web/index.html')]).toEqual([
      ...bytesOf(BASE.files, 'web/index.html'),
    ]);
    const configText = textOf(files, 'wrangler.jsonc');
    const config = fieldsOf(bytesOf(files, 'wrangler.jsonc'), 'wrangler config');
    expect(config['name']).toBe('openmind');
    expect(config['workers_dev']).toBe(true);
    expect(config['keep_vars']).toBe(true);
    expect(config['r2_buckets']).toEqual([{ binding: 'FILES', bucket_name: 'openmind-files' }]);
    const vars = fields(config['vars']);
    expect(Object.keys(vars)).toEqual(['RELEASE', 'NEAR']);
    expect(vars['RELEASE']).toBe('1.2.0');
    expect(configText).not.toContain('HOSTED');
    expect(configText).not.toContain('ROOT_SECRET');
    expect(configText).not.toContain('SETUP_CODE');

    const pkg = fieldsOf(bytesOf(files, 'package.json'), 'package');
    expect(pkg['name']).toBe('openmind');
    expect(pkg['private']).toBe(true);
    expect(fields(pkg['scripts'])['deploy']).toBe('wrangler deploy');
    expect(fields(pkg['devDependencies'])['wrangler']).toBe('4.99.0');
    const bindings = fields(fields(pkg['cloudflare'])['bindings']);
    const root = fields(bindings['ROOT_SECRET'])['description'];
    const setup = fields(bindings['SETUP_CODE'])['description'];
    if (typeof root !== 'string' || typeof setup !== 'string') {
      throw new Error('The test binding descriptions are missing.');
    }
    expect(root).toContain(OPTIONS.keys_page);
    expect(root).toContain('Never change ROOT_SECRET later');
    expect(root).toContain('recovery sheet');
    expect(setup).toContain(OPTIONS.keys_page);
    expect(fields(bindings['FILES'])['description']).toEqual(expect.any(String));
    expect(fields(bindings['NEAR'])['description']).toContain('enam');

    const devVars = textOf(files, '.dev.vars.example');
    expect(devVars).toContain('ROOT_SECRET=');
    expect(devVars).toContain('SETUP_CODE=');
    expect(
      devVars
        .split('\n')
        .filter((line) => line.includes('='))
        .every((line) => line.endsWith('=')),
    ).toBe(true);
    expect(textOf(files, '.gitignore').trim().split('\n')).toEqual([
      'node_modules',
      '.dev.vars',
      '.wrangler',
    ]);

    const readme = textOf(files, 'README.md');
    const encoded = encodeURIComponent(OPTIONS.repository);
    expect(readme).toContain(
      '![Deploy to Cloudflare](https://deploy.workers.cloudflare.com/button)',
    );
    expect(readme).toContain(`https://deploy.workers.cloudflare.com/?url=${encoded}`);
    expect(readme).toContain('Workers Paid plan');
    expect(readme).toContain('R2');
    expect(readme).toContain('GitHub account');
    expect(readme).not.toContain('$5');
    expect(readme).toContain('/set-up');
    expect(readme).toContain('**private**');
    expect(readme).toContain('Allow GitHub Actions to create and approve pull requests');
    expect(readme).toContain('On GitLab no proposals come');
    expect(readme).toContain('propose --folder .');
    expect(readme).toContain('/docs/guide/host-it-yourself.md');
    expect(readme).toContain(OPTIONS.keys_page);
  });

  it('writes a workflow that parses and keeps expressions out of run text', () => {
    const files = repositoryFiles(BASE, OPTIONS);
    const parsed: unknown = parse(textOf(files, '.github/workflows/new-release.yml'));
    const workflow = fields(parsed);
    const on = fields(workflow['on']);
    const schedule = list(on['schedule']).map(fields);
    expect(schedule).toHaveLength(1);
    const cron = schedule[0]?.['cron'];
    if (typeof cron !== 'string') {
      throw new Error('The test workflow has no cron text.');
    }
    const minute = Number(cron.split(' ')[0]);
    expect(minute % 2).toBe(1);
    expect(Object.hasOwn(on, 'workflow_dispatch')).toBe(true);
    expect(workflow['permissions']).toEqual({
      contents: 'write',
      'pull-requests': 'write',
      issues: 'write',
    });
    const concurrency = fields(workflow['concurrency']);
    expect(concurrency['group']).toEqual(expect.any(String));
    expect(concurrency['cancel-in-progress']).toBe(false);

    const steps = list(fields(fields(workflow['jobs'])['propose'])['steps']).map(fields);
    const uses = steps.map((step) => step['uses']).filter((value) => typeof value === 'string');
    expect(uses).toContain('actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1');
    expect(uses).toContain('actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce');
    const setup = steps.find(
      (step) => step['uses'] === 'actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce',
    );
    if (setup === undefined) {
      throw new Error('The test workflow has no setup-node step.');
    }
    expect(fields(setup['with'])['node-version']).toBe('24');
    const runs = steps
      .map((step) => step['run'])
      .filter((value): value is string => typeof value === 'string');
    expect(runs.join('\n')).not.toContain('${{');
    expect(runs).toContain(
      'npx --yes openmind-host@latest propose --folder . --report "$RUNNER_TEMP/proposal.md"',
    );
    expect(runs.join('\n')).toContain('openmind/manifest.json');
    expect(runs.join('\n')).toContain('^[0-9]+\\.[0-9]+\\.[0-9]+$');
    expect(runs.join('\n')).toContain('openmind-$version');
    expect(runs.join('\n')).toContain('git ls-remote --heads origin "$branch"');
    expect(runs.join('\n')).toContain('gh pr list --head "$branch" --state all');
    expect(runs.join('\n')).toContain('gh issue list --state all --search "$title in:title"');
    expect(runs.join('\n')).toContain('gh pr create --head "$branch"');
    expect(runs.join('\n')).toContain('git config user.name "github-actions[bot]"');
    expect(runs.join('\n')).toContain('gh pr create');
    expect(runs.join('\n')).toContain('gh issue create');
    expect(runs.join('\n')).toContain('/compare/');
    const last = steps.at(-1);
    expect(fields(last?.['env'])['GH_TOKEN']).toBe('${{ github.token }}');
    expect(steps.slice(0, -1).every((step) => step['env'] === undefined)).toBe(true);
  });

  it('refuses addresses that are not plain https addresses', () => {
    const bad = [
      'http://book.example.com/keys.html',
      'https://book.example.com/keys page.html',
      'https://book.example.com/"keys".html',
      "https://book.example.com/'keys'.html",
      'https://book.example.com/<keys>.html',
    ];
    for (const address of bad) {
      expect(() => repositoryFiles(BASE, { ...OPTIONS, repository: address })).toThrow(Stopped);
      expect(() => repositoryFiles(BASE, { ...OPTIONS, keys_page: address })).toThrow(Stopped);
      expect(() => updatedFiles(BASE_FILES, NEW, { ...OPTIONS, keys_page: address })).toThrow(
        Stopped,
      );
    }
  });
});

describe('updatedFiles', () => {
  function personCopy(): Files {
    const current = new Map(BASE_FILES);
    current.set(
      'wrangler.jsonc',
      encodeJson({
        ...fieldsOf(bytesOf(current, 'wrangler.jsonc'), 'wrangler config'),
        name: 'harbour-yoga',
        account_id: 'acct-one',
        routes: [{ pattern: 'book.example.com', custom_domain: true }],
        route: { pattern: 'old.example.com' },
        workers_dev: false,
        preview_urls: true,
        observability: { enabled: true, logs: { invocation_logs: false } },
        r2_buckets: [{ binding: 'FILES', bucket_name: 'harbour-files', jurisdiction: 'eu' }],
        vars: { RELEASE: '1.2.0', EMAIL_FROM: 'hello@example.com' },
        ratelimits: [
          { name: 'SIGN_IN_LIMIT', namespace_id: '7777', simple: { limit: 30, period: 60 } },
          { name: 'PUBLIC_LIMIT', namespace_id: '8888', simple: { limit: 120, period: 60 } },
        ],
        my_worker_key: 'keep me',
      }),
    );
    current.set(
      'package.json',
      encodeJson({
        ...fieldsOf(bytesOf(current, 'package.json'), 'package'),
        custom: 'keep',
        scripts: { deploy: 'wrangler deploy', extra: 'echo hi' },
        devDependencies: { wrangler: '1.0.0', other: '2.0.0' },
        cloudflare: { other: 'keep', bindings: { ROOT_SECRET: { description: 'old' } } },
      }),
    );
    current.set('README.md', encode('my readme\n'));
    current.set('.github/workflows/new-release.yml', encode('name: Mine\n'));
    current.set('.gitignore', encode('mine\n'));
    current.set('.dev.vars.example', encode('ROOT_SECRET=old\n'));
    current.set('web/old.js', encode('old web'));
    current.set('worker/old.js', encode('old worker'));
    current.set('notes.txt', encode('keep me too'));
    return current;
  }

  it('keeps what belongs to the person and replaces worker and web as a whole', () => {
    const current = personCopy();
    const releaseKey = bytesOf(current, 'openmind/release-key.json');
    const result = updatedFiles(current, NEW, {
      ...OPTIONS,
      keys_page: 'https://keys.example.com/new.html',
      wrangler: '5.0.0',
    });
    if (result === null) {
      throw new Error('The test update did nothing.');
    }
    expect([...bytesOf(result, 'worker/index.js')]).toEqual([
      ...bytesOf(NEW.files, 'worker/index.js'),
    ]);
    expect(textOf(result, 'web/index.html')).toContain('New Openmind');
    expect(result.has('web/new.html')).toBe(true);
    expect(result.has('web/old.js')).toBe(false);
    expect(result.has('worker/old.js')).toBe(false);
    expect(result.has('worker/engine.wasm')).toBe(false);

    const config = fieldsOf(bytesOf(result, 'wrangler.jsonc'), 'updated config');
    expect(config['name']).toBe('harbour-yoga');
    expect(config['account_id']).toBe('acct-one');
    expect(config['routes']).toEqual([{ pattern: 'book.example.com', custom_domain: true }]);
    expect(config['route']).toEqual({ pattern: 'old.example.com' });
    expect(config['workers_dev']).toBe(false);
    expect(config['preview_urls']).toBe(true);
    expect(config['observability']).toEqual({ enabled: true, logs: { invocation_logs: false } });
    expect(config['compatibility_date']).toBe('2026-12-02');
    expect(config['my_worker_key']).toBe('keep me');
    expect(config['r2_buckets']).toEqual([
      { binding: 'FILES', bucket_name: 'harbour-files', jurisdiction: 'eu' },
    ]);
    const vars = fields(config['vars']);
    expect(vars['RELEASE']).toBe('1.3.0');
    expect(vars['EMAIL_FROM']).toBe('hello@example.com');
    const rates = list(config['ratelimits']).map(fields);
    expect(rates.find((rate) => rate['name'] === 'SIGN_IN_LIMIT')).toMatchObject({
      namespace_id: '7777',
      simple: { limit: 40, period: 60 },
    });
    expect(rates.find((rate) => rate['name'] === 'PUBLIC_LIMIT')).toMatchObject({
      namespace_id: '8888',
      simple: { limit: 150, period: 60 },
    });
    expect(rates.find((rate) => rate['name'] === 'NEW_LIMIT')).toEqual({
      name: 'NEW_LIMIT',
      namespace_id: '1003',
      simple: { limit: 10, period: 60 },
    });

    const pkg = fieldsOf(bytesOf(result, 'package.json'), 'updated package');
    expect(pkg['custom']).toBe('keep');
    expect(fields(pkg['scripts'])).toEqual({ deploy: 'wrangler deploy', extra: 'echo hi' });
    expect(fields(pkg['devDependencies'])).toEqual({ wrangler: '5.0.0', other: '2.0.0' });
    const cloudflare = fields(pkg['cloudflare']);
    expect(cloudflare['other']).toBe('keep');
    const bindings = fields(cloudflare['bindings']);
    expect(fields(bindings['ROOT_SECRET'])['description']).toContain(
      'https://keys.example.com/new.html',
    );

    expect(textOf(result, 'README.md')).toBe('my readme\n');
    expect(textOf(result, '.github/workflows/new-release.yml')).toBe('name: Mine\n');
    expect(textOf(result, '.gitignore')).toBe('mine\n');
    expect(textOf(result, '.dev.vars.example')).toBe('ROOT_SECRET=old\n');
    expect(bytesOf(result, 'openmind/release-key.json')).toEqual(releaseKey);
    expect(textOf(result, 'notes.txt')).toBe('keep me too');
    expect(bytesOf(result, 'openmind/manifest.json')).toEqual(NEW.manifest_bytes);
    expect(textOf(result, 'openmind/manifest.sig')).toBe(`${NEW.signature}\n`);

    expect(current.has('web/old.js')).toBe(true);
    expect(current.has('web/new.html')).toBe(false);
  });

  it('does nothing for the same version and refuses older or too distant releases', () => {
    expect(updatedFiles(BASE_FILES, BASE, OPTIONS)).toBeNull();
    const newerFiles = repositoryFiles(NEW, OPTIONS);
    expect(() => updatedFiles(newerFiles, BASE, OPTIONS)).toThrow('older than release 1.3.0');
    const old = opened(makeRelease({ version: '1.0.0', schema_version: 4 }));
    const far = opened(
      makeRelease({ version: '1.3.0', schema_version: 4, upgrades_from: '1.2.0' }),
    );
    const oldFiles = repositoryFiles(old, OPTIONS);
    expect(() => updatedFiles(oldFiles, far, OPTIONS)).toThrow('Install release 1.2.0 first');
  });

  it('refuses a release signed by another key and changes nothing', () => {
    const other = opened(
      makeRelease({
        version: '1.3.0',
        schema_version: 4,
        upgrades_from: '1.2.0',
        seed: OTHER_SEED,
      }),
      'other key',
    );
    expect(() => updatedFiles(BASE_FILES, other, OPTIONS)).toThrow('not signed by the key');
    expect(BASE_FILES.has('web/old.js')).toBe(false);
  });

  it('reads wrangler.jsonc with comments and a trailing comma', () => {
    const current = new Map(BASE_FILES);
    const body = textOf(current, 'wrangler.jsonc').trimEnd();
    current.set('wrangler.jsonc', encode(`// my worker\n${body.slice(0, -1)},\n}\n`));
    const result = updatedFiles(current, NEW, OPTIONS);
    if (result === null) {
      throw new Error('The test update did nothing.');
    }
    expect(fieldsOf(bytesOf(result, 'wrangler.jsonc'), 'updated config')['name']).toBe('openmind');
  });

  it('refuses damaged or missing files with a sentence that helps', () => {
    const cases: readonly (readonly [string, Files])[] = [
      ['wrangler.jsonc', changed(BASE_FILES, 'wrangler.jsonc', encode('{ not json'))],
      ['wrangler.jsonc', without(BASE_FILES, 'wrangler.jsonc')],
      ['package.json', changed(BASE_FILES, 'package.json', encode('{'))],
      ['package.json', without(BASE_FILES, 'package.json')],
      ['manifest.json', changed(BASE_FILES, 'openmind/manifest.json', encode('{'))],
      ['release-key.json', changed(BASE_FILES, 'openmind/release-key.json', encode('{'))],
    ];
    for (const [name, files] of cases) {
      expect(() => updatedFiles(files, NEW, OPTIONS), name).toThrow(Stopped);
    }
  });
});
