import { expect } from '@playwright/test';
import {
  book,
  type Cast,
  classOn,
  dayPlus,
  localDay,
  makeClient,
  makeService,
} from '../worker/journeys/cast.ts';
import { textAt } from '../worker/studio.ts';
import { test } from './team.ts';

// Each screen that only the staff open, as the owner finds it in a studio with something in it. What is
// done there is in staff.test.ts. Here each has to be complete, and everybody has to be able to use it.

const AREAS = {
  'of the day': [
    '/today',
    '/calendar',
    '/private',
    '/courses',
    '/online',
    '/clients',
    '/clients/doubles',
    '/accounts',
    '/account',
  ],
  'of money': [
    '/sell',
    '/sales',
    '/cash',
    '/books',
    '/staff-pay',
    '/reports',
    '/reports?view=stay',
    '/reports?view=sales',
    '/reports?view=instructors',
  ],
  'of the team': [
    '/board',
    '/board?view=week',
    '/board?view=backlog',
    '/board?view=projects',
    '/board?view=timeline',
    '/board?view=closed',
    '/board?view=lists',
    '/hours',
    '/hours?view=team',
    '/hours?view=pay',
    '/videos/manage',
  ],
  'of marketing': [
    '/marketing',
    '/marketing/plans',
    '/marketing/ideas',
    '/marketing/media',
    '/marketing/emails',
    '/marketing/codes',
    '/marketing/friends',
    '/marketing/channels',
    '/marketing/feeds',
    '/marketing/tests',
    '/marketing/flags',
    '/marketing/segments',
    '/marketing/metrics',
  ],
  'of the offer': [
    '/settings/company',
    '/settings/studios',
    '/settings/offer',
    '/settings/private',
    '/settings/rules',
    '/settings/forms',
    '/settings/products',
    '/settings/payments',
    '/settings/texts',
  ],
  'of the settings': [
    '/settings/connections',
    '/settings/team',
    '/settings/clients',
    '/settings/websites',
    '/settings/programs',
    '/settings/import',
    '/settings/export',
    '/settings/moving',
    '/settings/variables',
    '/settings/backups',
  ],
} as const;

/** Lists with nothing in them would hide most of what can be wrong. */
async function furnish({ owner, studio_id, service_id, product_id }: Cast): Promise<void> {
  const today = localDay();
  const person_id = await makeClient(owner, 'Nora', 'nora@example.com');
  await makeClient(owner, 'Nora', 'nora.again@example.com');
  await owner.post('/api/v1/passes/give', { person_id, product_id });
  const when = { day: dayPlus(today, 1), time: '09:30', capacity: 5 };
  const session_id = await classOn(owner, { studio_id, service_id, ...when });
  await book(owner, { studio_id, session_id, person_id });
  await makeService(owner, { name: 'Slow weekend', kind: 'workshop' });
  await owner.post('/api/v1/tags/create', { name: 'Regulars', color: '#336699' });
  const sale = { studio_id, buyer_id: person_id, lines: [{ product_id }] };
  const order_id = textAt(await owner.post('/api/v1/desk/sale/start', sale), 'order_id');
  const payments = [{ with: 'cash', amount: 15_000 }];
  await owner.post('/api/v1/desk/sale/pay', { order_id, payments });

  const project = {
    name: 'New room',
    state: 'open',
    starts_on: today,
    due_on: dayPlus(today, 9),
  };
  const made = await owner.post('/api/v1/projects/create', { studio_id, plan: project });
  const project_id = textAt(made, 'project_id');
  const dates = { starts_on: today, due_on: today };
  // Only what is planned has dates.
  const tasks = { todo: dates, in_progress: dates, backlog: {}, done: {} };
  for (const [state, when] of Object.entries(tasks)) {
    const plan = { title: `Paint, ${state}`, priority: 'high', review: 'not_needed', project_id };
    await owner.post('/api/v1/tasks/create', { studio_id, state, plan: { ...plan, ...when } });
  }

  const lasts = { first_day: today, last_day: dayPlus(today, 7) };
  const goal = { measure: 'bookings', target: 5 };
  const plan = await owner.post('/api/v1/marketing/plans/create', { name: 'May', ...lasts, goal });
  const plan_id = textAt(plan, 'plan_id');
  await owner.post('/api/v1/marketing/ideas/create', { title: 'Show the room', plan_id });
  const channel = {
    name: 'Harbour',
    network: 'facebook',
    link: 'https://www.facebook.com/example',
  };
  const on = textAt(await owner.post('/api/v1/marketing/channels/create', channel), 'channel_id');
  const post = { channel_ids: [on], kind: 'text', body: { text: 'Come in.' }, plan_id };
  await owner.post('/api/v1/marketing/posts/create', post);
  const letters = { en: { subject: 'News', text: 'Hello {name}' } };
  const email = { studio_id, name: 'News', audience: { of: 'company' }, letters };
  await owner.post('/api/v1/marketing/campaigns/create', email);
  const flag = { key: 'new-page', name: 'New page', purpose: 'release', value_kind: 'switch' };
  await owner.post('/api/v1/flags/create', { ...flag, for_sites: false });
}

let isFurnished = false;

for (const [area, paths] of Object.entries(AREAS)) {
  test(`everybody can use the screens ${area}`, async ({ desk, browserName }) => {
    // It measures names, colours and sizes, which the other engines show alike. The journeys run there.
    test.skip(browserName !== 'chromium', 'once for each size is enough');
    const { page, cast, check, sitsDown } = desk;
    if (!isFurnished) {
      await furnish(cast);
      isFurnished = true;
    }
    await sitsDown(cast.owner, '/today');
    for (const path of paths) {
      await test.step(path, async () => {
        // Else a part that comes later would be left out.
        await page.goto(path, { waitUntil: 'networkidle' });
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        // That page always says what moving means.
        const warnings = path === '/settings/moving' ? 1 : 0;
        await expect.soft(page.getByRole('alert'), path).toHaveCount(warnings);
        await check(path);
      });
    }
  });
}
