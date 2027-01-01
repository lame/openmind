import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { parse } from 'yaml';

const HERE = 'deploy/monitoring';
const read = (path: string) => readFileSync(path, 'utf8');
const at = (value: unknown, name: string): unknown =>
  value instanceof Object ? Reflect.get(value, name) : undefined;
const list = (value: unknown): readonly unknown[] => (Array.isArray(value) ? value : []);
const text = (value: unknown): string => (typeof value === 'string' ? value : '');
const all = (words: string, what: RegExp) =>
  [...words.matchAll(what)].map((found) => found[1] ?? '').toSorted();

const rulesText = read(`${HERE}/rules/openmind.yaml`);
const rules = list(at(parse(rulesText), 'groups')).flatMap((group) => list(at(group, 'rules')));
const alerts = rules.filter((rule) => at(rule, 'alert') !== undefined);
const dashboard = read(`${HERE}/grafana/dashboards/overview.json`);
const api: unknown = JSON.parse(read('generated/openapi.json'));

it('has an alert for each trouble that the page "System health" knows', () => {
  const trouble = ['components', 'schemas', 'HealthTrouble'].reduce(at, api);
  const known = JSON.stringify(trouble).match(/[a-z]+(_[a-z]+)+/g) ?? [];
  const heard = all(rulesText, /trouble=~?"([a-z_|]+)"/g).flatMap((names) => names.split('|'));
  expect(known.length).toBeGreaterThan(5);
  expect(heard.toSorted()).toEqual([...known].toSorted());
});

it('says in each alert what happened and what to do', () => {
  for (const alert of alerts.filter((each) => at(each, 'alert') !== 'Heartbeat')) {
    const says = at(alert, 'annotations');
    expect(text(at(says, 'summary')), text(at(alert, 'alert'))).not.toBe('');
    expect(text(at(says, 'do')), text(at(alert, 'alert'))).not.toBe('');
    expect(['now', 'today']).toContain(at(at(alert, 'labels'), 'severity'));
  }
});

it('asks only for numbers that Openmind sends', () => {
  const suffix: Readonly<Record<string, string>> = {
    s: '_seconds',
    By: '_bytes',
    '%': '_percent',
    '': '',
  };
  const code = read('crates/app/src/watch.rs') + read('crates/api/src/telemetry.rs');
  // Prometheus keeps these two words for itself, and would make one number of all.
  expect(code).not.toMatch(/Some\(\("(job|instance)"/);
  const sent = [...code.matchAll(/Gauge::new\(\s*"([a-z_.]+)",\s*"([^"]*)"/g)].map(
    ([, name = '', unit = '']) => name.replaceAll('.', '_') + (suffix[unit] ?? '?'),
  );
  // The collector makes these from the traces.
  const made = ['openmind_span_calls_total', 'openmind_span_duration_seconds_bucket'];
  const known = new Set([...sent, ...made, 'openmind_span_duration_seconds_count']);
  const asked = all(rulesText + dashboard, /\b(openmind_[a-z_]+)(?=[{[)\\])/g);
  expect(asked.length).toBeGreaterThan(20);
  expect(asked.filter((name) => !known.has(name))).toEqual([]);
});

it('knows the addresses at which people book', () => {
  const addresses = new Set(all(read('generated/openapi.json'), /"(\/api\/v1\/[^"]+)": \{/g));
  for (const words of [rulesText, dashboard]) {
    const names = all(words, /POST \/api\/v1\/\(([^)]+)\)/g).flatMap((each) => each.split('|'));
    expect(names.length).toBeGreaterThan(4);
    expect(names.filter((name) => !addresses.has(`/api/v1/${name}`))).toEqual([]);
  }
});

it('can share a server: each program has its limits, 2 GB in all, and its data can lie elsewhere', () => {
  const files = ['compose.yaml', 'compose.tunnel.yaml'].map((name) => read(`${HERE}/${name}`));
  const services = files.flatMap((words) => {
    const named = at(parse(words, { merge: true }), 'services');
    return named instanceof Object ? Object.values(named).map((each: unknown) => each) : [];
  });
  const megabytes = services.map((service) => {
    expect(text(at(service, 'cpus'))).toBe('${CPUS:-0.5}');
    expect(at(service, 'restart')).toBe('always');
    return Number(/^\$\{[A-Z]+_MEMORY:-(\d+)\}m$/.exec(text(at(service, 'mem_limit')))?.[1]);
  });
  expect(megabytes).toHaveLength(7);
  expect(megabytes.reduce((sum, each) => sum + each, 0)).toBeLessThanOrEqual(2048);
  for (const service of services)
    expect(at(service, 'memswap_limit')).toBe(at(service, 'mem_limit'));
  const named = services.flatMap((service) => list(at(service, 'volumes')).map(text));
  const kept = named.filter((volume) => !volume.startsWith('./'));
  expect(kept).toHaveLength(5);
  expect(kept.filter((volume) => !volume.startsWith('${DATA:-}'))).toEqual([]);
});

it('writes nothing that the compose of Podman 4.9 does not know', () => {
  for (const name of ['compose.yaml', 'compose.tunnel.yaml', 'compose.repository.yaml']) {
    const words = read(`${HERE}/${name}`);
    expect(words).not.toMatch(/profiles:/);
    // A default inside a default.
    expect(words).not.toMatch(/\$\{[^}]*\$\{/);
    // Podman asks where an image without a full name comes from.
    expect(words).not.toMatch(/image: (?!docker\.io\/)/);
  }
});
