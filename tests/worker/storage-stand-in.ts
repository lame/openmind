import { createHash } from 'node:crypto';
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http';

interface Kept {
  readonly bytes: Buffer;
  readonly mode: string;
  readonly until: string;
  readonly version: string;
  readonly at: string;
}

interface Shelves {
  readonly kept: Map<string, Kept>;
  /** What was marked as replaced. Each can still be read by its version. */
  readonly marked: [string, Kept][];
}

interface Said {
  readonly status: number;
  readonly body?: string | Buffer;
}

const BUCKET = '/changes-of-harbour/';

const said = (request: IncomingMessage, name: string): string => {
  const value = request.headers[name];
  return typeof value === 'string' ? value : '';
};

const isWhole = (request: IncomingMessage, bytes: Buffer): boolean =>
  said(request, 'x-amz-checksum-sha256') === createHash('sha256').update(bytes).digest('base64');

const inside = (text: string, tag: string): string[] =>
  Array.from(
    text.matchAll(new RegExp(`<${tag}>([^<]*)</${tag}>`, 'gu')),
    ([, found]) => found ?? '',
  );

let versions = 0;
const newVersion = (): string => {
  versions += 1;
  return `v${String(versions)}`;
};

const LONGEST_LOCK_MS = 91 * 86_400_000;

const isTooLong = (until: string): boolean =>
  Date.parse(until) - performance.timeOrigin - performance.now() > LONGEST_LOCK_MS;

const isLockedWell = (request: IncomingMessage): boolean =>
  said(request, 'x-amz-object-lock-mode') === 'COMPLIANCE' &&
  !isTooLong(said(request, 'x-amz-object-lock-retain-until-date'));

const LIFECYCLE = `<LifecycleConfiguration><Rule><ID>marked</ID><Filter><Prefix></Prefix></Filter><Status>Enabled</Status><NoncurrentVersionExpiration><NoncurrentDays>90</NoncurrentDays></NoncurrentVersionExpiration></Rule><Rule><ID>marks</ID><Filter><Prefix></Prefix></Filter><Status>Enabled</Status><Expiration><ExpiredObjectDeleteMarker>true</ExpiredObjectDeleteMarker></Expiration></Rule></LifecycleConfiguration>`;

function put(kept: Map<string, Kept>, request: IncomingMessage, file: [string, Buffer]): number {
  const [name, bytes] = file;
  if (!isWhole(request, bytes)) {
    return 400;
  }
  // These are the rules of the bucket in `deploy/storage/amazon.yaml`.
  if (said(request, 'if-none-match') !== '*' || !isLockedWell(request)) {
    return 403;
  }
  if (kept.has(name)) {
    return 412;
  }
  const mode = said(request, 'x-amz-object-lock-mode');
  const until = said(request, 'x-amz-object-lock-retain-until-date');
  const at = new Date(performance.timeOrigin + performance.now()).toISOString();
  kept.set(name, { bytes, mode, until, version: newVersion(), at });
  return 200;
}

function list(kept: ReadonlyMap<string, Kept>, url: URL): string {
  const start = url.searchParams.get('prefix') ?? '';
  const after = url.searchParams.get('start-after') ?? '';
  const names = [...kept.keys()].filter((name) => name.startsWith(start) && name > after);
  const each = names.sort().map((name) => `<Contents><Key>${name}</Key></Contents>`);
  return `<?xml version="1.0"?><ListBucketResult>${each.join('')}</ListBucketResult>`;
}

/** Every writing of each name, also of those that are marked. */
function listVersions({ kept, marked }: Shelves, url: URL): string {
  const start = url.searchParams.get('prefix') ?? '';
  const after = url.searchParams.get('key-marker') ?? '';
  const all = [...kept, ...marked].filter(([name]) => name.startsWith(start) && name > after);
  const each = all.map(
    ([name, { version, at }]) =>
      `<Version><Key>${name}</Key><VersionId>${version}</VersionId><LastModified>${at}</LastModified></Version>`,
  );
  const marks = marked
    .filter(([name]) => name.startsWith(start) && name > after)
    .map(
      ([name, { version }]) =>
        `<DeleteMarker><Key>${name}</Key><VersionId>mark-of-${version}</VersionId></DeleteMarker>`,
    );
  const both = [...each, ...marks].join('');
  return `<?xml version="1.0"?><ListVersionsResult>${both}</ListVersionsResult>`;
}

function mark({ kept, marked }: Shelves, body: string): Said {
  // A version in it would mean to remove a file for good.
  if (body.includes('VersionId')) {
    return { status: 403 };
  }
  for (const name of inside(body, 'Key')) {
    const file = kept.get(name);
    if (file !== undefined) {
      marked.push([name, file]);
      kept.delete(name);
    }
  }
  return { status: 200, body: '<DeleteResult></DeleteResult>' };
}

function lock(kept: Map<string, Kept>, name: string, body: string): Said {
  const [file, until] = [kept.get(name), inside(body, 'RetainUntilDate')[0]];
  if (file === undefined || until === undefined) {
    return { status: 404 };
  }
  if (until < file.until || isTooLong(until)) {
    return { status: 403, body: '<Error><Code>AccessDenied</Code></Error>' };
  }
  kept.set(name, { ...file, until });
  return { status: 200 };
}

function read({ kept, marked }: Shelves, name: string, version: string | null): Said {
  const all = [...kept, ...marked].filter(([one]) => one === name).map(([, file]) => file);
  const found = version === null ? kept.get(name) : all.find((file) => file.version === version);
  return found === undefined ? { status: 404 } : { status: 200, body: found.bytes };
}

function change(
  shelves: Shelves,
  request: IncomingMessage,
  [name, url, body]: [string, URL, Buffer],
) {
  if (request.method === 'DELETE') {
    return { status: 403 };
  }
  const isPlain = !url.searchParams.has('delete') && !url.searchParams.has('retention');
  if (isPlain) {
    return { status: put(shelves.kept, request, [name, body]) };
  }
  if (!isWhole(request, body)) {
    return { status: 400 };
  }
  return request.method === 'POST'
    ? mark(shelves, body.toString())
    : lock(shelves.kept, name, body.toString());
}

function answer(shelves: Shelves, request: IncomingMessage, body: Buffer): Said {
  if (!said(request, 'authorization').startsWith('AWS4-HMAC-SHA256 Credential=made-up-id/')) {
    return { status: 403, body: '<Error><Code>AccessDenied</Code></Error>' };
  }
  const url = new URL(request.url ?? '/', 'http://storage.test');
  const name = decodeURIComponent(url.pathname.slice(BUCKET.length));
  if (request.method !== 'GET') {
    return change(shelves, request, [name, url, body]);
  }
  if (name !== '') {
    return read(shelves, name, url.searchParams.get('versionId'));
  }
  if (url.searchParams.has('lifecycle')) {
    return { status: 200, body: LIFECYCLE };
  }
  const isOfVersions = url.searchParams.has('versions');
  return { status: 200, body: isOfVersions ? listVersions(shelves, url) : list(shelves.kept, url) };
}

/** Stands in for storage that speaks Amazon's language. It takes each name once, and only locked. */
export async function openStorage() {
  const kept = new Map<string, Kept>();
  const marked: [string, Kept][] = [];
  const asked: string[] = [];
  let isDown = false;
  const server = createServer((request, response: ServerResponse) => {
    const parts: Buffer[] = [];
    request.on('data', (part: Buffer) => parts.push(part));
    request.on('end', () => {
      asked.push(request.method ?? '');
      const { status, body } = isDown
        ? { status: 503, body: '<Error><Code>SlowDown</Code></Error>' }
        : answer({ kept, marked }, request, Buffer.concat(parts));
      response.writeHead(status).end(body);
    });
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const address = server.address();
  const port = address instanceof Object ? address.port : 0;
  return {
    vars: {
      LEDGER_BUCKET: 'changes-of-harbour',
      LEDGER_REGION: 'us-east-1',
      LEDGER_KEY_ID: 'made-up-id',
      LEDGER_KEY: 'only-for-tests',
      LEDGER_ENDPOINT: `http://127.0.0.1:${String(port)}`,
    },
    kept,
    marked,
    asked,
    fails: (yes: boolean) => {
      isDown = yes;
    },
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}

export type FakeStorage = Awaited<ReturnType<typeof openStorage>>;
