import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';

// What makes CI a gate, pinned. Why each: docs/ci-and-releases.md.

const CHECKS = ['lint', 'js-tests', 'rust-tests', 'worker-tests', 'hook-tests', 'worker-bundle'];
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

const files = readdirSync(FOLDER)
  .filter((name) => /\.ya?ml$/.test(name))
  .map((name) => {
    const text = read(`${FOLDER}/${name}`);
    return { name, text, workflow: workflowOf(text) };
  });
const ciText = read(`${FOLDER}/ci.yml`);
const ci = workflowOf(ciText);

describe('the CI workflow', () => {
  it('runs on pull requests, and again when a draft is marked ready', () => {
    expect(ci['on']).toEqual({
      pull_request: { types: ['opened', 'synchronize', 'reopened', 'ready_for_review'] },
    });
  });

  it('has the six checks, each skipped for a draft and for nothing else', () => {
    expect(jobsOf(ci).map(({ id }) => id)).toEqual(CHECKS);
    for (const { id, job } of jobsOf(ci)) {
      expect(job['name'], id).toBe(id);
      expect(job['if'], id).toBe('${{ !github.event.pull_request.draft }}');
      expect(job['timeout-minutes'], id).toBeGreaterThan(0);
      expect(job['continue-on-error'], id).toBeUndefined();
    }
    for (const step of stepsOf(ci)) {
      expect(step['if']).toBeUndefined();
      expect(step['continue-on-error']).toBeUndefined();
    }
  });

  it('runs every hook and every group of tests', () => {
    const runs = stepsOf(ci).map((step) => step['run']);
    const commands = [
      'npm run gate',
      'npm test',
      'cargo test --locked -q',
      'npm run test:worker',
      'npm run test:hooks',
      'npx wrangler deploy --dry-run',
      'node tools/gates/check-size.ts',
    ];
    for (const command of commands) {
      expect(runs).toContain(command);
    }
  });

  it('leaves out of lint only the hooks that other checks run', () => {
    const left = stepsOf(ci).filter((step) => step['env'] !== undefined);
    expect(left).toEqual([{ run: 'npm run gate', env: { LEFTHOOK_EXCLUDE: 'tests' } }]);
    const tagged = [...read('lefthook.yml').matchAll(/- name: (.+)\n\s+tags: \[tests\]/g)];
    expect(tagged.map(([, name]) => name)).toEqual([
      'tests web',
      'tests rust',
      'tests in the Workers runtime',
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

describe('the rules for main', () => {
  const rules = workflowOf(read('.github/main-ruleset.json')); // JSON is YAML too

  it('require the same six checks, on a branch that is up to date, from everyone', () => {
    const required = list(rules['rules'])
      .map(fields)
      .find((rule) => rule['type'] === 'required_status_checks');
    const { strict_required_status_checks_policy: strict, required_status_checks: checks } = fields(
      required?.['parameters'],
    );
    expect(strict).toBe(true);
    expect(list(checks).map((check) => fields(check)['context'])).toEqual(CHECKS);
    expect(rules['bypass_actors']).toEqual([]);
    expect(rules['enforcement']).toBe('active');
  });
});

describe.each(files)('$name, in a repository anyone can send code to', ({ text, workflow }) => {
  it('may only read, and uses no secret', () => {
    expect(workflow['permissions']).toEqual({ contents: 'read' });
    for (const { id, job } of jobsOf(workflow)) {
      expect(job['permissions'], id).toBeUndefined();
    }
    expect(text).not.toMatch(/\bsecrets\b|github\.token|pull_request_target|workflow_run/);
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
