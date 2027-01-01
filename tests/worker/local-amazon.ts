import { type ChildProcess, execFileSync, spawn } from 'node:child_process';
import { createHash, createHmac } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import { request as askOverHttps } from 'node:https';
import { createServer as openPort } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout } from 'node:timers/promises';

/** Put there by `npm run setup:amazon`. It is not ours, and only tests run it. */
const PROGRAM = 'target/ministack/bin/ministack';
const TEMPLATE = 'deploy/storage/amazon.yaml';
const REGION = 'us-east-1';

export const hasLocalAmazon = (): boolean => existsSync(PROGRAM);

interface Key {
  readonly id: string;
  readonly secret: string;
}

interface Asked {
  readonly service: string;
  readonly form: Readonly<Record<string, string>>;
}

const sha256 = (text: string): string => createHash('sha256').update(text).digest('hex');
const hmac = (key: string | Buffer, text: string): Buffer =>
  createHmac('sha256', key).update(text).digest();

/** One request as Amazon wants it signed. Only for the services around the storage. */
function signed(
  key: Key,
  host: string,
  { service, form }: Asked,
): [Record<string, string>, string] {
  const body = new URLSearchParams(form).toString();
  const at = new Date(performance.timeOrigin + performance.now()).toISOString();
  const time = at.replaceAll(/[-:]|\.\d+/gu, '');
  const day = time.slice(0, 8);
  const scope = `${day}/${REGION}/${service}/aws4_request`;
  const names = 'content-type;host;x-amz-date';
  const type = 'application/x-www-form-urlencoded';
  const head = `content-type:${type}\nhost:${host}\nx-amz-date:${time}\n`;
  const whole = `POST\n/\n\n${head}\n${names}\n${sha256(body)}`;
  const steps = [day, REGION, service, 'aws4_request'];
  const with_ = steps.reduce<string | Buffer>(
    (last, step) => hmac(last, step),
    `AWS4${key.secret}`,
  );
  const signature = hmac(with_, `AWS4-HMAC-SHA256\n${time}\n${scope}\n${sha256(whole)}`);
  const sign = `Credential=${key.id}/${scope}, SignedHeaders=${names}, Signature=${signature.toString('hex')}`;
  const headers = {
    host,
    'content-type': type,
    'x-amz-date': time,
    authorization: `AWS4-HMAC-SHA256 ${sign}`,
  };
  return [headers, body];
}

const inside = (text: string, tag: string): string =>
  new RegExp(`<${tag}>([^<]*)</${tag}>`, 'u').exec(text)?.[1] ?? '';

const portOf = (server: { address(): unknown }): number => {
  const address = server.address();
  return address instanceof Object && 'port' in address && typeof address.port === 'number'
    ? address.port
    : 0;
};

async function freePort(): Promise<number> {
  const server = openPort();
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const port = portOf(server);
  await new Promise((done) => server.close(done));
  return port;
}

/**
 * Cloudflare's runtime takes no made-up certificate, and the rules of the bucket refuse whoever comes
 * without https. So this stands between them, and changes nothing else.
 */
async function openWay(to: number, ca: Buffer): Promise<Server> {
  const way = createServer((request, response) => {
    const { method, url: path, headers } = request;
    const on = { host: '127.0.0.1', port: to, ca, method, path, headers };
    const there = askOverHttps(on, (answer) => {
      response.writeHead(answer.statusCode ?? 502, answer.headers);
      answer.pipe(response);
    });
    there.on('error', () => response.writeHead(502).end());
    request.pipe(there);
  });
  await new Promise<void>((done) => way.listen(0, '127.0.0.1', done));
  return way;
}

function certificate(folder: string): { cert: string; key: string } {
  const [cert, key] = [join(folder, 'cert.pem'), join(folder, 'key.pem')];
  const names = ['-subj', '/CN=localhost', '-addext', 'subjectAltName=IP:127.0.0.1'];
  const kind = ['-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:P-256', '-nodes', '-days', '2'];
  const files = ['-keyout', key, '-out', cert];
  execFileSync('openssl', ['req', '-x509', ...kind, ...files, ...names], { stdio: 'ignore' });
  return { cert, key };
}

interface Running {
  readonly program: ChildProcess;
  readonly way: Server;
}

async function start(folder: string): Promise<Running> {
  const { cert, key } = certificate(folder);
  const port = await freePort();
  const env = {
    PATH: process.env['PATH'] ?? '',
    HOME: folder,
    TMPDIR: folder,
    BIND_HOST: '127.0.0.1',
    GATEWAY_PORT: String(port),
    AUTH: 'true',
    USE_SSL: '1',
    MINISTACK_SSL_CERT: cert,
    MINISTACK_SSL_KEY: key,
  };
  const program = spawn(PROGRAM, { env, stdio: 'ignore' });
  return { program, way: await openWay(port, readFileSync(cert)) };
}

async function ask(way: Server, key: Key, asked: Asked): Promise<string> {
  const host = `127.0.0.1:${String(portOf(way))}`;
  const [headers, body] = signed(key, host, asked);
  const answer = await globalThis.fetch(`http://${host}/`, { method: 'POST', headers, body });
  const text = await answer.text();
  if (!answer.ok) {
    throw new Error(`${asked.form['Action'] ?? ''}: ${String(answer.status)} ${text}`);
  }
  return text;
}

type Ask = (service: string, form: Readonly<Record<string, string>>) => Promise<string>;

/** As a person does it in the guide: the template, then a key for the user that it made. */
async function setUp(asks: Ask): Promise<Readonly<Record<string, string>>> {
  const StackName = 'openmind-copy';
  const Version = '2010-05-15';
  await asks('cloudformation', {
    Action: 'CreateStack',
    Version,
    StackName,
    TemplateBody: readFileSync(TEMPLATE, 'utf8'),
    'Parameters.member.1.ParameterKey': 'Email',
    'Parameters.member.1.ParameterValue': 'owner@example.com',
    'Capabilities.member.1': 'CAPABILITY_IAM',
  });
  const look = async () =>
    await asks('cloudformation', { Action: 'DescribeStacks', Version, StackName });
  let stack = await look();
  for (
    let tries = 0;
    inside(stack, 'StackStatus') === 'CREATE_IN_PROGRESS' && tries < 60;
    tries += 1
  ) {
    await setTimeout(500);
    stack = await look();
  }
  if (inside(stack, 'StackStatus') !== 'CREATE_COMPLETE') {
    throw new Error(`The template did not go through: ${stack}`);
  }
  const outputs = new Map(
    stack.split('<OutputKey>').map((part) => [part.split('<')[0], inside(part, 'OutputValue')]),
  );
  const UserName = outputs.get('UserName') ?? '';
  const key = await asks('iam', { Action: 'CreateAccessKey', Version: '2010-05-08', UserName });
  return {
    LEDGER_BUCKET: outputs.get('BucketName') ?? '',
    LEDGER_REGION: outputs.get('Region') ?? '',
    LEDGER_KEY_ID: inside(key, 'AccessKeyId'),
    LEDGER_KEY: inside(key, 'SecretAccessKey'),
  };
}

async function isReady(asks: Ask): Promise<void> {
  const who = { Action: 'GetCallerIdentity', Version: '2011-06-15' };
  for (let tries = 0; ; tries += 1) {
    try {
      await asks('sts', who);
      return;
    } catch (fault) {
      if (tries > 60) {
        throw fault;
      }
      await setTimeout(500);
    }
  }
}

/** A copy of Amazon on this computer, with the bucket from our template in it. */
export async function openLocalAmazon() {
  const folder = mkdtempSync(join(tmpdir(), 'local-amazon-'));
  const { program, way } = await start(folder);
  const close = () => {
    // It has nothing worth saving, and takes its time when it is asked to stop.
    program.kill('SIGKILL');
    way.closeAllConnections();
    way.close();
    rmSync(folder, { recursive: true, force: true });
  };
  try {
    const owner = { id: 'test', secret: 'test' };
    const asks: Ask = async (service, form) => await ask(way, owner, { service, form });
    await isReady(asks);
    const settings = await setUp(asks);
    const LEDGER_ENDPOINT = `http://127.0.0.1:${String(portOf(way))}`;
    return { vars: { ...settings, LEDGER_ENDPOINT }, close };
  } catch (fault) {
    close();
    throw fault;
  }
}
