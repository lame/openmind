import { createServer, type IncomingHttpHeaders } from 'node:http';
import { at } from './studio.ts';

interface Heard {
  readonly path: string;
  readonly headers: IncomingHttpHeaders;
  readonly body: string;
}

const listAt = (value: unknown, ...path: readonly (string | number)[]): readonly unknown[] => {
  const list = at(value, path);
  return Array.isArray(list) ? list : [];
};

const WELL = { status: 200, text: '{}' };

/** What an OpenTelemetry attribute says: `service.name` of a resource, for example. */
export const said = (part: unknown, name: string): unknown => {
  const found = listAt(part, 'attributes').find((each) => at(each, ['key']) === name);
  return at(found, ['value', 'stringValue']) ?? at(found, ['value', 'intValue']);
};

/** Stands in for any receiver of OpenTelemetry over HTTP. `answer`: `null` if it never does. */
export async function openReceiver(answer: { status: number; text: string } | null = WELL) {
  const heard: Heard[] = [];
  const server = createServer((request, response) => {
    const parts: Buffer[] = [];
    request.on('data', (part: Buffer) => parts.push(part));
    request.on('end', () => {
      const body = Buffer.concat(parts).toString('utf8');
      heard.push({ path: request.url ?? '', headers: request.headers, body });
      if (answer !== null) {
        response.writeHead(answer.status, { 'Content-Type': 'application/json' }).end(answer.text);
      }
    });
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const address = server.address();
  const port = address instanceof Object ? address.port : 0;
  const all = (path: string, outer: string, inner: string, last: string): readonly unknown[] =>
    heard
      .filter((each) => each.path === path)
      .flatMap((each) => listAt(JSON.parse(each.body), outer))
      .flatMap((resource) => listAt(resource, inner))
      .flatMap((scope) => listAt(scope, last));
  return {
    vars: {
      OTEL_EXPORTER_OTLP_ENDPOINT: `http://127.0.0.1:${String(port)}`,
      OTEL_EXPORTER_OTLP_HEADERS: 'authorization=Bearer%20only-for-tests',
      OTEL_SERVICE_NAME: 'harbour',
      RELEASE: '0.1.0',
    },
    heard: (): readonly Heard[] => heard,
    spans: () => all('/v1/traces', 'resourceSpans', 'scopeSpans', 'spans'),
    records: () => all('/v1/logs', 'resourceLogs', 'scopeLogs', 'logRecords'),
    gauges: () => all('/v1/metrics', 'resourceMetrics', 'scopeMetrics', 'metrics'),
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}

export type FakeReceiver = Awaited<ReturnType<typeof openReceiver>>;
