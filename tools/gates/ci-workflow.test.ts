import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';

// What makes CI a gate, pinned. Why each: docs/ci-and-releases.md.

const INSTALL = { run: 'npm ci' };
const WORKER_BUILD = { run: 'cargo install -q worker-build@$WORKER_BUILD --locked' };
const CHECKS: Readonly<Record<string, readonly object[]>> = {
  lint: [INSTALL, { run: 'npm run gate', env: { LEFTHOOK_EXCLUDE: 'tests' } }],
  'js-tests': [INSTALL, { run: 'npm test' }],
  'rust-tests': [{ run: 'cargo test --locked -q' }],
  'worker-tests': [
    INSTALL,
    WORKER_BUILD,
    { run: 'npm run setup:amazon' },
    { run: 'npm run test:worker' },
  ],
  'hook-tests': [INSTALL, { run: 'npm run test:hooks' }],
  'worker-bundle': [
    INSTALL,
    WORKER_BUILD,
    { run: 'npx wrangler deploy --dry-run', 'working-directory': 'crates/api' },
    { run: 'node tools/gates/check-size.ts' },
  ],
};
const FOLDER = '.github/workflows';
const read = (path: string) => readFileSync(path, 'utf8');

type Fields = Readonly<Record<string, unknown>>;
const isFields = (value: unknown): value is Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
const fields = (value: unknown): Fields => (isFields(value) ? value : {});
const list = (value: unknown): readonly unknown[] => (Array.isArray(value) ? value : []);

const workflowOf = (text: string): Fields => {
  const parsed: unknown = parse(text);
  return fields(parsed);
};
const jobsOf = (workflow: Fields) =>
  Object.entries(fields(workflow['jobs'])).map(([id, job]) => ({ id, job: fields(job) }));
const stepsOf = (workflow: Fields) =>
  jobsOf(workflow).flatMap(({ job }) => list(job['steps']).map(fields));

/** Every hook, also those inside groups. A group itself may carry no tag, so it is in the list too. */
const hooksIn = (parent: Fields): readonly Fields[] =>
  list(parent['jobs'])
    .map(fields)
    .flatMap((hook) => [hook, ...hooksIn(fields(hook['group']))]);

const files = readdirSync(FOLDER)
  .filter((name) => /\.ya?ml$/.test(name))
  .map((name) => {
    const text = read(`${FOLDER}/${name}`);
    return { name, text, workflow: workflowOf(text) };
  });
const ciText = read(`${FOLDER}/ci.yml`);
const ci = workflowOf(ciText);

const RUNNER = "${{ vars.CI_RUNNER || 'ubicloud-standard-2-ubuntu-2404' }}";

describe('the CI workflow', () => {
  it('runs on pull requests, and again when a draft is marked ready', () => {
    expect(ci['on']).toEqual({
      pull_request: { types: ['opened', 'synchronize', 'reopened', 'ready_for_review'] },
    });
  });

  it('has the six checks, each skipped for a draft and for nothing else', () => {
    expect(jobsOf(ci).map(({ id }) => id)).toEqual(Object.keys(CHECKS));
    for (const { id, job } of jobsOf(ci)) {
      const { steps, 'timeout-minutes': minutes, ...rest } = job;
      expect(rest, id).toEqual({
        name: id,
        if: '${{ !github.event.pull_request.draft }}',
        'runs-on': RUNNER,
      });
      expect(minutes, id).toBeGreaterThan(0);
      expect(steps, id).not.toHaveLength(0);
    }
  });

  it('runs in each check exactly these commands, with nothing that softens them', () => {
    for (const { id, job } of jobsOf(ci)) {
      const steps = list(job['steps']).map(fields);
      expect(
        steps.filter(({ uses }) => uses === undefined),
        id,
      ).toEqual(CHECKS[id]);
      for (const step of steps.filter(({ uses }) => uses !== undefined)) {
        expect(['uses', 'uses,with'], id).toContain(Object.keys(step).join());
      }
    }
    expect(Object.keys(ci).sort()).toEqual([
      'concurrency',
      'env',
      'jobs',
      'name',
      'on',
      'permissions',
    ]);
    expect(Object.keys(fields(ci['env']))).toEqual(['NODE_VERSION', 'WORKER_BUILD']);
  });

  it('leaves out of lint only the hooks that other checks run', () => {
    const hooks = hooksIn(fields(workflowOf(read('lefthook.yml'))['pre-commit']));
    expect(hooks.length).toBeGreaterThan(10);
    const tagged = hooks.filter((hook) => hook['tags'] !== undefined);
    expect(tagged.map(({ name, tags }) => [name, tags])).toEqual([
      ['tests web', ['tests']],
      ['tests rust', ['tests']],
      ['tests in the Workers runtime', ['tests']],
    ]);
  });

  it('uses the versions the rest of the repository names', () => {
    const env = fields(ci['env']);
    expect(read('README.md')).toContain(`Node ${String(env['NODE_VERSION'])}`);
    const pinned = `worker-build@${String(env['WORKER_BUILD'])} `;
    expect(read('README.md')).toContain(pinned);
    expect(read('crates/api/wrangler.jsonc')).toContain(pinned);
  });
});

describe('the check of packages', () => {
  const packages = workflowOf(read(`${FOLDER}/packages.yml`));

  it('runs when a package changes and once a week, on the same machines', () => {
    const { pull_request: change, schedule, ...rest } = fields(packages['on']);
    expect(rest).toEqual({});
    expect(schedule).toHaveLength(1);
    expect(fields(change)['types']).toEqual(fields(fields(ci['on'])['pull_request'])['types']);
    expect(fields(change)['paths']).toEqual(
      expect.arrayContaining(['Cargo.lock', 'package-lock.json', 'docs/package-exceptions.md']),
    );
    const [job, ...others] = jobsOf(packages).map((one) => one.job);
    expect(others).toEqual([]);
    expect(job?.['runs-on']).toBe(RUNNER);
    expect(job?.['if']).toBe('${{ !github.event.pull_request.draft }}');
  });

  it('checks the sum of what it fetches, and prints no finding where everybody can read', () => {
    const runs = stepsOf(packages).flatMap(({ run }) => (typeof run === 'string' ? [run] : []));
    expect(runs).toHaveLength(2);
    expect(runs[0]).toContain('sha256sum --check');
    expect(runs[1]).toBe('node tools/gates/check-packages.ts --public');
  });
});

describe('the tests in browsers', () => {
  const browsers = workflowOf(read(`${FOLDER}/browsers.yml`));
  const [found, ...others] = jobsOf(browsers);

  it('run with the six checks, and for a draft only when its label asks for them', () => {
    const types = ['opened', 'synchronize', 'reopened', 'ready_for_review', 'labeled'];
    expect(browsers['on']).toEqual({ pull_request: { types } });
    expect(others).toEqual([]);
    expect(found?.job['runs-on']).toBe(RUNNER);
    const isAsked =
      "github.event.action == 'labeled' && github.event.label.name == 'browser tests'";
    const isReady = "github.event.action != 'labeled' && !github.event.pull_request.draft";
    expect(found?.job['if']).toBe(`\${{ ${isAsked} || ${isReady} }}`);
  });

  it('use all three engines, and the versions of the other checks', () => {
    const runs = stepsOf(browsers).flatMap(({ run }) => (typeof run === 'string' ? [run] : []));
    expect(runs).toEqual([
      INSTALL.run,
      WORKER_BUILD.run,
      'npx playwright install --with-deps --only-shell chromium webkit firefox',
      'npm run test:browser',
    ]);
    expect(browsers['env']).toEqual(ci['env']);
  });
});

describe('the rules for main', () => {
  it('require a pull request and the same six checks, up to date, from everyone', () => {
    const { rules, ...rest } = workflowOf(read('.github/main-ruleset.json')); // JSON is YAML too
    expect(rest).toEqual({
      name: 'main',
      target: 'branch',
      enforcement: 'active',
      conditions: { ref_name: { include: ['~DEFAULT_BRANCH'], exclude: [] } },
      bypass_actors: [],
    });
    const byType = Object.fromEntries(
      list(rules)
        .map(fields)
        .map((rule) => [String(rule['type']), rule['parameters']]),
    );
    expect(Object.keys(byType).sort()).toEqual([
      'deletion',
      'non_fast_forward',
      'pull_request',
      'required_status_checks',
    ]);
    const GITHUB_ACTIONS = 15368; // so nothing else can report a check of that name
    expect(byType['required_status_checks']).toEqual({
      strict_required_status_checks_policy: true,
      required_status_checks: Object.keys(CHECKS).map((context) => ({
        context,
        integration_id: GITHUB_ACTIONS,
      })),
    });
  });
});

describe.each(files)('$name, in a repository anyone can send code to', ({ text, workflow }) => {
  it('may only read, and uses no secret', () => {
    expect(workflow['permissions']).toEqual({ contents: 'read' });
    for (const { id, job } of jobsOf(workflow)) {
      expect(job['permissions'], id).toBeUndefined();
      expect(job['uses'], id).toBeUndefined(); // a workflow from elsewhere
    }
    expect(text).not.toMatch(
      /\bsecrets\b|github\.token|github\[|\(\s*github\s*\)|pull_request_target|workflow_run/,
    );
    expect(text).not.toMatch(/git push/);
  });

  it('pins every action to a commit, and keeps no credentials', () => {
    for (const step of stepsOf(workflow).filter(({ uses }) => uses !== undefined)) {
      expect(step['uses']).toMatch(/^[\w.-]+\/[\w.-]+@[\da-f]{40}$/);
      if (String(step['uses']).startsWith('actions/checkout@')) {
        expect(fields(step['with'])['persist-credentials']).toBe(false);
      }
    }
  });
});
