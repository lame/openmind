// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, goOn, LOST, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const KEEP = '/api/v1/started/keep';
const DROP = '/api/v1/started/drop';
const seller = {
  merchant_id: 'mer_1',
  name: 'Harbour LLC',
  currency: 'USD',
  time_zone: 'America/New_York',
};
const office = {
  '/api/v1/me': {
    ...ana,
    permissions: [
      { permission: 'offer.edit', studio_id: null },
      { permission: 'money.edit', studio_id: null },
    ],
  },
  '/api/v1/products/office': { items: [], sellers: [seller] },
  '/api/v1/discounts': { items: [] },
  '/api/v1/tax-rates': { items: [] },
  '/api/v1/services': { items: [] },
  '/api/v1/client-levels': { items: [] },
  '/api/v1/tags': { items: [] },
};
const begun = {
  procedure: 'product',
  about: '',
  step: 2,
  version: 4,
  kept_at: '2027-01-04T15:30:00Z',
  answers: {
    kind: ['membership'],
    'copy.name': ['Every day'],
    'copy.summary': [''],
    price: ['120'],
    every: ['2'],
    'every.unit': ['weeks'],
    on_sale: [],
  },
};
const add = () => press('Add something to sell');
const valueOf = async (label: string) => {
  const field = await screen.findByLabelText(label);
  return field instanceof HTMLInputElement ? field.value : null;
};
const isClosed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });

it('keeps each step that is done, and lets go of it at the end', async () => {
  const sent = open('/settings/products', {
    ...office,
    [KEEP]: [{ version: 1 }, { version: 2 }],
    '/api/v1/products/create': {},
  });
  await add();
  fireEvent.change(await screen.findByLabelText('What it is'), { target: { value: 'retail' } });
  await type('Name', 'Mat');
  expect(screen.queryByRole('button', { name: 'Back' })).toBeNull();
  await goOn(2);
  expect(await screen.findByText(/You can stop here and go on later/)).toBeTruthy();
  // The keyboard goes along, and the other steps are out of its reach.
  expect(document.activeElement?.textContent).toMatch(/^Step 2 of 3/);
  expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
  await type('Price, in USD', '30');
  await goOn(3);
  await press('Save');
  await isClosed();
  await waitFor(() => {
    expect(sent.map(({ path }) => path)).toEqual([KEEP, KEEP, '/api/v1/products/create']);
  });
  expect(sent[0]?.input).toMatchObject({
    procedure: 'product',
    about: '',
    step: 2,
    version: 0,
    // A box without a tick is told too, or it would get the usual answer again.
    answers: { kind: ['retail'], 'copy.name': ['Mat'], on_sale: [] },
  });
  expect(sent[1]?.input).toMatchObject({ step: 3, version: 1, answers: { price: ['30'] } });
  expect(sent[2]?.input).toMatchObject({ terms: { type: 'retail' }, price: 3_000 });
  // The server ends the form together with what comes of it.
  expect(sent[2]?.key).toMatch(/^finish:product:2::[\da-f-]{36}$/);
});

it('goes on where someone stopped, with what they had', async () => {
  const sent = open('/settings/products#go-on-product', {
    ...office,
    '/api/v1/started': { items: [begun] },
    '/api/v1/products/create': {},
  });
  expect(await screen.findByText(/You began this, and it was kept last on/)).toBeTruthy();
  expect(await screen.findByRole('heading', { name: 'Step 2 of 3: Price and terms' })).toBeTruthy();
  expect(await valueOf('Price each time, in USD')).toBe('120');
  expect(await valueOf('Paid every')).toBe('2');
  await press('Back');
  expect(await valueOf('Name')).toBe('Every day');
  await goOn(2);
  await goOn(3);
  await press('Save');
  await isClosed();
  expect(sent[0]?.input).toMatchObject({
    price: 12_000,
    copy: { en: { name: 'Every day' } },
    terms: { type: 'membership', every: { type: 'weeks', count: 2 } },
  });
});

it('says that something was begun, and can start anew', async () => {
  const started: unknown[] = [{ items: [begun] }];
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/started': started,
    [DROP]: {},
  });
  expect(await screen.findByText('Begun')).toBeTruthy();
  await add();
  await screen.findByRole('button', { name: 'Start anew' });
  started[0] = { items: [] };
  await press('Start anew');
  await screen.findByRole('heading', { name: /^Step 1 of 3/ });
  expect(await valueOf('Name')).toBe('');
  expect(sent).toMatchObject([
    { path: DROP, input: { procedure: 'product', about: '', version: 4 } },
  ]);
});

it('keeps what is not done yet when someone stops, and closes without a question', async () => {
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/started': { items: [begun] },
    [KEEP]: { version: 5 },
  });
  await add();
  await type('Price each time, in USD', 'not yet');
  await press('Go on later');
  await isClosed();
  expect(sent).toMatchObject([{ input: { step: 2, version: 4, answers: { price: ['not yet'] } } }]);
});

it('closes at once after a step is kept, and asks about what was typed since', async () => {
  open('/settings/products', office);
  await add();
  await type('Name', 'Mat');
  await goOn(2);
  const dialog = await screen.findByRole('dialog');
  await type('Price, in USD', '30');
  fireEvent(dialog, new Event('cancel', { cancelable: true }));
  expect(await screen.findByRole('button', { name: 'Close without saving' })).toBeTruthy();
  await type('Price, in USD', '');
  await press('Keep typing');
  fireEvent(dialog, new Event('cancel', { cancelable: true }));
  await isClosed();
});

it('goes on without a connection, and says that it is not kept', async () => {
  const sent = open('/settings/products', {
    ...office,
    [KEEP]: [LOST, { version: 1 }, { version: 2 }],
  });
  await add();
  await type('Name', 'Mat');
  await goOn(2);
  expect(await screen.findByText(/This is not kept yet/)).toBeTruthy();
  await type('Price, in USD', '30');
  await goOn(3);
  await waitFor(() => {
    expect(screen.queryByText(/This is not kept yet/)).toBeNull();
  });
  // It may have arrived, so the same is sent again with its own key, and then what came since.
  expect(sent).toMatchObject([
    { input: { step: 2, version: 0 } },
    { input: { step: 2, version: 0 } },
    { input: { step: 3, version: 1, answers: { price: ['30'] } } },
  ]);
  expect(sent[1]?.key).toBe(sent[0]?.key);
  expect(sent[2]?.key).not.toBe(sent[0]?.key);
});

it('asks again when nobody knows what was begun, and shows no empty form', async () => {
  const started: unknown[] = [LOST];
  open('/settings/products', { ...office, '/api/v1/started': started });
  await add();
  const again = await screen.findByRole('button', { name: 'Try again' });
  expect(screen.queryByLabelText('Name')).toBeNull();
  started[0] = { items: [begun] };
  fireEvent.click(again);
  expect(await valueOf('Price each time, in USD')).toBe('120');
});

it('says why a step is not kept when another try would not help', async () => {
  open('/settings/products', { ...office, [KEEP]: refused('not_allowed') });
  await add();
  await type('Name', 'Mat');
  await press('Next');
  expect(await screen.findByRole('alert')).toBeTruthy();
  expect(screen.queryByText(/This is not kept yet/)).toBeNull();
  expect(screen.getByRole('heading', { name: /^Step 1 of 3/ })).toBeTruthy();
});

it('does one thing at a time while a step is being kept', async () => {
  const sent = open('/settings/products', {
    ...office,
    '/api/v1/started': { items: [begun] },
    [KEEP]: new Promise(() => undefined),
  });
  await add();
  await press('Next');
  await press('Go on later');
  await press('Back');
  expect(screen.getByRole('heading', { name: /^Step 2 of 3/ })).toBeTruthy();
  expect(sent).toHaveLength(1);
});

it('says so when it was finished elsewhere, and makes it no second time', async () => {
  const started: unknown[] = [{ items: [{ ...begun, step: 3 }] }];
  open('/settings/products', {
    ...office,
    '/api/v1/started': started,
    '/api/v1/products/create': refused('changed_meanwhile'),
  });
  await add();
  await screen.findByRole('heading', { name: /^Step 3 of 3/ });
  started[0] = { items: [] };
  await press('Save');
  expect(await screen.findByText(/on another device or in another window/)).toBeTruthy();
});

it('shows what was typed in a language that the reader does not see', async () => {
  const answers = { ...begun.answers, 'copy.es.name': ['Todos los días'] };
  open('/settings/products', {
    ...office,
    '/api/v1/started': { items: [{ ...begun, step: 1, answers }] },
  });
  await add();
  expect(await valueOf('Name · Spanish')).toBe('Todos los días');
});

it('shows the newest when it went on elsewhere, and overwrites nothing', async () => {
  const started: unknown[] = [{ items: [begun] }];
  open('/settings/products', {
    ...office,
    '/api/v1/started': started,
    [KEEP]: refused('changed_meanwhile'),
  });
  await add();
  await press('Next');
  expect(await screen.findByText(/on another device or in another window/)).toBeTruthy();
  expect(screen.getByRole('heading', { name: /^Step 2 of 3/ })).toBeTruthy();
  started[0] = { items: [{ ...begun, version: 9, step: 3 }] };
  await press('Show the newest');
  expect(await screen.findByRole('heading', { name: /^Step 3 of 3/ })).toBeTruthy();
});
