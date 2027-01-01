// What the public lists say about the packages in our lock files, against docs/package-exceptions.md.

/** One entry of a public list that names a package we use. */
export interface Finding {
  /** The name of the entry, such as `GHSA-…` or `RUSTSEC-…`. For a version taken back: `yanked 1.2.3`. */
  readonly id: string;
  readonly name: string;
  readonly severity: string;
  readonly title: string;
}
interface Exception {
  readonly id: string;
  readonly name: string;
  readonly until: string;
}

/** Nobody looks again at what is excused for longer. */
export const LONGEST_DAYS = 180;
const DAY_MS = 86_400_000;
const ROW = /^\| `([^`]*)` \| `([^`]*)` \| ([^|]*) \| ([^|]*) \|$/;

type Fields = Readonly<Record<string, unknown>>;
const isFields = (value: unknown): value is Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
const fields = (value: unknown): Fields => (isFields(value) ? value : {});
const text = (value: unknown): string => (typeof value === 'string' ? value : '');

/** An answer in another form is no answer: it must never look like "nothing found". */
function must<T>(value: T | undefined, tool: string): T {
  if (value === undefined) {
    throw new Error(`${tool} gave no answer that can be read`);
  }
  return value;
}
const part = (value: unknown, tool: string): Fields =>
  must(isFields(value) ? value : undefined, tool);
const items = (value: unknown, tool: string): readonly unknown[] =>
  must(Array.isArray(value) ? value : undefined, tool);

/** Two packages that depend on the same bad one name it twice. */
const once = (found: readonly Finding[]): Finding[] => [
  ...new Map(found.map((one) => [`${one.id} ${one.name}`, one])).values(),
];

/** Reads `npm audit --json`. A `via` that is only a name points to another entry of the same answer. */
export function fromNpm(json: string): Finding[] {
  const answer = part(JSON.parse(json), 'npm audit');
  if (!isFields(answer['vulnerabilities'])) {
    throw new Error(`npm audit gave no answer: ${text(answer['message'])}`);
  }
  const packages = answer['vulnerabilities'];
  const viaOf = (name: string) =>
    Object.hasOwn(packages, name) ? items(fields(packages[name])['via'], 'npm audit') : [];
  const isExplained = (name: string, seen: readonly string[] = []): boolean =>
    viaOf(name).some(
      (via) =>
        isFields(via) || (!seen.includes(text(via)) && isExplained(text(via), [...seen, name])),
    );
  if (!Object.keys(packages).every((name) => isExplained(name))) {
    throw new Error('npm audit names a package without saying what is wrong with it');
  }
  const causes = Object.keys(packages).flatMap(viaOf);
  const found = causes.filter(isFields).map((via) => ({
    id: text(via['url']).split('/').at(-1) ?? '',
    name: text(via['name']),
    severity: text(via['severity']),
    title: text(via['title']),
  }));
  return once(found);
}

const fromCrate = (kind: string, entry: unknown): Finding => {
  const { package: crate, advisory } = fields(entry);
  const version = text(fields(crate)['version']);
  return {
    id: text(fields(advisory)['id']) || `${kind} ${version}`,
    name: text(fields(crate)['name']),
    severity: kind,
    title: text(fields(advisory)['title']) || `${version} was taken back`,
  };
};

/**
 * Reads `cargo audit --json`. That nobody looks after a crate any more is no vulnerability, so
 * `unmaintained` is left out. Whatever else the list warns of counts.
 */
export function fromCargo(json: string): Finding[] {
  const answer = part(JSON.parse(json), 'cargo audit');
  if (fields(answer['lockfile'])['dependency-count'] === 0) {
    throw new Error('cargo audit saw no packages');
  }
  const bad = items(part(answer['vulnerabilities'], 'cargo audit')['list'], 'cargo audit');
  const warned = Object.entries(part(answer['warnings'], 'cargo audit'))
    .filter(([kind]) => kind !== 'unmaintained')
    .flatMap(([kind, list]) => items(list, 'cargo audit').map((one) => fromCrate(kind, one)));
  return once([...bad.map((one) => fromCrate('vulnerability', one)), ...warned]);
}

const time = (day: string): number =>
  /^\d{4}-\d\d-\d\d$/.test(day) ? Date.parse(`${day}T00:00:00Z`) : Number.NaN;

/** Why a row can't count, or nothing. `today` is a day such as 2026-01-31, and the last day still counts. */
function refused(until: string, why: string, today: string): string | undefined {
  const days = (time(until) - time(today)) / DAY_MS;
  if (Number.isNaN(days)) {
    return 'has no last day such as 2026-01-31';
  }
  if (why.trim() === '') {
    return 'has no reason';
  }
  if (days < 0) {
    return `ended on ${until}`;
  }
  return days > LONGEST_DAYS ? `runs for more than ${String(LONGEST_DAYS)} days` : undefined;
}

interface Table {
  readonly valid: readonly Exception[];
  readonly problems: readonly string[];
}

function readTable(list: string, today: string): Table {
  const rows = list.split('\n').filter((line) => line.startsWith('| `'));
  const read = rows.map((line) => {
    const [, id = '', name = '', until = '', why = ''] = ROW.exec(line) ?? [];
    const problem = id === '' ? 'can not be read' : refused(until.trim(), why, today);
    return { id, name, until, line, problem };
  });
  return {
    valid: read.filter(({ problem }) => problem === undefined),
    problems: read
      .filter(({ problem }) => problem !== undefined)
      .map(({ id, line, problem = '' }) => `the exception ${id === '' ? line : id} ${problem}`),
  };
}

export interface Outcome {
  /** Findings without an exception that counts. They are not printed where everybody can read. */
  readonly open: readonly Finding[];
  /** What is wrong with the list of exceptions itself. */
  readonly rows: readonly string[];
}

export function compare(found: readonly Finding[], list: string, today: string): Outcome {
  const { valid, problems } = readTable(list, today);
  const same = (row: Exception, one: Finding) => row.id === one.id && row.name === one.name;
  const unused = valid.filter((row) => !found.some((one) => same(row, one)));
  return {
    open: found.filter((one) => !valid.some((row) => same(row, one))),
    rows: [
      ...problems,
      ...unused.map(({ id, name }) => `the exception ${id} for ${name} is no longer needed`),
    ],
  };
}

/** The lines to print. In public only how many there are: a log is no place to describe an open hole. */
export function lines({ open, rows }: Outcome, inPublic: boolean): string[] {
  if (inPublic && open.length > 0) {
    return [
      ...rows,
      `${String(open.length)} without an exception. To see them: npm run check:packages`,
    ];
  }
  return [
    ...rows,
    ...open.map(({ id, name, severity, title }) => `${name}: ${id} (${severity}) ${title}`),
  ];
}
