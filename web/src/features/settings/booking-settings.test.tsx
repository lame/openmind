// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { office } from '../../testing/harbour-week.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const massage: Schemas['ServiceInfo'] = {
  service_id: 'svc_2',
  slug: 'massage',
  kind: 'appointment',
  copy: { en: { name: 'Massage', summary: '', description: '' } },
  minutes: 45,
  default_capacity: 1,
  delivery: 'in_person',
  version: 1,
};
const visit: Schemas['ProductInfo'] = {
  product_id: 'prd_1',
  merchant_id: 'mer_1',
  currency: 'USD',
  terms: { type: 'drop_in', valid: { starts: 'purchase', lasts: { type: 'months', count: 12 } } },
  copy: { en: { name: 'One massage', summary: '' } },
  digital: 'none',
  client_level_id: null,
  tax_rate_id: null,
  on_sale: false,
  coverage: [
    {
      service_id: 'svc_2',
      service_tag_id: null,
      appointment_option_id: null,
      studio_id: null,
      includes_video: false,
    },
  ],
  prices: [
    {
      price_id: 'prc_1',
      amount: 9_000,
      from: '2027-01-01T00:00:00Z',
      audience: { type: 'everyone' },
    },
  ],
  version: 1,
};
const seller: Schemas['Seller'] = { merchant_id: 'mer_1', name: 'Harbour', currency: 'USD' };
const answers = {
  ...office,
  '/api/v1/services': { items: [massage] },
  '/api/v1/products/office': { items: [visit], sellers: [seller] },
  '/api/v1/appointments/options/office': { items: [] },
};
const pick = async (label: string | RegExp, value: string) => {
  fireEvent.change(await screen.findByLabelText(label), { target: { value } });
};

it('adds a price, and says what is no amount', async () => {
  const CREATE = '/api/v1/products/create';
  const sent = open('/settings/private', {
    ...answers,
    '/api/v1/products/office': { items: [], sellers: [seller] },
    [CREATE]: {},
  });
  expect(await screen.findByText('First add a price.')).toBeTruthy();
  await press('Add a price');
  await type('What it is called', 'One massage');
  await type('Price, in USD', '9O');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('Price, in USD', '90.5');
  await press('Save');
  expect(sent).toMatchObject([
    {
      path: CREATE,
      input: { price: 9_050, on_sale: false, coverage: [{ service_id: 'svc_2' }] },
    },
  ]);
});

it('adds a kind of private session, with whom and where', async () => {
  const sent = open('/settings/private', {
    ...answers,
    '/api/v1/appointments/options/create': {},
  });
  expect(await screen.findByText('One massage · $90.00')).toBeTruthy();
  await press('Add a kind of session');
  await type('Name', '45 minutes');
  await pick('How clients book it', 'ask_first');
  fireEvent.click(await screen.findByLabelText('Bo Lee'));
  fireEvent.click(await screen.findByLabelText('Blue room'));
  await type('Minutes', '');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await type('Minutes', '45');
  await press('Save');
  expect(sent).toMatchObject([
    {
      input: {
        option: {
          service_id: 'svc_2',
          product_id: 'prd_1',
          copy: { en: { name: '45 minutes' } },
          minutes: 45,
          way: 'ask_first',
          held_at: 'studio',
          room_ids: ['rom_1'],
          staff: [{ person_id: 'per_2', own_product_id: null }],
        },
      },
    },
  ]);
});

it('leaves what belongs to the whole business to whoever runs it', async () => {
  const me = { ...ana, permissions: [{ permission: 'offer.edit', studio_id: 'stu_1' }] };
  open('/settings/private', { ...answers, '/api/v1/me': me });
  expect(await screen.findByText(/Only someone who runs the whole business/)).toBeTruthy();
});

const rules: Schemas['RuleSet'] = {
  opens_days: 60,
  closes_minutes: 0,
  cancel_minutes: 720,
  late_cancel: 'keep_use',
  no_show: 'keep_use',
  waitlist: 'book_them',
  waitlist_most: 20,
  offer_minutes: 120,
  quiet_minutes: 90,
  extra_days: 7,
  without_pass: 'refuse',
  remind_hours: 24,
};

it('changes the booking rules of a studio, and leaves the rest as it was', async () => {
  const sent = open('/settings/rules', {
    ...answers,
    '/api/v1/studios/booking-rules': { rules, version: 5 },
    '/api/v1/studios/booking-rules/set': {},
  });
  expect(await screen.findByText('12 hours')).toBeTruthy();
  await press('Change');
  const free = /^Cancelling is free until this long before the start$/;
  await pick(free, '1.5');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await pick(free, '2');
  await pick('Cancelling is free until this long before the start: in', 'days');
  await press('Save');
  expect(sent).toEqual([
    expect.objectContaining({
      input: { studio_id: 'stu_1', version: 5, rules: { ...rules, cancel_minutes: 2_880 } },
    }),
  ]);
});

const waiver: Schemas['FormInfo'] = {
  form_id: 'frm_1',
  kind: 'waiver',
  name: 'Waiver 2027',
  asked_for: { type: 'services', service_ids: [] },
  published: null,
  draft: {
    edition: 1,
    content: {
      copy: { en: { title: 'Before you begin', text: 'I take part at my own risk.' } },
      questions: [
        {
          key: 'injury',
          ask: { en: 'Any injury?' },
          kind: { type: 'text' },
          required: true,
          sensitive: true,
        },
      ],
    },
    valid_days: null,
  },
  version: 2,
};

it('writes a form with questions', async () => {
  const sent = open('/settings/forms', {
    ...answers,
    '/api/v1/forms/office': { items: [] },
    '/api/v1/forms/create': [
      refused('wrong_fields', [{ field: 'content.questions', code: 'wrong_form' }]),
      {},
    ],
  });
  await press('Add a form');
  await pick('What it is', 'intake');
  await type('What you call it', 'First visit');
  await type('Title', 'About you');
  await press('Save');
  expect(await screen.findByText('Questions: This does not fit here.')).toBeTruthy();
  await press('Add a question');
  await press('Add a question');
  await press('Take out question 1');
  await type('What you ask', 'How did you hear of us?');
  await pick('How it is answered', 'one_of');
  await type('The answers, one on each line', 'A friend\n\n The web ');
  fireEvent.click(await screen.findByLabelText('It has to be answered'));
  await press('Save');
  expect(sent[1]?.input).toEqual({
    kind: 'intake',
    name: 'First visit',
    content: {
      copy: { en: { title: 'About you', text: '' } },
      questions: [
        {
          key: 'question_2',
          ask: { en: 'How did you hear of us?' },
          kind: { type: 'one_of', options: [{ en: 'A friend' }, { en: 'The web' }] },
          required: true,
          sensitive: false,
        },
      ],
    },
    valid_days: null,
  });
});

it('publishes exactly what it showed, and asks it before what was chosen', async () => {
  const sent = open('/settings/forms', {
    ...answers,
    '/api/v1/forms/office': { items: [waiver] },
    '/api/v1/forms/publish': {},
    '/api/v1/forms/services/set': {},
    '/api/v1/forms/change': {},
  });
  await press('Publish: Waiver 2027');
  expect(await screen.findByText('I take part at my own risk.')).toBeTruthy();
  expect(screen.getByText('Any injury?')).toBeTruthy();
  await press('Publish');
  await press('When it is asked: Waiver 2027');
  fireEvent.click(await screen.findByLabelText('Massage'));
  await press('Save');
  await press('Change: Waiver 2027');
  await press('Save');
  const { content } = waiver.draft ?? {};
  expect(sent).toMatchObject([
    { input: { content, sign_again: 'everyone', version: 2 } },
    { input: { asked_for: { type: 'services', service_ids: ['svc_2'] }, version: 2 } },
    // Nothing is lost by opening it and saving it.
    { input: { content, name: 'Waiver 2027', version: 2 } },
  ]);
});
