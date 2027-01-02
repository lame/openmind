// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { alertText, ana, goOn, NEVER, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const owner = {
  ...ana,
  permissions: [
    { permission: 'offer.edit', studio_id: null },
    { permission: 'money.edit', studio_id: null },
  ],
};
const everyone = { type: 'everyone' };
const price = {
  price_id: 'prc_1',
  amount: 9_000,
  from: '2026-01-01T05:00:00Z',
  until: null,
  audience: everyone,
  label: null,
};
const line = {
  service_id: 'svc_1',
  service_tag_id: null,
  appointment_option_id: null,
  studio_id: null,
  includes_video: false,
};
const finer = { ...line, service_id: null, studio_id: 'stu_1' };
const pack = {
  product_id: 'prd_1',
  merchant_id: 'mer_1',
  currency: 'USD',
  terms: {
    type: 'pack',
    uses: 5,
    valid: { starts: 'purchase', lasts: { type: 'days', count: 60 } },
  },
  copy: { en: { name: 'Five visits', summary: '' } },
  digital: 'group',
  client_level_id: null,
  tax_rate_id: 'tax_1',
  on_sale: true,
  coverage: [line, finer],
  prices: [price],
  version: 3,
};
const rate = {
  tax_rate_id: 'tax_1',
  merchant_id: 'mer_1',
  name: 'City sales tax',
  rate_millionths: 80_000,
  from: '2026-01-01',
  until: null,
};
const service = (service_id: string, name: string, kind = 'class') => ({
  service_id,
  kind,
  copy: { en: { name, summary: '', description: '' } },
  minutes: 60,
  default_capacity: 10,
  delivery: 'in_person',
  version: 1,
});
const seller = {
  merchant_id: 'mer_1',
  name: 'Harbour LLC',
  currency: 'USD',
  time_zone: 'America/New_York',
};
const office = {
  '/api/v1/me': owner,
  '/api/v1/products/office': { items: [pack], sellers: [seller] },
  '/api/v1/discounts': { items: [] },
  '/api/v1/tax-rates': {
    // The newer one of the same name holds now.
    items: [rate, { ...rate, tax_rate_id: 'tax_2', rate_millionths: 88_750, from: '2026-07-01' }],
  },
  '/api/v1/services': {
    items: [service('svc_1', 'Flow'), service('svc_2', 'Alone', 'appointment')],
  },
  '/api/v1/client-levels': { items: [{ client_level_id: 'lev_1', name: 'Gold' }] },
  '/api/v1/tags': { items: [{ tag_id: 'tag_1', name: 'Teacher', color: '#123456' }] },
};
const pick = async (label: string, value: string) => {
  fireEvent.change(await screen.findByLabelText(label), { target: { value } });
};
const tick = async (label: string) => {
  fireEvent.click(await screen.findByLabelText(label));
};
const isClosed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });

it('shows what is sold, with its prices and the tax of today', async () => {
  open('/settings/products', office);
  expect(await screen.findByText('Five visits')).toBeTruthy();
  expect(screen.getByText('Pack of visits')).toBeTruthy();
  expect(screen.getByText('$90.00 · Everyone')).toBeTruthy();
  expect(await screen.findByText('City sales tax · 8.875%')).toBeTruthy();
  expect(screen.queryByText('City sales tax · 8%')).toBeNull();
});

it('adds a membership', async () => {
  const sent = open('/settings/products', { ...office, '/api/v1/products/create': {} });
  await press('Add something to sell');
  await pick('What it is', 'membership');
  await press('Next');
  expect(await alertText()).toContain('marked fields');
  expect(sent).toHaveLength(0);
  await type('Name', 'Every day');
  await goOn(2);
  await type('Price each time, in USD', '120');
  await type('Paid once to join, in USD', '20.50');
  await type('Months they agree to stay', '3');
  await type('Unused visits that move on to the next time, at most', '4');
  await goOn(3);
  await tick('All classes, courses and workshops');
  await pick('Level it gives', 'lev_1');
  await pick('Tax on it', 'tax_2');
  await tick('Clients can buy it by themselves');
  await press('Save');
  await isClosed();
  expect(sent[0]?.input).toEqual({
    merchant_id: 'mer_1',
    copy: { en: { name: 'Every day', summary: '' } },
    price: 12_000,
    digital: 'none',
    terms: {
      type: 'membership',
      every: { type: 'months', count: 1 },
      uses: { type: 'unlimited' },
      sign_up_fee: 2_050,
      commitment: 3,
      freeze: { type: 'never' },
      // Without an end to the visits, none is left over.
      rollover: null,
    },
    coverage: [{ ...line, service_id: null }],
    client_level_id: 'lev_1',
    tax_rate_id: 'tax_2',
    on_sale: true,
  });
});

it('adds things, which let nobody into a class', async () => {
  const sent = open('/settings/products', { ...office, '/api/v1/products/create': {} });
  await press('Add something to sell');
  await pick('What it is', 'retail');
  await type('Name', 'Mat');
  await goOn(2);
  await type('Price, in USD', '30,5');
  await goOn(3);
  expect(screen.queryByText('Can be used for')).toBeNull();
  await press('Save');
  await isClosed();
  expect(sent[0]?.input).toMatchObject({
    price: 3_050,
    terms: { type: 'retail' },
    coverage: [],
    on_sale: false,
  });
});

it('refuses a number that is none', async () => {
  const sent = open('/settings/products', office);
  await press('Add something to sell');
  await type('Name', 'Pack');
  await goOn(2);
  await type('Price, in USD', '90');
  await type('How many visits', '0');
  await press('Next');
  expect(await alertText()).toContain('marked fields');
  expect(screen.getByLabelText('How many visits').getAttribute('aria-invalid')).toBe('true');
  expect(sent).toHaveLength(0);
});

it('sells a course that is planned', async () => {
  const when = { starts_at: '', ends_at: '', day: '2027-02-01', time: '10:00' };
  const run = {
    course_run_id: 'run_1',
    service_id: 'svc_1',
    state: 'open',
    sessions: [{ session_id: 'ses_1', when, state: 'scheduled' }],
  };
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/places': {
      items: [{ studio: { studio_id: 'stu_1', name: 'Harbour' }, state: 'open', rooms: [] }],
    },
    '/api/v1/courses/office': { items: [run, { ...run, course_run_id: 'run_2', state: 'over' }] },
    '/api/v1/products/create': {},
  });
  await press('Add something to sell');
  await pick('What it is', 'course');
  await type('Name', 'Four weeks');
  await goOn(2);
  await type('Price, in USD', '200');
  expect(await screen.findByText('Flow, from February 1, 2027')).toBeTruthy();
  await goOn(3);
  await press('Save');
  await isClosed();
  expect(sent[0]?.input).toMatchObject({ terms: { type: 'course', run: 'run_1' } });
});

it('changes one, and keeps what cannot be shown here', async () => {
  const sent = open('/settings/products', { ...office, '/api/v1/products/change': {} });
  await press('Change');
  expect(await screen.findByText('And one rule that was made elsewhere.')).toBeTruthy();
  await tick('Alone');
  await type('How long it can be used', '');
  await press('Save');
  await isClosed();
  expect(sent[0]?.input).toEqual({
    product_id: 'prd_1',
    version: 3,
    copy: pack.copy,
    digital: 'group',
    terms: { ...pack.terms, valid: { starts: 'purchase', lasts: { type: 'forever' } } },
    coverage: [line, { ...line, service_id: 'svc_2' }, finer],
    client_level_id: null,
    // The version of today, which is the same tax.
    tax_rate_id: 'tax_2',
    on_sale: true,
  });
});

it('sets prices for some people and some days, and ends them', async () => {
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/prices/set': {},
    '/api/v1/prices/end': {},
  });
  await press('Prices of Five visits');
  const dialog = within(await screen.findByRole('dialog'));
  await type('Price, in USD', '75');
  await pick('For whom', 'tag_1');
  await type('First day', '2027-01-05');
  await type('Last day', '2027-01-31');
  await press('Add a price');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]?.input).toEqual({
    product_id: 'prd_1',
    amount: 7_500,
    audience: { type: 'tagged', tag_id: 'tag_1' },
    label: '',
    // Today has begun already. The end is the first moment without it.
    from: null,
    until: '2027-02-01T05:00:00.000Z',
  });
  fireEvent.click(dialog.getByRole('button', { name: 'End it: $90.00 · Everyone' }));
  await waitFor(() => {
    expect(sent[1]?.input).toEqual({ price_id: 'prc_1' });
  });
});

it('says when a price begins and ends', async () => {
  const later = {
    ...price,
    price_id: 'prc_2',
    label: 'Opening week',
    audience: { type: 'new_clients' },
    from: '2027-02-01T05:00:00Z',
    until: '2027-02-08T05:00:00Z',
  };
  const items = [{ ...pack, on_sale: false, prices: [price, later] }];
  open('/settings/products', {
    ...office,
    '/api/v1/products/office': { items, sellers: [seller] },
  });
  const said =
    '$90.00 · People who are new here · Opening week · from February 1, 2027 · until February 7, 2027';
  expect(await screen.findByText(said)).toBeTruthy();
  expect(screen.getByText('Pack of visits · Sold at the desk only')).toBeTruthy();
});

it('adds and ends a tax', async () => {
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/tax-rates/add': {},
    '/api/v1/tax-rates/end': {},
  });
  await press('Add a tax');
  await type('Name', 'State tax');
  await type('Percent', '101');
  await press('Save');
  expect(await alertText()).toContain('marked fields');
  await type('Percent', '6.25');
  await press('Save');
  await isClosed();
  await press('End it: City sales tax');
  await type('Last day', '2027-03-31');
  await press('End it');
  await isClosed();
  expect(sent.map(({ input }) => input)).toEqual([
    { merchant_id: 'mer_1', name: 'State tax', rate_millionths: 62_500, from: '2027-01-05' },
    { tax_rate_id: 'tax_2', until: '2027-03-31' },
  ]);
});

it('takes one off the list only after a question', async () => {
  const sent = open('/settings/products', { ...office, '/api/v1/products/archive': {} });
  await press('Remove Five visits');
  expect(await screen.findByText(/Whoever has it keeps it/)).toBeTruthy();
  expect(sent).toHaveLength(0);
  await press('Remove');
  await isClosed();
  expect(sent[0]?.input).toEqual({ product_id: 'prd_1' });
});

it('leaves it to who runs the whole business', async () => {
  const permissions = [{ permission: 'offer.edit', studio_id: 'stu_1' }];
  open('/settings/products', { ...office, '/api/v1/me': { ...owner, permissions } });
  expect(await screen.findByText(/Only someone who runs the whole business/)).toBeTruthy();
});

it('keeps what it was good for when a service is no longer given', async () => {
  const gone = { ...line, service_id: 'svc_gone' };
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/products/office': {
      items: [{ ...pack, coverage: [line, gone] }],
      sellers: [seller],
    },
    '/api/v1/products/change': {},
  });
  await press('Change');
  expect(await screen.findByText('And one rule that was made elsewhere.')).toBeTruthy();
  await press('Save');
  await isClosed();
  expect(sent[0]?.input).toMatchObject({ coverage: [line, gone] });
});

it('asks nothing before all that can be chosen is there', async () => {
  for (const path of ['/api/v1/client-levels', '/api/v1/services', '/api/v1/tax-rates']) {
    open('/settings/products', { ...office, [path]: NEVER });
    await press('Change');
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).queryByRole('button', { name: 'Save' })).toBeNull();
    cleanup();
  }
});

it('does not take a day that the browser could not read for no day', async () => {
  const sent = open('/settings/products', office);
  await press('Prices of Five visits');
  await type('Price, in USD', '70');
  const until = await screen.findByLabelText(/^Last day/);
  // Such as a day without its year. The browser says so, and gives it as empty.
  Object.defineProperty(until, 'validity', { value: { badInput: true } });
  await press('Add a price');
  expect(await screen.findByText('This day is not complete, or does not exist.')).toBeTruthy();
  expect(sent).toEqual([]);
});

it('does not bring back a tax when the one after it is over', async () => {
  const later = { ...rate, tax_rate_id: 'tax_2', from: '2026-07-01', until: '2026-12-31' };
  open('/settings/products', { ...office, '/api/v1/tax-rates': { items: [rate, later] } });
  expect(await screen.findByRole('button', { name: 'Add a tax' })).toBeTruthy();
  expect(screen.queryByText(/City sales tax/)).toBeNull();
});

it('takes back a tax that has not begun', async () => {
  const planned = { ...rate, tax_rate_id: 'tax_2', from: '2027-03-01' };
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/tax-rates': { items: [planned] },
    '/api/v1/tax-rates/end': {},
  });
  await press('Take it back: City sales tax');
  await waitFor(() => {
    expect(sent[0]?.input).toEqual({ tax_rate_id: 'tax_2', until: '2027-02-28' });
  });
});

it('shows only the taxes to who may set only those', async () => {
  const bookkeeper = { ...ana, permissions: [{ permission: 'money.edit', studio_id: null }] };
  open('/settings/products', { ...office, '/api/v1/me': bookkeeper });
  expect(await screen.findByRole('button', { name: 'Add a tax' })).toBeTruthy();
  expect(screen.queryByText('Five visits')).toBeNull();
});

it('makes a gift card of amounts to choose from, and changes it', async () => {
  const terms = {
    type: 'gift_card',
    choices: [2_500, 5_000],
    custom: { least: 1_000, most: 20_000 },
    lasts: { type: 'months', count: 24 },
  };
  const gift = { ...pack, terms, coverage: [], prices: [], tax_rate_id: null };
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/products/office': { items: [gift], sellers: [seller] },
    '/api/v1/products/create': {},
    '/api/v1/products/change': {},
  });
  await press('Add something to sell');
  await pick('What it is', 'gift_card');
  await type('Name', 'Gift card');
  await goOn(2);
  expect(screen.queryByLabelText('Price, in USD')).toBeNull();
  await press('Next');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  await type('Amounts to choose from, in USD', '25 50');
  await type('Or any amount from, in USD', '20');
  await type('up to, in USD', '10');
  await press('Next');
  expect(await screen.findAllByText('This does not fit here.')).toHaveLength(2);
  await type('up to, in USD', '');
  await type('Or any amount from, in USD', '');
  await goOn(3);
  await press('Save');
  await isClosed();
  await press('Change');
  expect(await screen.findByDisplayValue('25.00 50.00')).toBeTruthy();
  await type('up to, in USD', '300');
  await press('Save');
  await isClosed();
  const fixed = { ...terms, custom: null, lasts: { type: 'forever' } };
  expect(sent.map(({ input }) => input)).toMatchObject([
    { price: null, terms: fixed, tax_rate_id: null },
    { terms: { ...terms, custom: { least: 1_000, most: 30_000 } } },
  ]);
});
