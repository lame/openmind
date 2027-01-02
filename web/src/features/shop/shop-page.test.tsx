// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { alertText, ana, keeper, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const offer = {
  merchant_id: 'mer_1',
  currency: 'USD',
  tax_mode: 'exclusive',
  tax_rate_millionths: 70_000,
  coverage: [],
};
const once = { lasts: { type: 'days', count: 60 }, starts: 'purchase' };
const pack = {
  ...offer,
  product_id: 'prd_1',
  copy: { en: { name: 'Five visits', summary: 'For any class.' } },
  price: 9_000,
  new_client_price: 7_500,
  terms: { type: 'pack', uses: 5, valid: once },
};
const month = {
  ...offer,
  product_id: 'prd_2',
  copy: { en: { name: 'Every day' } },
  tax_mode: 'none',
  price: 12_000,
  new_client_price: 9_900,
  terms: {
    type: 'membership',
    every: { type: 'months', count: 1 },
    uses: { type: 'unlimited' },
    sign_up_fee: 2_000,
    commitment: 3,
    freeze: { type: 'never' },
    rollover: null,
  },
};
const gift = {
  ...offer,
  product_id: 'prd_3',
  copy: { en: { name: 'Gift' } },
  tax_mode: 'none',
  price: null,
  new_client_price: null,
  terms: {
    type: 'gift_card',
    choices: [2_500, 5_000],
    custom: { least: 1_000, most: 20_000 },
    lasts: once.lasts,
  },
};
const studios = [
  { studio_id: 'stu_1', name: 'Harbour' },
  { studio_id: 'stu_2', name: 'Hill' },
];
const shop = {
  '/api/v1/me': ana,
  '/api/v1/studios': { items: studios },
  '/api/v1/products': {
    items: [pack, month, gift],
    takes_cards: true,
  },
};

it('says what things cost and what one agrees to', async () => {
  open('/prices', shop);
  const [first, second, third] = await screen.findAllByRole('listitem');
  expect(first?.textContent).toContain('Five visits · $90.00');
  expect(first?.textContent).toContain(
    '5 visits · Good for 60 days · $75.00 if you are new here · plus tax',
  );
  expect(second?.textContent).toContain('Every day · $120.00 every month');
  expect(second?.textContent).toContain(
    'As many visits as you like · $20.00 once, when you join · You stay for at least 3 months · $99.00 the first time if you are new here',
  );
  expect(third?.textContent).toContain('Gift$25.00, $50.00, $10.00 – $200.00 · Good for 60 days');
});

it('begins to buy, and goes on to where one pays', async () => {
  const leave = vi.fn();
  const answers = {
    ...shop,
    '/api/v1/checkout/start': { order: { order_id: 'ord_1' } },
  };
  const sent = open('/prices?studio=stu_2', answers, { leave });
  await press('Buy Five visits');
  await waitFor(() => {
    expect(leave).toHaveBeenCalledWith('/pay/ord_1');
  });
  expect(sent[0]?.input).toEqual({
    studio_id: 'stu_2',
    lines: [{ product_id: 'prd_1', quantity: 1, for_person_id: null, amount: null }],
    code: null,
    use_credit: false,
    booking_id: null,
    site_data: {},
  });
});

it('takes a code, and says when it is over', async () => {
  const sent = open('/prices', { ...shop, '/api/v1/checkout/start': refused('discount_over') });
  await type('Do you have a code?', ' summer ');
  await press('Buy Five visits');
  expect(await alertText()).toContain('This code no longer works');
  expect(sent[0]?.input).toMatchObject({ code: 'summer' });
  // What is sent is what one sees, also at another studio.
  fireEvent.change(screen.getByLabelText('Studio'), { target: { value: 'stu_2' } });
  await waitFor(() => {
    expect(screen.queryByLabelText('Do you have a code?')).toBeNull();
  });
  expect(await screen.findByLabelText('Do you have a code?')).toHaveProperty('value', ' summer ');
});

it('buys at the studio that was chosen', async () => {
  const sent = open('/prices', {
    ...shop,
    '/api/v1/checkout/start': refused('no_cards'),
  });
  fireEvent.change(await screen.findByLabelText('Studio'), {
    target: { value: 'stu_2' },
  });
  await press('Buy Every day');
  expect(await alertText()).toContain('does not take cards');
  expect(sent[0]?.input).toMatchObject({ studio_id: 'stu_2' });
});

it('asks a visitor to sign in first', async () => {
  open('/prices', { ...shop, '/api/v1/me': refused('needs_sign_in') });
  const links = await screen.findAllByRole('link', {
    name: /Sign in to buy: /,
  });
  expect(links.map((link) => link.getAttribute('href'))).toEqual(
    Array(3).fill('/sign-in?to=%2Fprices%3Fstudio%3Dstu_1'),
  );
});

it('says at once when no cards are taken, and lets a code pay', async () => {
  const noCards = {
    ...shop,
    '/api/v1/products': { items: [pack, month, gift], takes_cards: false },
  };
  open('/prices', noCards, { kept: keeper() });
  expect(await screen.findByText(/cannot pay here by card at the moment/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Buy/ })).toBeNull();
  await type('Do you have a code?', 'gift');
  // No code pays for a gift card.
  expect(screen.queryByRole('button', { name: /Gift/ })).toBeNull();
  expect(await screen.findByRole('button', { name: 'Buy Five visits' })).toBeTruthy();
  // Each period of it needs a card.
  expect(screen.queryByRole('button', { name: 'Buy Every day' })).toBeNull();
  cleanup();
  const visitor = { ...noCards, '/api/v1/me': refused('needs_sign_in') };
  open('/prices', visitor, { kept: keeper() });
  const link = await screen.findByRole('link', { name: 'sign in to use it.' });
  expect(link.getAttribute('href')).toBe('/sign-in?to=%2Fprices%3Fstudio%3Dstu_1');
  expect(screen.queryByRole('link', { name: /Sign in to buy/ })).toBeNull();
});

it('offers what credit can pay for where no cards are taken', async () => {
  const credit = {
    merchant_id: 'mer_1',
    merchant_name: 'Harbour',
    studio_ids: ['stu_1'],
    currency: 'USD',
    time_zone: 'America/New_York',
    left: 4_000,
    moves: [],
  };
  const mat = { ...pack, product_id: 'prd_4', copy: { en: { name: 'Mat' } }, price: 3_000 };
  const answers = {
    ...shop,
    '/api/v1/products': { items: [pack, mat], takes_cards: false },
    '/api/v1/me/credit': { items: [credit] },
  };
  open('/prices', answers, { kept: keeper() });
  fireEvent.click(await screen.findByRole('checkbox'));
  expect(await screen.findByRole('button', { name: 'Buy Mat' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Buy Five visits' })).toBeNull();
});

it('says what the price of a private session is for', async () => {
  const massage = { service_id: 'svc_9', kind: 'appointment', copy: { en: { name: 'Massage' } } };
  const named = (name: string) => ({
    ...pack,
    product_id: name,
    copy: { en: { name } },
    coverage: [{ service_id: 'svc_9' }],
  });
  open('/prices', {
    ...shop,
    '/api/v1/services': { items: [massage] },
    '/api/v1/products': { items: [named('One hour'), named('Massage at home')], takes_cards: true },
  });
  expect(await screen.findByRole('button', { name: 'Buy Massage, One hour' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Buy Massage at home' })).toBeTruthy();
});

it('speaks Spanish', async () => {
  open('/prices', shop, { language: 'es' });
  const [, second] = await screen.findAllByRole('listitem');
  expect(second?.textContent).toContain('cada mes');
  expect(second?.textContent).toContain('Te quedas al menos 3 meses');
});

it('says who can buy it, and why someone cannot', async () => {
  const intro = { ...pack, tax_rate_millionths: 0, price: null, new_client_price: 3_000 };
  open('/prices', {
    ...shop,
    '/api/v1/products': { items: [intro], takes_cards: true },
    '/api/v1/checkout/start': [
      refused('wrong_fields', [{ field: 'lines.product_id', code: 'wrong_form' }]),
      refused('wrong_fields', [{ field: 'lines.for_person_id', code: 'wrong_form' }]),
    ],
  });
  const one = await screen.findByRole('listitem');
  expect(one.textContent).toContain('$30.00');
  expect(one.textContent).toContain('only if you are new here');
  expect(one.textContent).not.toContain('plus tax');
  await press('Buy Five visits');
  expect(await alertText()).toContain('only for people who are new here');
  await press('Buy Five visits');
  expect(await screen.findByText('You have this already.')).toBeTruthy();
});

it('shows what the studio itself sells', async () => {
  open('/prices?studio=stu_2', {
    ...shop,
    '/api/v1/products?studio_id=stu_2': { items: [month], takes_cards: true },
  });
  expect(await screen.findAllByRole('listitem')).toHaveLength(1);
});

it('sells a gift card for an amount that is on offer', async () => {
  const leave = vi.fn();
  const answers = { ...shop, '/api/v1/checkout/start': { order: { order_id: 'ord_1' } } };
  const sent = open('/prices', answers, { leave });
  await press('Choose an amount: Gift');
  expect(await screen.findByText(/You can choose \$25.00, \$50.00. Any amount from/)).toBeTruthy();
  await type('What it is worth, in USD', '500');
  await press('Buy');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('What it is worth, in USD', '30');
  await press('Buy');
  await waitFor(() => {
    expect(leave).toHaveBeenCalledWith('/pay/ord_1');
  });
  expect(sent[0]?.input).toMatchObject({ lines: [{ product_id: 'prd_3', amount: 3_000 }] });
});

it('pays with credit only when someone says so, and never for a membership', async () => {
  const credit = {
    merchant_id: 'mer_1',
    merchant_name: 'Harbour',
    studio_ids: ['stu_1'],
    currency: 'USD',
    time_zone: 'America/New_York',
    left: 4_000,
    moves: [],
  };
  const sent = open('/prices', {
    ...shop,
    '/api/v1/me/credit': { items: [credit] },
    '/api/v1/checkout/start': refused('no_cards'),
  });
  const asked = () => sent.map(({ input }) => input);
  fireEvent.click(await screen.findByLabelText('Pay with my credit first. I have $40.00.'));
  await press('Buy Five visits');
  await waitFor(() => {
    expect(asked()).toMatchObject([{ use_credit: true }]);
  });
  await press('Buy Every day');
  await waitFor(() => {
    expect(asked()).toMatchObject([{ use_credit: true }, { use_credit: false }]);
  });
  // It is of no use at the other one.
  fireEvent.change(screen.getByLabelText('Studio'), { target: { value: 'stu_2' } });
  await waitFor(() => {
    expect(screen.queryByLabelText(/Pay with my credit/)).toBeNull();
  });
});

it('fills in the code that a link brought, also after signing in and after leaving the payment', async () => {
  const kept = keeper();
  const visitor = { ...shop, '/api/v1/me': refused('needs_sign_in') };
  open('/prices?discount=SUMMER-10', visitor, { kept });
  expect(await screen.findByText('The code SUMMER-10 is filled in once you sign in.')).toBeTruthy();
  cleanup();
  const started = { '/api/v1/checkout/start': { order: { order_id: 'ord_1' }, payment: null } };
  const sent = open('/prices', { ...shop, ...started }, { kept });
  const field = await screen.findByLabelText('Do you have a code?');
  expect(field).toHaveProperty('value', 'SUMMER-10');
  await press('Buy Five visits');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ code: 'SUMMER-10' });
  });
  expect(kept.take('discount')).toBe('SUMMER-10');
  expect(screen.getByText(/^It came with the link/)).toBeTruthy();
  await type('Do you have a code?', '');
  expect(screen.queryByText(/^It came with the link/)).toBeNull();
});

const NOTHING_NAMED = {
  service_id: null,
  service_tag_id: null,
  appointment_option_id: null,
  studio_id: null,
};
const services = [
  { service_id: 'svc_1', kind: 'class', copy: { en: { name: 'Slow Flow' } } },
  { service_id: 'svc_2', kind: 'appointment', copy: { en: { name: 'Alone' } } },
];
const made = (id: string, ...lines: object[]) => ({
  ...pack,
  product_id: id,
  copy: { en: { name: `Pack ${id}` } },
  coverage: lines.map((line) => ({ ...NOTHING_NAMED, ...line })),
});
const withUses = {
  ...shop,
  '/api/v1/services': { items: services },
  '/api/v1/products': {
    items: [
      made('a', {}),
      made('b', { service_id: 'svc_1' }),
      made('c', { service_id: 'svc_2' }),
      made('d', { service_tag_id: 'tag_1' }),
      made('e', { studio_id: 'stu_2' }),
      made('f', {}, { service_id: 'svc_2' }),
      made('g', { service_id: 'svc_1' }, { appointment_option_id: 'apo_1' }),
      made('h', { appointment_option_id: 'apo_1' }),
    ],
    takes_cards: true,
  },
};

it('says what each can be used for, as far as it is known', async () => {
  open('/prices', withUses);
  expect(await screen.findByText(/^Only for Slow Flow · 5 visits/)).toBeTruthy();
  const rows = screen.getAllByRole('listitem').map(({ textContent }) => textContent);
  expect(rows[0]).toContain('For classes, not for private sessions · 5 visits');
  expect(rows[2]).toContain('Only for private sessions: Alone · 5 visits');
  // For a tag, in another studio, and for more than a few words can say.
  for (const row of rows.slice(3, 7)) {
    expect(row).not.toMatch(/for (classes|private|slow)/i);
  }
  expect(rows[7]).toContain('Only for private sessions · 5 visits');
});

it('shows only what fits the class someone came from, and then all', async () => {
  open('/prices?studio=stu_1&only=a%20b', withUses);
  expect(await screen.findByText(/You can use these for what you want to book/)).toBeTruthy();
  expect(screen.getAllByRole('listitem')).toHaveLength(2);
  fireEvent.click(screen.getByRole('link', { name: 'Show all prices' }));
  await waitFor(() => {
    expect(screen.getAllByRole('listitem')).toHaveLength(8);
  });
});
