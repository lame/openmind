import type { Browser, Shown, Visit } from '../check/browser.ts';
import { type Facts, factsOf } from '../check/facts.ts';
import * as rules from '../check/rules.ts';
import { type Call, type Command, note, print } from '../command.ts';
import { EXIT, type Exit, Failure, usage } from '../failure.ts';
import { type Fields, fieldsOf, isFields, isList, parse } from '../json.ts';
import { ask } from '../net.ts';

/** Of an Openmind almost surely, and what many others have too. */
const SURE = /https?:\/\/[^/\s"'`<>\\]+\/(?:sdk\/v1\.js|pay\/box|developers\/studio\.json)/g;
const MAYBE = /https?:\/\/[^/\s"'`<>\\]+\/api\/v1\//g;
const MOST = 5;

/** Where the pages may have an Openmind, the likely ones first. Its own policy may block it. */
function instancesIn(all: readonly Visit[]): readonly string[] {
  const texts = all.flatMap(({ asked, sources }) => [...asked, ...sources.map(({ text }) => text)]);
  const found = [SURE, MAYBE].flatMap((kind) => texts.flatMap((text) => text.match(kind) ?? []));
  return [...new Set(found.flatMap((address) => URL.parse(address)?.origin ?? []))].slice(0, MOST);
}

function addressOf(word: string): string {
  const address = URL.parse(word.includes('://') ? word : `https://${word}`);
  if (address === null || !['http:', 'https:'].includes(address.protocol)) {
    throw usage(`${word} is no address of a page.`);
  }
  return address.href;
}

async function read(call: Call, address: string, headers: Record<string, string> = {}) {
  const answer = await ask(call.world, address, { method: 'GET', headers });
  return answer.status === 200 ? fieldsOf(parse(answer.body)) : {};
}

const SNAPSHOT = '/api/v1/public/snapshot';
const isSnapshot = (said: Fields) => isFields(said['facts']) && isList(said['schedules']);

interface Studio {
  readonly address: string;
  readonly facts: Facts;
}

async function named(call: Call, address: string): Promise<Studio> {
  const said = await read(call, address + SNAPSHOT);
  if (!isSnapshot(said)) {
    throw new Failure(EXIT.usage, 'not_openmind', `${address} is no Openmind.`);
  }
  return { address, facts: factsOf(said) };
}

/** The first that answers as an Openmind does. */
async function searched(call: Call, all: readonly Visit[]): Promise<Studio | null> {
  for (const address of instancesIn(all)) {
    const asked = await call.world
      .ask(address + SNAPSHOT, { method: 'GET' })
      .catch(() => ({ status: 0, body: '' }));
    const said = asked.status === 200 ? fieldsOf(parse(asked.body)) : {};
    if (isSnapshot(said)) {
      return { address, facts: factsOf(said) };
    }
  }
  return null;
}

async function listed(call: Call, instance: string, page: string) {
  const { origin } = new URL(page);
  if (origin === instance) {
    return [];
  }
  if (!origin.startsWith('https:')) {
    note(call, `${origin} can't be listed, so nobody can sign in there. Check the https one too.`);
    return [];
  }
  const here = await read(call, `${instance}/api/v1/public/sites/here`, { Origin: origin });
  const asks = new URLSearchParams({ name: 'Website', origin, sign_in: '1', payment: '1' });
  const seen = `${origin} is not listed, so nobody can sign in or pay there.`;
  const expected = `The owner opens this and agrees: ${instance}/settings/websites?${asks}`;
  return here['listed'] !== false
    ? []
    : [{ rule: 'website_listed', where: origin, seen, expected } satisfies rules.Finding];
}

/** What can be said of one page, once we know the studio. */
async function about(visit: Visit, { address, facts }: Studio) {
  const names = [...facts.priced, ...facts.timed].flatMap((one) => one.names);
  const shown: Shown = await visit.look([...new Set(names)]);
  return [
    ...rules.policies(visit, shown, address),
    ...rules.calls(visit, address),
    ...rules.prices(shown.spots, facts),
    ...rules.times(shown.spots, facts),
    ...rules.told(shown, facts),
    ...rules.cards(shown),
  ];
}

const unread = (visit: Visit, failure: unknown): readonly rules.Finding[] =>
  rules.loads({ ...visit, failed: failure instanceof Error ? failure.message : String(failure) });

const missing = (visit: Visit): rules.Finding => ({
  rule: 'uses_openmind',
  where: visit.address,
  seen: 'Nothing on this page comes from an Openmind.',
  expected: 'A page that loads the SDK. Or name the studio with --openmind.',
});

async function visits(browser: Browser, pages: readonly string[]): Promise<readonly Visit[]> {
  const all: Visit[] = [];
  for (const page of pages) {
    all.push(await browser.visit(page));
  }
  return all;
}

async function findings(call: Call, browser: Browser, pages: readonly string[]) {
  const all = await visits(browser, pages);
  const own = call.options.get('openmind');
  const studio =
    own === undefined
      ? await searched(call, all)
      : await named(call, new URL(addressOf(own)).origin);
  const list = all.flatMap((visit) => [
    ...rules.loads(visit),
    ...rules.secrets(visit),
    ...rules.reached(visit),
  ]);
  const there = all.filter(({ failed }) => failed === null);
  if (studio === null) {
    return { instance: null, list: [...list, ...there.map(missing)] };
  }
  for (const visit of there) {
    list.push(...(await about(visit, studio).catch((why: unknown) => unread(visit, why))));
  }
  for (const page of new Set(there.map(({ address }) => new URL(address).origin))) {
    list.push(...(await listed(call, studio.address, page)));
  }
  return { instance: studio.address, list };
}

async function check(call: Call): Promise<Exit> {
  const pages = call.words.map(addressOf);
  if (pages.length === 0) {
    throw usage('This takes the address of a page, or of several.');
  }
  const browser = await call.world.openBrowser(call.options.get('browser'));
  try {
    const { instance, list } = await findings(call, browser, pages);
    const guide = instance === null ? null : `${instance}/developers/sites.md`;
    // Two pages often share what is wrong.
    const items = [...new Map(list.map((one) => [JSON.stringify(one), one])).values()];
    const answer: Fields = {
      openmind: instance,
      pages,
      findings: items.map((one) => ({ ...one })),
    };
    print(call, { ...answer, looked_for: rules.RULES, guide });
    note(
      call,
      items.length === 0
        ? 'Nothing is wrong with what these pages show at first. Nothing was pressed: try booking and paying yourself.'
        : `${items.length} to correct. The guide says how: ${guide ?? 'the studio has it at /developers/sites.md'}`,
    );
    return items.length === 0 ? EXIT.done : EXIT.refused;
  } finally {
    await browser.close();
  }
}

export const checkSite: Command = {
  name: 'check-site',
  takes: '<address>...',
  about:
    'Opens pages of a website in a browser, and says what is wrong with them. It needs no sign-in, and presses nothing.',
  options: [
    {
      name: 'openmind',
      value: '<address>',
      about: 'The studio. Otherwise the one that the page loads',
    },
    {
      name: 'browser',
      value: '<path>',
      about: 'Chrome, Chromium or Edge. Otherwise CHROME_PATH, or the one installed here',
    },
  ],
  run: check,
};
