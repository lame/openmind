// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { alertText, ana, open, press, refused, type } from '../../testing/screen.tsx';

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
const gift = { ...pack, product_id: 'prd_3', copy: { en: { name: 'Gift' } } };
const studios = [
  { studio_id: 'stu_1', name: 'Harbour' },
  { studio_id: 'stu_2', name: 'Hill' },
];
const shop = {
  '/api/v1/me': ana,
  '/api/v1/studios': { items: studios },
  '/api/v1/products': {
    items: [pack, month, { ...gift, terms: { type: 'gift_card', choices: [], lasts: once.lasts } }],
  },
};

it('says what things cost and what one agrees to', async () => {
  open('/prices', shop);
  const [first, second, ...others] = await screen.findAllByRole('listitem');
  expect(first?.textContent).toContain('Five visits · $90.00');
  expect(first?.textContent).toContain(
    '5 visits · Good for 60 days · $75.00 if you are new here · plus tax',
  );
  expect(second?.textContent).toContain('Every day · $120.00 every month');
  expect(second?.textContent).toContain(
    'As many visits as you like · $20.00 once, when you join · You stay for at least 3 months · $99.00 the first time if you are new here',
  );
  // A gift card is not sold here yet.
  expect(others).toEqual([]);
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
    lines: [{ product_id: 'prd_1', quantity: 1, for_person_id: null }],
    code: null,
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
    Array(2).fill('/sign-in?to=%2Fprices%3Fstudio%3Dstu_1'),
  );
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
    '/api/v1/products': { items: [intro] },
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
    '/api/v1/products?studio_id=stu_2': { items: [month] },
  });
  expect(await screen.findAllByRole('listitem')).toHaveLength(1);
});
