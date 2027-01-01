/** The parts of `cargo metadata` this gate reads. */
export interface Package {
  readonly name: string;
  readonly dependencies: readonly { readonly name: string; readonly kind: string | null }[];
}

const OURS = 'openmind-';

/** What each crate may use of ours: docs/design/01-architecture.md, "Code layout". */
const MAY_USE: Readonly<Record<string, readonly string[]>> = {
  core: [],
  contract: ['core'],
  ports: ['core', 'contract'],
  store: ['core', 'contract', 'ports'],
  adapters: ['core', 'contract', 'ports'],
  import: ['core', 'contract', 'ports'],
  app: ['core', 'contract', 'ports'],
  sites: ['core'],
  platform: ['core', 'contract', 'ports'],
  policy: ['core', 'ports'],
  'made-up': ['core', 'ports'],
  testkit: ['core', 'contract', 'ports', 'made-up'],
  api: [
    'core',
    'contract',
    'ports',
    'store',
    'adapters',
    'import',
    'app',
    'sites',
    'platform',
    'made-up',
  ],
  cloud: ['core', 'contract', 'ports', 'store', 'adapters', 'import', 'app', 'sites', 'platform'],
  front: ['core', 'contract', 'cloud', 'platform', 'ports'],
  control: ['core', 'contract', 'ports', 'store', 'platform', 'cloud'],
  complexity: [],
  statements: [],
  gen: ['core', 'contract', 'app'],
  'open-backup': ['core'],
  'offline-key': ['core'],
  'worker-tests': ['core', 'ports', 'store', 'app', 'platform', 'testkit'],
};

/**
 * Every crate's tests may use the fakes. The tests of commands also run on the real SQL and the
 * real rules, and ask the made-up services through the real adapters.
 */
const TESTS_USE: Readonly<Record<string, readonly string[]>> = {
  app: ['store', 'adapters', 'policy'],
};

/** Outside crates that tie code to one place, and who may name them. */
const ONLY_IN: Readonly<Record<string, readonly string[]>> = {
  worker: ['api', 'front', 'control', 'cloud', 'platform', 'worker-tests'],
  'worker-macros': ['api', 'front', 'control', 'cloud', 'platform'],
  rusqlite: ['testkit'],
  'cedar-policy': ['policy'],
  'cedar-policy-core': ['policy'],
};

const short = (name: string) => name.slice(OURS.length);

function wrongUse(crate: string, dependency: Package['dependencies'][number]): string[] {
  const { name, kind } = dependency;
  if (!name.startsWith(OURS)) {
    const only = ONLY_IN[name];
    return only === undefined || only.includes(crate) ? [] : [`${crate} may not use ${name}`];
  }
  const used = short(name);
  const inTests = kind === 'dev' && (used === 'testkit' || TESTS_USE[crate]?.includes(used));
  const allowed = inTests === true || MAY_USE[crate]?.includes(used) === true;
  return allowed ? [] : [`${crate} may not use ${used}`];
}

/** Each use of a crate that crosses a border of the design. */
export function crossings(packages: readonly Package[]): string[] {
  return packages.flatMap(({ name, dependencies }) => {
    const crate = short(name);
    return MAY_USE[crate] === undefined
      ? [`${name} has no row in tools/gates/layers.ts`]
      : dependencies.flatMap((dependency) => wrongUse(crate, dependency));
  });
}

function isRecord(value: unknown): value is Readonly<Record<string, unknown>> {
  return typeof value === 'object' && value !== null;
}

function isDependency(value: unknown): value is Package['dependencies'][number] {
  return (
    isRecord(value) &&
    typeof value['name'] === 'string' &&
    (value['kind'] === null || typeof value['kind'] === 'string')
  );
}

function isPackage(value: unknown): value is Package {
  return (
    isRecord(value) &&
    typeof value['name'] === 'string' &&
    Array.isArray(value['dependencies']) &&
    value['dependencies'].every(isDependency)
  );
}

/** Reads the answer of `cargo metadata`, and refuses one of another shape. */
export function readPackages(json: string): readonly Package[] {
  const metadata: unknown = JSON.parse(json);
  const packages = isRecord(metadata) ? metadata['packages'] : undefined;
  if (!Array.isArray(packages) || packages.length === 0 || !packages.every(isPackage)) {
    throw new Error('cargo metadata gave an answer of another shape');
  }
  return packages;
}
