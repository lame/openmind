import { test as base, type Page } from '@playwright/test';
import { aFutureDay, classOn, makeService } from '../worker/journeys/cast.ts';
import { serveForBrowsers } from '../worker/server.ts';
import { at, codeNow, type Owner, openStudio, textAt } from '../worker/studio.ts';
import { type Hands, keyboard, mouse, touch } from './hands.ts';

/** A try-out studio with a class that has to be paid first, and ten visits to pay it with. */
export interface Studio {
  readonly origin: string;
  /** For the pages that take one, such as the tag at the desk. */
  readonly id: string;
  /** When its classes are. */
  readonly day: string;
  /** The newest code in the mail of this address that was not read before. */
  readonly codeFor: (email: string) => Promise<string>;
  readonly owner: {
    readonly email: string;
    readonly nextCode: () => string;
    /** Of the browser in which the studio was set up. */
    readonly cookie: () => string;
  };
}

type Server = ReturnType<typeof serveForBrowsers>;

async function furnish(owner: Owner, day: string): Promise<string> {
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  await owner.post('/api/v1/studios/open', { studio_id });
  await owner.post('/api/v1/company/go-live', {});
  await owner.post('/api/v1/products/create', {
    terms: { type: 'pack', uses: 10, valid: { starts: 'purchase', lasts: { type: 'forever' } } },
    copy: { en: { name: 'Ten visits' } },
    on_sale: true,
    coverage: [{}],
    price: 15_000,
  });
  const path = '/api/v1/studios/booking-rules';
  const now = await owner.get(`${path}?studio_id=${studio_id}`);
  const before = at(now, ['rules']);
  if (!(before instanceof Object)) {
    throw new Error('no rules for bookings');
  }
  const rules = Object.assign({}, before, { without_pass: 'pay_online', own_check_in: 'on' });
  await owner.post(`${path}/set`, { studio_id, rules, version: at(now, ['version']) });
  const service_id = await makeService(owner, { name: 'Morning flow' });
  await classOn(owner, { studio_id, service_id, day, time: '09:30', capacity: 12 });
  return studio_id;
}

/** Reads the made-up mail of the studio. */
function mailReader(server: Server): Studio['codeFor'] {
  const used = new Set<string>();
  const read = async (email: string): Promise<string | undefined> => {
    const mail = await server.fetch(`/api/try-out/mail?to=${encodeURIComponent(email)}`);
    const found = (await mail.text()).match(/\b\d{4} \d{4}\b/g) ?? [];
    return found.find((one) => !used.has(one));
  };
  return async (email) => {
    let code: string | undefined;
    await base.expect
      .poll(async () => (code = await read(email)), { timeout: 20_000 })
      .toBeDefined();
    used.add(code ?? '');
    return code ?? '';
  };
}

export const test = base.extend<{ hands: Hands; keys: Hands }, { studio: Studio }>({
  studio: [
    // Playwright reads the names of the fixtures from this pattern.
    async ({}, use) => {
      const server = serveForBrowsers('crates/api/wrangler.jsonc', { TRY_OUT: 'yes' });
      const owner = await openStudio(server);
      const day = aFutureDay();
      const id = await furnish(owner, day);
      const { origin, secret } = owner;
      await use({
        origin,
        id,
        day,
        codeFor: mailReader(server),
        owner: {
          email: 'ana@example.com',
          nextCode: () => codeNow(secret, 1),
          cookie: owner.cookie,
        },
      });
      await server.close();
    },
    { scope: 'worker', timeout: 60_000 },
  ],
  baseURL: async ({ studio }, use) => use(studio.origin),
  hands: async ({ hasTouch }, use) => use(hasTouch ? touch : mouse),
  // Nobody tabs through a page on a phone, so there it is the finger again.
  keys: async ({ page, hasTouch }, use) => use(hasTouch ? touch : keyboard(page)),
});

export type { Page };
