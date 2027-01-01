import { expect } from 'vitest';
import { at, numberAt, textAt } from '../studio.ts';
import { type Cast, listAt, type Person, readAnswer } from './cast.ts';

let presses = 0;

export interface Bought {
  readonly order_id: string;
  readonly line_id: string;
  readonly payment_id: string;
}

async function boxShow(cast: Cast, ticket: string, ip: string): Promise<unknown> {
  const response = await cast.raw('/api/v1/checkout/box/show', {
    headers: { Authorization: `Ticket ${ticket}`, 'CF-Connecting-IP': ip },
  });
  return readAnswer(response, 'box show');
}

export async function boxPay(
  cast: Cast,
  ticket: string,
  token: string,
  ip: string,
): Promise<unknown> {
  presses += 1;
  const response = await cast.raw('/api/v1/checkout/box/pay', {
    method: 'POST',
    headers: {
      Authorization: `Ticket ${ticket}`,
      'CF-Connecting-IP': ip,
      'Idempotency-Key': `journey-box-press-${String(presses)}`,
    },
    body: JSON.stringify({ with: { type: 'new_card', confirmation_token: token } }),
  });
  await readAnswer(response, 'box pay');
  const kind = async (): Promise<unknown> => at(await boxShow(cast, ticket, ip), ['now', 'type']);
  await expect.poll(kind, { timeout: 30_000, interval: 50 }).not.toBe('working');
  return at(await boxShow(cast, ticket, ip), ['now']);
}

export async function buyPack(cast: Cast, buyer: Person, declined = false): Promise<Bought> {
  const site = cast.site(await cast.siteSignIn(buyer.email, buyer.ip), buyer.ip);
  const started = await site.post('/api/v1/checkout/start', {
    studio_id: cast.studio_id,
    lines: [{ product_id: cast.product_id }],
  });
  const order_id = textAt(started, 'order', 'order_id');
  expect(at(started, ['order', 'state'])).toBe('awaiting_payment');
  expect(numberAt(started, 'order', 'total')).toBe(15_000);
  const ticket = new URL(textAt(started, 'box', 'url')).hash.slice(1);
  const shown = await boxShow(cast, ticket, buyer.ip);
  expect(at(shown, ['is_try_out'])).toBe(true);
  expect(at(shown, ['now', 'type'])).toBe('ready');
  expect(numberAt(shown, 'by_card')).toBe(15_000);
  if (declined) {
    expect(await boxPay(cast, ticket, 'ctoken_empty', buyer.ip)).toEqual({
      type: 'declined',
      try_again: true,
    });
  }
  expect(await boxPay(cast, ticket, 'ctoken_good', buyer.ip)).toEqual({ type: 'paid' });
  const orders = await buyer.get('/api/v1/me/orders');
  const order = listAt(orders, 'items').find((one) => textAt(one, 'order_id') === order_id);
  expect(at(order, ['state'])).toBe('paid');
  expect(numberAt(order, 'total')).toBe(15_000);
  const passes = await buyer.get('/api/v1/me/passes');
  expect(listAt(passes, 'items')).toHaveLength(1);
  expect(numberAt(passes, 'items', 0, 'left')).toBe(10);
  return {
    order_id,
    line_id: textAt(order, 'lines', 0, 'order_line_id'),
    payment_id: textAt(order, 'payments', 0, 'payment_id'),
  };
}
