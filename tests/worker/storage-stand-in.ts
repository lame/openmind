import { createHash } from 'node:crypto';
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http';

interface Kept {
  readonly bytes: Buffer;
  readonly mode: string;
  readonly until: string;
}

const BUCKET = '/changes-of-harbour/';

const said = (request: IncomingMessage, name: string): string => {
  const value = request.headers[name];
  return typeof value === 'string' ? value : '';
};

function put(kept: Map<string, Kept>, request: IncomingMessage, file: [string, Buffer]): number {
  const [name, bytes] = file;
  const sum = createHash('sha256').update(bytes).digest('base64');
  if (said(request, 'if-none-match') !== '*' || said(request, 'x-amz-checksum-sha256') !== sum) {
    return 400;
  }
  if (kept.has(name)) {
    return 412;
  }
  const mode = said(request, 'x-amz-object-lock-mode');
  kept.set(name, { bytes, mode, until: said(request, 'x-amz-object-lock-retain-until-date') });
  return 200;
}

function list(kept: ReadonlyMap<string, Kept>, url: URL): string {
  const start = url.searchParams.get('prefix') ?? '';
  const after = url.searchParams.get('start-after') ?? '';
  const names = [...kept.keys()].filter((name) => name.startsWith(start) && name > after);
  const each = names.sort().map((name) => `<Contents><Key>${name}</Key></Contents>`);
  return `<?xml version="1.0"?><ListBucketResult>${each.join('')}</ListBucketResult>`;
}

function answer(
  kept: Map<string, Kept>,
  request: IncomingMessage,
  body: Buffer,
): { readonly status: number; readonly body?: string | Buffer } {
  if (!said(request, 'authorization').startsWith('AWS4-HMAC-SHA256 Credential=made-up-id/')) {
    return { status: 403, body: '<Error><Code>AccessDenied</Code></Error>' };
  }
  const url = new URL(request.url ?? '/', 'http://storage.test');
  const name = decodeURIComponent(url.pathname.slice(BUCKET.length));
  if (request.method === 'PUT') {
    return { status: put(kept, request, [name, body]) };
  }
  if (name === '') {
    return { status: 200, body: list(kept, url) };
  }
  const found = kept.get(name);
  return found === undefined ? { status: 404 } : { status: 200, body: found.bytes };
}

/** Stands in for storage that speaks Amazon's language. It takes each name once, and only locked. */
export async function openStorage() {
  const kept = new Map<string, Kept>();
  const asked: string[] = [];
  let isDown = false;
  const server = createServer((request, response: ServerResponse) => {
    const parts: Buffer[] = [];
    request.on('data', (part: Buffer) => parts.push(part));
    request.on('end', () => {
      asked.push(request.method ?? '');
      const { status, body } = isDown
        ? { status: 503, body: '<Error><Code>SlowDown</Code></Error>' }
        : answer(kept, request, Buffer.concat(parts));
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
