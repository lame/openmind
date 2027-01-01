import {
  book,
  type Cast,
  classOn,
  dayPlus,
  listAt,
  localDay,
  localTime,
  makeClient,
  makeService,
  publishWaiver,
  soon,
  withQuery,
} from '../worker/journeys/cast.ts';
import { longPicture } from '../worker/picture.ts';
import { numberAt, textAt } from '../worker/studio.ts';

/** What stands for the parts with `$` in `screens.ts`. */
export type Places = Readonly<
  Record<'day' | 'person' | 'teacher' | 'order' | 'set' | 'plan' | 'flag', string>
>;

/** Something in every list: an empty one would hide most of what can be wrong with its screen. */
export async function furnish(cast: Cast): Promise<Places> {
  const day = localDay(soon());
  const people = await ofClients(cast);
  const teacher = await ofTheDay(cast, people.person, day);
  await ofTheTeam(cast, teacher);
  const set = await proposed(cast, day);
  const plan = await ofMarketing(cast, day);
  const flag = await ofFlags(cast);
  await ofSettings(cast);
  return { ...people, day, teacher, set, plan, flag };
}

/** With two records of one person, one who is kept out, and something sold. */
async function ofClients({ owner, studio_id, product_id }: Cast) {
  const person = await makeClient(owner, 'Nell', 'nell@example.com');
  await makeClient(owner, 'Nell', 'nell.again@example.com');
  const kept = await makeClient(owner, 'Kim', 'kim@example.com');
  await owner.strong();
  await owner.post('/api/v1/accounts/block', { person_id: kept, reason: 'Lost the phone' });
  await owner.post('/api/v1/tags/create', { name: 'Regulars', color: '#336699' });
  const sale = { studio_id, buyer_id: person, lines: [{ product_id }] };
  const order = textAt(await owner.post('/api/v1/desk/sale/start', sale), 'order_id');
  const payments = [{ with: 'cash', amount: 15_000 }];
  await owner.post('/api/v1/desk/sale/pay', { order_id: order, payments });
  await owner.post('/api/v1/money/expenses/add', {
    day: localDay(),
    kind: 'rent',
    payee: 'The house',
    amount: 90_000,
    from: 'bank',
  });
  return { person, order };
}

/** A class with someone in it whose teacher asks for a substitute, a course, a webinar and a private session. */
async function ofTheDay(cast: Cast, person_id: string, day: string): Promise<string> {
  const { owner, studio_id, service_id } = cast;
  const tess = await cast.hires('Tess', 'instructor');
  const theo = await cast.hires('Theo', 'instructor');
  const person_ids = [tess.person_id, theo.person_id];
  await owner.post('/api/v1/services/teachers/set', { service_id, person_ids });
  const when = { day, time: localTime(soon()), capacity: 5, instructor_id: tess.person_id };
  const session_id = await classOn(owner, { studio_id, service_id, ...when });
  await book(owner, { studio_id, session_id, person_id });
  await tess.post('/api/v1/substitutes/ask', { studio_id, session_id, note: 'I have a cold' });

  const course = await makeService(owner, { name: 'Six weeks', kind: 'course' });
  const days = [dayPlus(day, 7), dayPlus(day, 14)];
  const plan = { time: '18:00', minutes: 60, capacity: 8 };
  await owner.post('/api/v1/courses/create', {
    studio_id,
    service_id: course,
    days,
    places: 8,
    plan,
  });
  const talk = {
    copy: { en: { title: 'Sleep well', description: 'How to rest' } },
    language: 'en',
    seats: 20,
    // Our own room needs an account at Cloudflare.
    elsewhere: 'https://meet.example.com/sleep',
    when: { type: 'at', day: dayPlus(day, 3), time: '19:00', minutes: 45 },
  };
  await owner.post('/api/v1/live/plan', { studio_id, kind: 'webinar', plan: talk });
  await privately(cast, tess.person_id, day);
  return tess.person_id;
}

/** A private session of an hour with this teacher, who has time all of that day. */
export async function privately({ owner, studio_id }: Cast, teacher: string, day: string) {
  const service_id = await makeService(owner, { name: 'Alone', kind: 'appointment', capacity: 1 });
  const product = await owner.post('/api/v1/products/create', {
    terms: { type: 'drop_in', valid: { starts: 'purchase', lasts: { type: 'forever' } } },
    copy: { en: { name: 'Alone' } },
    on_sale: true,
    coverage: [{ service_id }],
    price: 9_000,
  });
  const option = {
    service_id,
    product_id: textAt(product, 'product_id'),
    copy: { en: { name: '60 minutes' } },
    minutes: 60,
    people_max: 1,
    held_at: 'studio',
    way: 'at_once',
    paid: 'after',
    uses: 1,
    staff: [{ person_id: teacher }],
  };
  await owner.post('/api/v1/appointments/options/create', { option });
  const whose = { studio_id, person_id: teacher };
  const told = await owner.get('/api/v1/appointments/hours', whose);
  const hours = [{ on: { type: 'only', day }, from: '09:00', until: '17:00', open: true }];
  const version = numberAt(told, 'hours_version');
  await owner.post('/api/v1/appointments/hours/set', { ...whose, hours, version });
}

/** A task in each column, hours that somebody worked, and what they get for them. */
async function ofTheTeam({ owner, studio_id }: Cast, person_id: string): Promise<void> {
  const today = localDay();
  const made = await owner.post('/api/v1/projects/create', {
    studio_id,
    plan: { name: 'New room', state: 'open', starts_on: today, due_on: dayPlus(today, 9) },
  });
  const project_id = textAt(made, 'project_id');
  const dates = { starts_on: today, due_on: today };
  const whose = { person_id: owner.person_id };
  // Only what is planned has dates.
  const tasks = { todo: dates, in_progress: dates, backlog: {}, done: {} };
  for (const [state, when] of Object.entries(tasks)) {
    const plan = {
      title: `Paint, ${state}`,
      priority: 'high',
      review: 'not_needed',
      project_id,
      ...whose,
    };
    await owner.post('/api/v1/tasks/create', { studio_id, state, plan: { ...plan, ...when } });
  }
  // The pay period in which both days are, whatever day it is.
  const monday = dayPlus(today, -((new Date(`${today}T12:00:00Z`).getUTCDay() + 6) % 7));
  await owner.post('/api/v1/time-cards/pay-period', {
    studio_id,
    period: { first_monday: monday, weeks: 2 },
  });
  await owner.post('/api/v1/pay/terms/agree', {
    studio_id,
    person_id,
    from: monday,
    terms: { type: 'hourly', rate: 4_500 },
  });
  for (const who of [person_id, owner.person_id]) {
    const plan = { day: today, minutes: 90, note: 'Put up the mirrors' };
    await owner.post('/api/v1/time-cards/lines/save', { studio_id, person_id: who, plan });
  }
  const extra = { day: today, label: 'For the mirrors', amount: 2_500 };
  await owner.post('/api/v1/pay/extras/add', { studio_id, person_id, ...extra });
}

/** An assistant asks for a class, and somebody has to say yes. */
async function proposed(cast: Cast, day: string): Promise<string> {
  const { owner, studio_id, service_id } = cast;
  await owner.strong();
  const scopes = ['read_studio', 'draft', 'edit_schedule'];
  const key = await owner.post('/api/v1/agents/keys/create', { name: 'Helper', scopes, days: 30 });
  const assistant = cast.bearer(textAt(key, 'key'), owner.ip);
  const plan = { time: '07:00', minutes: 60, capacity: 8 };
  const input = { studio_id, service_id, day: dayPlus(day, 2), plan };
  const changes = [{ action: 'create_session', input }];
  const made = await assistant.post('/api/v1/change-sets/propose', {
    title: 'One more class',
    changes,
  });
  return textAt(made, 'change_set_id');
}

async function ofMarketing(cast: Cast, day: string): Promise<string> {
  const { owner, studio_id } = cast;
  const lasts = { first_day: day, last_day: dayPlus(day, 7) };
  const goal = { measure: 'bookings', target: 5 };
  const made = await owner.post('/api/v1/marketing/plans/create', { name: 'May', ...lasts, goal });
  const plan_id = textAt(made, 'plan_id');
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
  const off = { type: 'percent', bps: 1_000 };
  await owner.post('/api/v1/discounts/create', { plan: { code: 'SPRING', off } });
  const link = {
    plan_id,
    target: 'https://www.example.com/prices',
    source: 'instagram',
    medium: 'social',
  };
  await owner.post('/api/v1/marketing/links/create', link);
  await owner.post('/api/v1/marketing/experiments/create', {
    name: 'Which greeting',
    slot: 'home-heading',
    goal: 'schedule_seen',
    goal_days: 7,
    versions: [
      { name: 'As today', is_present: true, share_bps: 5_000 },
      { name: 'Warmer', is_present: false, share_bps: 5_000, content: { heading: 'Come in' } },
    ],
  });
  await cast.raw(withQuery('/api/v1/marketing/media/file', { title: 'Light' }), {
    method: 'POST',
    headers: { cookie: owner.cookie(), Origin: cast.origin },
    body: new Uint8Array(longPicture()),
  });
  const media = await owner.get('/api/v1/marketing/media');
  if (listAt(media, 'items').length !== 1) {
    throw new Error('the picture is not there');
  }
  return plan_id;
}

async function ofFlags({ owner }: Cast): Promise<string> {
  const key = 'new-page';
  const flag = { key, name: 'New page', purpose: 'release', value_kind: 'switch' };
  await owner.post('/api/v1/flags/create', { ...flag, for_sites: false });
  const staff = [{ attribute: 'country', is: 'one_of', values: ['US'] }];
  const segment = { key: 'near', name: 'Who is near', version: 0, rules: [{ all: staff }] };
  await owner.post('/api/v1/flags/segments/save', segment);
  const counting = { type: 'happened', event: 'asked' };
  const measure = { counting, more_is_better: true, hours: 24 };
  await owner.post('/api/v1/flags/metrics/create', { key: 'asked', name: 'Asked', measure });
  return key;
}

async function ofSettings(cast: Cast): Promise<void> {
  const { owner, service_id } = cast;
  await publishWaiver(cast, service_id, 'Taking part');
  await owner.post('/api/v1/sites/create', {
    name: 'Our website',
    origins: ['https://www.example.com'],
    returns: ['https://www.example.com/back'],
    allows: { payment: false, sign_in: true },
  });
  await owner.post('/api/v1/agents/programs/add', {
    name: 'Calendar helper',
    redirect_uris: ['https://helper.example/back'],
  });
}
