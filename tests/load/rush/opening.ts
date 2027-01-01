import { type Owner, openStudio, type Reachable, textAt } from '../../worker/studio.ts';

/** One visit that went through Openmind itself. What it left in the database is the pattern for all others. */
export interface Model {
  readonly studio_id: string;
  readonly service_id: string;
  readonly product_id: string;
  readonly person_id: string;
  readonly order_id: string;
  readonly session_id: string;
  readonly booking_id: string;
  /** Of a pass, in cents. */
  readonly price: number;
}

const PRICE = 15_000;
const ZONE = 'America/New_York';

const local = (ms: number, style: Intl.DateTimeFormatOptions, language: string): string =>
  new Intl.DateTimeFormat(language, { timeZone: ZONE, ...style }).format(new Date(ms));

export const dayOf = (ms: number): string => local(ms, {}, 'en-CA');

/** A new studio with one service, one pass, and a class in two days for as many as are asked for. */
export async function openModel(
  server: Reachable,
  now: number,
  code?: string,
): Promise<{ owner: Owner; model: Model }> {
  const owner = await openStudio(server, code);
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  await owner.post('/api/v1/studios/open', { studio_id });
  await owner.post('/api/v1/company/go-live', {});
  const service = await owner.post('/api/v1/services/create', {
    kind: 'class',
    copy: { en: { name: 'Morning flow' } },
    minutes: 60,
    default_capacity: 20,
    delivery: 'in_person',
  });
  const service_id = textAt(service, 'service_id');
  const product = await owner.post('/api/v1/products/create', {
    terms: { type: 'pack', uses: 10, valid: { starts: 'purchase', lasts: { type: 'forever' } } },
    copy: { en: { name: 'Ten visits' } },
    on_sale: true,
    coverage: [{}],
    price: PRICE,
  });
  const product_id = textAt(product, 'product_id');
  const person_id = await addClient(owner, 0);
  const order_id = await sellPass(owner, { studio_id, product_id, person_id });
  const session_id = await planClass(owner, {
    studio_id,
    service_id,
    // So soon that people are let in.
    starts: now + 25 * 60_000,
    places: 20,
  });
  const booked = await owner.post('/api/v1/desk/book', { studio_id, session_id, person_id });
  const booking_id = textAt(booked, 'booking_id');
  await owner.post('/api/v1/desk/check-in', { studio_id, booking_id });
  const ids = { studio_id, service_id, product_id, person_id, order_id, session_id, booking_id };
  return { owner, model: { ...ids, price: PRICE } };
}

export async function addClient(owner: Owner, number: number): Promise<string> {
  const details = { given_name: 'Client', family_name: `Number ${String(number)}` };
  // With an address, so that everything they do brings an email too.
  const email = `client.${String(number)}@example.com`;
  return textAt(await owner.post('/api/v1/people/create', { details, email }), 'person_id');
}

/** At the desk, in cash. */
export async function sellPass(
  owner: Owner,
  sale: { studio_id: string; product_id: string; person_id: string },
): Promise<string> {
  const { studio_id, product_id, person_id } = sale;
  const started = await owner.post('/api/v1/desk/sale/start', {
    studio_id,
    buyer_id: person_id,
    lines: [{ product_id }],
  });
  const order_id = textAt(started, 'order_id');
  const payments = [{ with: 'cash', amount: PRICE }];
  await owner.post('/api/v1/desk/sale/pay', { order_id, payments });
  return order_id;
}

export async function planClass(
  owner: Owner,
  about: { studio_id: string; service_id: string; starts: number; places: number },
): Promise<string> {
  const { studio_id, service_id, starts, places } = about;
  const made = await owner.post('/api/v1/sessions/create', {
    studio_id,
    service_id,
    day: dayOf(starts),
    plan: {
      time: local(starts, { timeStyle: 'short' }, 'en-GB'),
      minutes: 60,
      capacity: places,
      online_capacity: 0,
      room_id: null,
      instructor_id: null,
    },
  });
  return textAt(made, 'session_id');
}
