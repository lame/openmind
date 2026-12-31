import { existsSync, readdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { openChrome, findChrome } from './chrome.ts';
import type { Browser } from './browser.ts';

const PAGE = `<!doctype html><title>A studio</title>
<style>.card { cursor: pointer } .old { text-decoration: line-through }</style>
<ul><li id="a"><b>Ten visits</b> <s>$180</s> <span>$150</span></li></ul>
<p id="b">Flow <time datetime="2027-01-05T14:30:00Z"></time></p>
<p hidden>Ten visits $1</p>
<p id="c">One visit <i class="old">$30</i> <b>$15<sup>50</sup></b></p>
<p id="d">Flowing <time datetime="x">1:00</time></p>
<form id="e"><input name="id"></form>
<ul><li>Another</li></ul><div>Open 7:00 AM <ul><li id="f">A year</li></ul></div>
<own-part></own-part>
<div role="toolbar"><span role="button" tabindex="-1">Later</span></div>
<div role="button" aria-disabled="true">Not now</div><div class="card" id="shade"></div>
<div class="card" id="mouse">Book</div>
<div class="card" id="look">Not pressed</div>
<div class="card" id="link"><a href="/more">More</a></div>
<div role="button" tabindex="0">Fine</div><div role="button" id="role">Not fine</div>
<label>Card number <input name="n" autocomplete="cc-number"></label>
<iframe srcdoc="<input id=inner name=cvc>"></iframe>
<script type="application/ld+json">{"@type":"Event"}</script>
<script src="/own.js"></script>`;
const SCRIPT = `const part = document.querySelector('own-part').attachShadow({ mode: 'open' });
part.innerHTML = '<p>Within <b>$9</b></p><input id=deep name=cvv>';
document.querySelector('#d time').replaceChildren('9', ':', '30', ' AM');
const late = Promise.reject(new Error('in time'));
setTimeout(() => late.catch(() => {}), 100);
alert('Hello');
document.querySelector('time').textContent =
  new Date('2027-01-05T14:30:00Z').toLocaleTimeString('en-US');
document.querySelector('#mouse').addEventListener('click', () => {});
fetch('/refused');
throw new Error('of the page');`;

const answers: Record<string, readonly [number, string, string]> = {
  '/': [200, 'text/html', PAGE],
  '/own.js': [200, 'text/javascript', SCRIPT],
  '/busy': [200, 'text/html', '<script>for (;;) {}</script>'],
  '/blocked': [200, 'text/html', '<script src="http://localhost:1/a.js"></script>'],
  '/refused': [403, 'application/json', '{"code":"origin_not_listed"}'],
};
const server = createServer((asked, reply) => {
  if (asked.url === '/silent') {
    return;
  }
  const [status, type, body] = answers[asked.url ?? ''] ?? [404, 'text/plain', 'nothing'];
  reply.writeHead(status, {
    'Content-Type': type,
    'Content-Security-Policy': asked.url === '/blocked' ? "script-src 'self'" : "frame-src 'self'",
  });
  reply.end(body);
});
// GitHub's machines have Chrome. Elsewhere CHROME_PATH says where one is.
const path = findChrome(undefined) ?? findChrome('/opt/pw-browsers/chromium');
let browser: Browser;
let address = '';
beforeAll(async () => {
  await new Promise<void>((resolve) => {
    server.listen(0, '127.0.0.1', resolve);
  });
  const bound = server.address();
  address = `http://127.0.0.1:${typeof bound === 'object' ? bound?.port : ''}/`;
  if (path !== null) {
    browser = await openChrome(path);
  }
});
afterAll(async () => {
  server.close();
  server.closeAllConnections();
  if (path !== null) {
    await browser.close();
  }
});

it.skipIf(path === null)('sees a page as a visitor from far away does', async () => {
  const visit = await browser.visit(address);
  expect(visit).toMatchObject({ address, failed: null, policies: ["frame-src 'self'"] });
  expect(visit.errors).toEqual(['Error: of the page']);
  expect(visit.sources.map((one) => one.address)).toEqual([address, `${address}own.js`]);
  expect(visit.sources[1]?.text).toBe(SCRIPT);
  expect(visit.refused).toContainEqual({
    address: `${address}refused`,
    status: 403,
    body: '{"code":"origin_not_listed"}',
  });
  expect(visit.unreachable).toEqual(['#mouse', '#role']);

  const shown = await visit.look([
    'Ten visits',
    'Flow',
    'One visit',
    'A year',
    'Within',
    'Flowing',
  ]);
  expect(shown.spots.map(({ around }) => around.at(-1)?.text)).toEqual([
    ...['Ten visits $150', 'Flow 8:00:00 PM', 'One visit $15.50'],
    // Nothing beyond its own row.
    ...['A year', 'Within $9', 'Flowing 9:30 AM'],
  ]);
  expect(shown.spots[0]).toMatchObject({ name: 'Ten visits', where: '#a > b' });
  expect(shown.spots[1]?.around[0]?.times).toEqual(['2027-01-05T14:30:00Z']);
  expect(shown.fields.map(({ where }) => where)).toEqual([
    ...['#e > input', 'html > body > label > input'],
    ...['#deep', '#inner'],
  ]);
  expect(shown.told).toEqual(['{"@type":"Event"}']);
});

it.skipIf(path === null)('says why a page does not come', async () => {
  expect(await browser.visit(`${address}none`)).toMatchObject({ failed: 'it answers 404' });
  const nobody = await browser.visit('http://127.0.0.1:1/');
  expect(nobody).toMatchObject({ address: 'http://127.0.0.1:1/' });
  expect(nobody.failed).toMatch(/^net::ERR_/);
});

it.skipIf(path === null)('knows what the policy of the page kept away', async () => {
  const { blocked } = await browser.visit(`${address}blocked`);
  expect(blocked).toEqual([{ kind: 'Script', address: 'http://localhost:1/a.js' }]);
});

it.skipIf(path === null)(
  'waits for no page without end',
  async () => {
    const hasty = await openChrome(path ?? '', 3_000);
    for (const page of ['silent', 'busy']) {
      const { failed } = await hasty.visit(address + page);
      expect(failed, page).toMatch(/^it does not answer/);
    }
    await hasty.close();
  },
  60_000,
);

const folders = () => readdirSync(tmpdir()).filter((name) => name.startsWith('openmind-check-'));

it('says that a browser does not start, and leaves nothing behind', async () => {
  const before = folders();
  // A Mac has it in another folder, and no file with the name of the computer.
  const ends = ['/bin/false', '/usr/bin/false'].find((path) => existsSync(path)) ?? '';
  await expect(openChrome(ends)).rejects.toThrow('it ended by itself');
  await expect(openChrome('/etc/hosts')).rejects.toThrow(/EACCES/);
  expect(folders()).toEqual(before);
});
