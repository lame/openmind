// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { office } from '../../testing/harbour-week.ts';
import { ana, goOn, open, press, refused, type } from '../../testing/screen.tsx';
import { covers, ratesOn, surelyCovers } from './visit-prices.tsx';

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
      amount: cents(9_000),
      from: '2027-01-01T00:00:00Z',
      audience: { type: 'everyone' },
    },
  ],
  version: 1,
};
const seller: Schemas['Seller'] = {
  merchant_id: 'mer_1',
  name: 'Harbour',
  currency: 'USD',
  time_zone: 'America/New_York',
};
const option: Schemas['OfficeOption'] = {
  appointment_option_id: 'apo_1',
  version: 9,
  option: {
    service_id: 'svc_2',
    product_id: 'prd_1',
    copy: { en: { name: '45 minutes', summary: '' } },
    minutes: 45,
    people_max: 1,
    held_at: 'studio',
    before_minutes: 0,
    after_minutes: 0,
    way: 'at_once',
    paid: 'at_booking',
    pay_days: null,
    deposit: null,
    uses: 1,
    position: 3,
    room_ids: [],
    staff: [{ person_id: 'per_2', own_product_id: null }],
  },
};

const tax: Schemas['TaxRateInfo'] = {
  tax_rate_id: 'tax_1',
  merchant_id: 'mer_1',
  name: 'City',
  rate_millionths: 88_750,
  from: '2026-01-01',
  until: null,
};
const answers = {
  ...office,
  '/api/v1/services': { items: [massage] },
  '/api/v1/products/office': { items: [visit], sellers: [seller] },
  '/api/v1/appointments/options/office': { items: [] },
  '/api/v1/tax-rates': { items: [] },
};
const pick = async (label: string | RegExp, value: string) => {
  fireEvent.change(await screen.findByLabelText(label), { target: { value } });
};

it('adds a price, and says what is no amount', async () => {
  const CREATE = '/api/v1/products/create';
  const sent = open('/settings/private', {
    ...answers,
    '/api/v1/products/office': { items: [], sellers: [seller] },
    '/api/v1/tax-rates': { items: [tax] },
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
  await pick('Tax on it', 'tax_1');
  await press('Save');
  expect(sent).toMatchObject([
    {
      path: CREATE,
      input: {
        price: 9_050,
        tax_rate_id: 'tax_1',
        on_sale: false,
        coverage: [{ service_id: 'svc_2' }],
      },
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
  await type('Minutes', '');
  await press('Next');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  await type('Minutes', '45');
  await goOn(2);
  await pick('How clients book it', 'ask_first');
  fireEvent.click(await screen.findByLabelText('Blue room'));
  await goOn(3);
  fireEvent.click(await screen.findByLabelText('Bo Lee'));
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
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

it('offers only prices that pay for it, everyone once, and keeps what a colleague did', async () => {
  const [now] = visit.prices;
  const later = { ...now, price_id: 'prc_2', amount: 7_000, from: '2027-06-01T00:00:00Z' };
  const [line] = visit.coverage;
  const own = {
    ...visit,
    product_id: 'prd_2',
    copy: { en: { name: 'With Bo', summary: '' } },
    prices: [now, later],
  };
  const lesson = {
    ...visit,
    product_id: 'prd_3',
    copy: { en: { name: 'One class', summary: '' } },
    coverage: [{ ...line, service_id: 'svc_1' }],
  };
  const [bay] = office['/api/v1/places'].items;
  const second = {
    ...bay,
    studio: { ...bay?.studio, studio_id: 'stu_2', name: 'Hill' },
    rooms: [],
  };
  const sent = open('/settings/private', {
    ...answers,
    '/api/v1/places': { items: [bay, second] },
    '/api/v1/products/office': { items: [lesson, visit, own], sellers: [seller] },
    '/api/v1/appointments/options/office': { items: [option] },
    '/api/v1/appointments/options/change': {},
  });
  await press('Change: Massage, 45 minutes');
  const price = await screen.findByLabelText('What it costs');
  expect([...price.children].map((one) => one.textContent)).toEqual([
    'One massage · $90.00',
    'With Bo · $90.00',
  ]);
  expect(await screen.findAllByLabelText('Bo Lee')).toHaveLength(1);
  await pick('What it costs with Bo Lee', 'prd_2');
  await type('Visits it takes from a pass', '0');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await type('Visits it takes from a pass', '2');
  await press('Save');
  expect(sent).toMatchObject([
    {
      input: {
        version: 9,
        option: { uses: 2, position: 3, staff: [{ person_id: 'per_2', own_product_id: 'prd_2' }] },
      },
    },
  ]);
});

it('waits for everyone who can give it, so that nobody is left out by a slow answer', async () => {
  const staff = [{ person_id: 'per_9', own_product_id: 'prd_1' }];
  const gone: Schemas['OfficeOption'] = { ...option, option: { ...option.option, staff } };
  const changed = {
    ...answers,
    '/api/v1/appointments/options/office': { items: [gone] },
    '/api/v1/appointments/options/change': {},
  };
  open('/settings/private', { ...changed, '/api/v1/instructors/staff': refused('not_allowed') });
  await press('Change: Massage, 45 minutes');
  expect(await screen.findByRole('alert')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Save' })).toBeNull();
  cleanup();

  const sent = open('/settings/private', changed);
  await press('Change: Massage, 45 minutes');
  expect(await screen.findByLabelText('Someone who is no longer in the team')).toBeTruthy();
  await press('Save');
  expect(sent).toMatchObject([{ input: { option: { staff: [{ person_id: 'per_9' }] } } }]);
});

it('knows which visits pay for a session', () => {
  const [line] = visit.coverage;
  const named = (names: object): Schemas['ProductInfo'] => ({
    ...visit,
    coverage: line === undefined ? [] : [{ ...line, service_id: null, ...names }],
  });
  const own = { service_id: 'svc_2' };
  const cases: [object, boolean, boolean][] = [
    [{}, false, false],
    [own, true, true],
    [{ service_id: 'svc_1' }, false, false],
    [{ service_id: 'svc_1', service_tag_id: 'tag_1' }, false, false],
    [{ ...own, appointment_option_id: 'apo_2' }, false, false],
    [{ appointment_option_id: 'apo_1' }, true, true],
    [{ service_tag_id: 'tag_1' }, true, false],
    [{ ...own, studio_id: 'stu_1' }, true, false],
  ];
  for (const [names, may, surely] of cases) {
    expect(covers('svc_2', 'apo_1')(named(names))).toBe(may);
    expect(surelyCovers('svc_2', 'apo_1')(named(names))).toBe(surely);
  }
});

it('offers one tax for each name, as it is today', () => {
  const rate = (tax_rate_id: string, name: string, from: string, until: string | null = null) => ({
    ...tax,
    tax_rate_id,
    name,
    from,
    until,
  });
  const rates = [
    rate('old', 'City', '2020-01-01'),
    rate('now', 'City', '2027-01-01'),
    rate('back', 'City', '2027-06-01', '2027-05-31'),
    rate('first', 'Gone', '2020-01-01'),
    rate('last', 'Gone', '2026-01-01', '2026-12-31'),
    rate('soon', 'New', '2027-02-01'),
    { ...rate('other', 'Else', '2020-01-01'), merchant_id: 'mer_2' },
  ];
  const offered = ratesOn(rates, 'mer_1', '2027-01-05').map(({ tax_rate_id }) => tax_rate_id);
  expect(offered).toEqual(['now', 'soon']);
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
  late_fee: cents(0),
  no_show_fee: cents(0),
  fee_for: 'no_limit',
  waitlist: 'book_them',
  waitlist_most: 20,
  offer_minutes: 120,
  quiet_minutes: 90,
  extra_days: 7,
  without_pass: 'refuse',
  unpaid_class: 'email_bill',
  remind_hours: 24,
  own_check_in: 'off',
};

it('changes the booking rules of a studio, and leaves the rest as it was', async () => {
  const sent = open('/settings/rules', {
    ...answers,
    '/api/v1/studios/booking-rules': { rules, version: 5, currency: 'USD' },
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

it('sets how much the desk takes off a sale by itself', async () => {
  const SET = '/api/v1/studios/desk-rules/set';
  const sent = open('/settings/rules', {
    ...answers,
    '/api/v1/me': {
      ...ana,
      permissions: [{ permission: 'offer.edit' }, { permission: 'passes.adjust' }],
    },
    '/api/v1/studios/desk-rules': { rules: { discount_most: 2_000 }, version: 5 },
    [SET]: {},
  });
  expect(await screen.findByText('20%')).toBeTruthy();
  await press('Change: Sales at the desk, Bay');
  await pick(/^The most that the desk takes off/, '120');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await pick(/^The most that the desk takes off/, '12.5');
  await press('Save');
  expect(sent).toMatchObject([
    { path: SET, input: { studio_id: 'stu_1', version: 5, rules: { discount_most: 1_250 } } },
  ]);
});

it('sets a fee for a late cancel, and says who pays it', async () => {
  const withFee = { ...rules, no_show: 'fee', no_show_fee: 2_000 };
  const sent = open('/settings/rules', {
    ...answers,
    '/api/v1/studios/booking-rules': { rules: withFee, version: 5, currency: 'USD' },
    '/api/v1/studios/booking-rules/set': {},
  });
  expect(await screen.findByText('They pay $20.00, and get the visit back')).toBeTruthy();
  expect(screen.getByText(/Only who has a pass without a limit/)).toBeTruthy();
  await press('Change');
  await pick('After a late cancel', 'fee');
  await pick(/^Fee for a late cancel/, '15');
  await pick('Who pays a fee', 'everyone');
  await press('Save');
  expect(sent.at(-1)?.input).toMatchObject({
    rules: { late_cancel: 'fee', late_fee: 1_500, no_show_fee: 2_000, fee_for: 'everyone' },
  });
});

it('keeps that people pay online when another rule changes', async () => {
  const online = { ...rules, without_pass: 'pay_online' };
  const sent = open('/settings/rules', {
    ...answers,
    '/api/v1/studios/booking-rules': { rules: online, version: 5, currency: 'USD' },
    '/api/v1/studios/booking-rules/set': {},
  });
  expect(await screen.findByText('They pay online while the place is kept')).toBeTruthy();
  await press('Change');
  await pick('Cancelling is free until this long before the start: in', 'days');
  await press('Save');
  expect(sent.at(-1)?.input).toMatchObject({ rules: { without_pass: 'pay_online' } });
});

it('keeps that clients check themselves in when another rule changes', async () => {
  const on = { ...rules, own_check_in: 'on' };
  const sent = open('/settings/rules', {
    ...answers,
    '/api/v1/studios/booking-rules': { rules: on, version: 5, currency: 'USD' },
    '/api/v1/studios/booking-rules/set': {},
  });
  expect(await screen.findByText('12 hours')).toBeTruthy();
  await press('Change');
  await pick('Cancelling is free until this long before the start: in', 'days');
  await press('Save');
  expect(sent.at(-1)?.input).toMatchObject({ rules: { own_check_in: 'on' } });
});

it('keeps the bill of an unpaid class off the email when the studio says so', async () => {
  const sent = open('/settings/rules', {
    ...answers,
    '/api/v1/studios/booking-rules': { rules, version: 5, currency: 'USD' },
    '/api/v1/studios/booking-rules/set': {},
  });
  expect(await screen.findByText('They get a bill by email a day later')).toBeTruthy();
  await press('Change');
  await pick('When someone came to a class and did not pay', 'list_bill');
  await press('Save');
  expect(sent.at(-1)?.input).toMatchObject({ rules: { unpaid_class: 'list_bill' } });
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

it('does not lose a text whose title is missing', async () => {
  const sent = open(
    '/settings/forms',
    { ...answers, '/api/v1/forms/office': { items: [] }, '/api/v1/forms/create': {} },
    { language: 'es' },
  );
  await press('Agregar un formulario');
  await type('Cómo lo llamas', 'Relevo');
  await type('Título · inglés', 'Waiver');
  await type('Texto · español', 'Participo bajo mi responsabilidad.');
  await press('Agregar una pregunta');
  await type('Qué preguntas · inglés', 'Any injury?');
  await press('Guardar');
  expect(await screen.findByText('Falta esto.')).toBeTruthy();
  await type('Título · español', 'Relevo');
  await press('Guardar');
  expect(await screen.findByText('Falta esto.')).toBeTruthy();
  expect(sent).toEqual([]);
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

it('gives an invoice its days to be paid, and nothing else', async () => {
  const change = '/api/v1/appointments/options/change';
  const offered = {
    ...answers,
    '/api/v1/appointments/options/office': { items: [option] },
    [change]: {},
  };
  const sent = open('/settings/private', offered);
  await press('Change: Massage, 45 minutes');
  await screen.findByLabelText('When it is paid');
  expect(screen.queryByLabelText('Days to pay an invoice')).toBeNull();
  await press('Save');
  expect(sent).toMatchObject([{ input: { option: { paid: 'at_booking', pay_days: null } } }]);
  cleanup();

  const later = open('/settings/private', offered);
  await press('Change: Massage, 45 minutes');
  await screen.findByLabelText('When it is paid');
  await pick('When it is paid', 'invoice');
  await type('Days to pay an invoice', '30');
  await press('Save');
  expect(later).toMatchObject([{ input: { option: { paid: 'invoice', pay_days: 30 } } }]);
});

it('asks for a deposit, which is an amount', async () => {
  const sent = open('/settings/private', {
    ...answers,
    '/api/v1/appointments/options/office': { items: [option] },
    '/api/v1/appointments/options/change': {},
  });
  await press('Change: Massage, 45 minutes');
  await pick('When it is paid', 'deposit');
  await press('Save');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('Deposit, in USD', '30');
  await pick('If they cancel late or do not come', 'never');
  await press('Save');
  expect(sent).toMatchObject([
    {
      input: {
        option: { paid: 'deposit', pay_days: null, deposit: { amount: 3_000, kept: 'never' } },
      },
    },
  ]);
});
