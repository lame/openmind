// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import {
  client,
  free,
  hour,
  openClass,
  outside,
  tenVisits,
  usesPass,
  visit,
} from '../../testing/harbour-visits.ts';
import { alertText, ana, NEVER, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const OPTIONS = '/api/v1/bookings/options';
const CREATE = '/api/v1/bookings/create';
const booked: Schemas['BookingOptions'] = { ...usesPass, outlook: 'booked', state: 'booked' };
const gus: Schemas['Guardianship'] = {
  person_id: 'per_7',
  given_name: 'Gus',
  family_name: 'Diaz',
  can_book: true,
  can_pay: true,
};

const openTheClass = async () => {
  fireEvent.click(await screen.findByRole('button', { name: /Slow Flow/ }));
};
const pick = async (label: string, value: string) => {
  fireEvent.change(await screen.findByLabelText(label), { target: { value } });
};

it('books a class with a pass, and says so', async () => {
  const sent = open('/', {
    ...client,
    [OPTIONS]: [usesPass, booked],
    [CREATE]: { booking_id: 'bok_1', state: 'booked', kept_until: null },
  });
  await openTheClass();
  expect(await screen.findByText(/10 visits · 7 visits left · until June 30, 2027/)).toBeTruthy();
  expect(
    screen.getByText(/too late to cancel this for free. If you cancel, the visit is used up/),
  ).toBeTruthy();
  await press('Book');
  expect(await screen.findByText('Booked')).toBeTruthy();
  expect(sent).toMatchObject([
    { path: CREATE, input: { session_id: 'ses_1', person_id: 'per_1', wait: false } },
  ]);
});

it('lets someone with two passes choose, and books for a child', async () => {
  const other = { pass: { ...tenVisits, pass_id: 'pas_2', left: null }, problem: null };
  const sent = open('/', {
    ...client,
    '/api/v1/me/family': { items: [gus, { ...gus, person_id: 'per_8', can_book: false }] },
    [OPTIONS]: { ...usesPass, passes: [...usesPass.passes, other] },
    [CREATE]: { booking_id: 'bok_1', state: 'booked', kept_until: null },
  });
  await openTheClass();
  const whom = await screen.findByLabelText('For whom');
  expect(
    within(whom)
      .getAllByRole('option')
      .map((one) => one.textContent),
  ).toEqual(['Ana Diaz (you)', 'Gus Diaz']);
  await pick('For whom', 'per_7');
  await pick('Take the visit from', 'pas_2');
  await press('Book');
  expect(sent).toMatchObject([{ input: { person_id: 'per_7', pass_id: 'pas_2' } }]);
});

it('asks a visitor to sign in where they are', async () => {
  open('/', outside);
  await openTheClass();
  expect(await screen.findByText(/your email is enough/)).toBeTruthy();
  expect(screen.getByLabelText('Email')).toBeTruthy();
});

it('offers the waitlist of a full class', async () => {
  const sent = open('/', {
    ...client,
    '/api/v1/schedule': { items: [{ ...openClass, places_left: 0 }], time_zone: 'x' },
    [OPTIONS]: { ...usesPass, outlook: 'can_wait' },
    [CREATE]: { booking_id: 'bok_1', state: 'waitlisted', kept_until: null },
  });
  expect(await screen.findByText('Full')).toBeTruthy();
  await openTheClass();
  await press('Join the waitlist');
  expect(sent).toMatchObject([{ path: CREATE, input: { wait: true } }]);
});

it('says why something cannot be booked', async () => {
  const no = { ...usesPass, outlook: 'not_possible', passes: [] };
  open('/', { ...client, [OPTIONS]: { ...no, problem: 'no_usable_pass' } });
  await openTheClass();
  expect(await screen.findByText(/no pass that can be used.*ask the studio/)).toBeTruthy();
  cleanup();
  open('/', { ...client, [OPTIONS]: { ...no, problem: 'no_usable_pass', offers: ['prd_1'] } });
  await openTheClass();
  const toPrices = await screen.findByRole('link', { name: 'See the prices' });
  expect(toPrices.getAttribute('href')).toBe('/prices?studio=stu_1&only=prd_1');
  expect(screen.queryByText(/ask the studio/)).toBeNull();
  cleanup();
  const early = { problem: 'not_open_yet', opens_at: '2027-02-01T14:00:00Z' };
  open('/', { ...client, [OPTIONS]: { ...no, ...early } });
  await openTheClass();
  expect(await screen.findByText(/opens on Monday, February 1, 9:00\sAM/)).toBeTruthy();
});

it('asks how to attend what is held in both ways', async () => {
  const [service] = outside['/api/v1/services'].items;
  const sent = open('/', {
    ...client,
    '/api/v1/services': { items: [{ ...service, delivery: 'hybrid' }] },
    '/api/v1/schedule': { items: [{ ...openClass, online: true }], time_zone: 'x' },
    [OPTIONS]: { ...usesPass, outlook: 'pay_at_desk', passes: [], pass_id: null },
    [CREATE]: { booking_id: 'bok_1', state: 'booked', kept_until: null },
  });
  await openTheClass();
  fireEvent.click(await screen.findByLabelText('Online'));
  expect(await screen.findByText(/^You pay at the studio\./)).toBeTruthy();
  await press('Book');
  expect(sent).toMatchObject([{ input: { attendance: 'online', pass_id: null } }]);
});

const products = (...ids: string[]) => ({
  items: ids.map((product_id) => ({
    product_id,
    merchant_id: 'mer_1',
    copy: { en: { name: `Visit ${product_id}` } },
    currency: 'USD',
    price: 2_500,
    new_client_price: null,
    tax_mode: 'none',
    tax_rate_millionths: 0,
    coverage: [],
    terms: {
      type: 'drop_in',
      valid: { lasts: { type: 'days', count: 60 }, starts: 'purchase' },
    },
  })),
});
const payNow: Schemas['BookingOptions'] = {
  ...usesPass,
  outlook: 'pay_now',
  passes: [],
  pass_id: null,
  offers: ['prd_1'],
};
const held: Schemas['BookingOptions'] = {
  ...payNow,
  outlook: 'booked',
  state: 'held',
  booking_id: 'bok_1',
};
const START = '/api/v1/checkout/start';
const forThePlace = {
  path: START,
  input: { booking_id: 'bok_1', lines: [{ product_id: 'prd_1', for_person_id: 'per_1' }] },
};

it('keeps the place, and goes on to pay for it', async () => {
  const leave = vi.fn();
  const sent = open(
    '/',
    {
      ...client,
      [OPTIONS]: [payNow, held],
      [CREATE]: { booking_id: 'bok_1', state: 'held', kept_until: '2027-01-05T14:10:00Z' },
      '/api/v1/products': products('prd_1', 'prd_2'),
      [START]: { order: { order_id: 'ord_1' } },
    },
    { leave },
  );
  await openTheClass();
  expect(await screen.findByText(/for 10 minutes/)).toBeTruthy();
  await press('Keep my place and pay');
  expect(await screen.findByText('Visit prd_1')).toBeTruthy();
  // It does not pay for this class, so it is not offered here.
  expect(screen.queryByText('Visit prd_2')).toBeNull();
  await press('Buy Visit prd_1');
  await waitFor(() => {
    expect(leave).toHaveBeenCalledWith('/pay/ord_1');
  });
  expect(sent).toMatchObject([{ path: CREATE }, forThePlace]);
});

it('sends to the studio when nothing here pays for the class', async () => {
  open('/', { ...client, [OPTIONS]: { ...payNow, offers: [] } });
  await openTheClass();
  expect(await screen.findByText(/ask the studio for a pass/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /Keep my place/ })).toBeNull();
});

it('lets someone pay later for a place that is still kept', async () => {
  const kept = { ...visit, state: 'held', kept_until: '2027-01-05T14:10:00Z' };
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/bookings': { coming: [kept], past: [] },
    [OPTIONS]: held,
    '/api/v1/products': products('prd_1'),
    [START]: { order: { order_id: 'ord_1' } },
  });
  expect(await screen.findByText(/Kept for you until .*9:10\sAM/)).toBeTruthy();
  await press('Pay for it');
  await press('Buy Visit prd_1');
  await waitFor(() => {
    expect(sent).toMatchObject([forThePlace]);
  });
});

it('keeps the time of a private session, and pays the deposit that the server knows', async () => {
  const leave = vi.fn();
  const deposit = { amount: 3_000, kept: 'never' };
  const sent = open(
    '/book?option=apo_1',
    {
      ...client,
      '/api/v1/appointments/options': { items: [{ ...hour, paid: 'deposit', deposit }] },
      '/api/v1/appointments/book': { booking_id: 'bok_1', state: 'held', kept_until: null },
      [START]: { order: { order_id: 'ord_1' } },
    },
    { leave },
  );
  fireEvent.click(await screen.findByRole('button', { name: /^9:00\sAM/ }));
  expect(await screen.findByText(/a deposit of \$30.00 now/)).toBeTruthy();
  await press('Book');
  expect(await screen.findByText(/booked once you have paid/)).toBeTruthy();
  expect(screen.queryByText(/It is booked\./)).toBeNull();
  await press('Pay for it');
  await waitFor(() => {
    expect(leave).toHaveBeenCalledWith('/pay/ord_1');
  });
  expect(sent.at(-1)).toMatchObject({ path: START, input: { booking_id: 'bok_1', lines: [] } });
});

it.each([
  [{ paid: 'deposit', adds_tax: true }, /a deposit of \$30.00 plus tax now/],
  // Never more than the session costs.
  [{ paid: 'deposit', price: 2_000 }, /you pay \$20.00 now/],
  [{ paid: 'at_booking', deposit: null }, /you pay \$120.00 now/],
  [{ paid: 'at_booking', deposit: null, takes_cards: false }, /ask the studio first/],
  [{ paid: 'at_booking', deposit: null, price: null }, /ask the studio first/],
])('says before booking what is due now: %j', async (option, said) => {
  const deposit = { amount: 3_000, kept: 'never' };
  open('/book?option=apo_1', {
    ...client,
    '/api/v1/appointments/options': { items: [{ ...hour, deposit, ...option }] },
  });
  fireEvent.click(await screen.findByRole('button', { name: /^9:00\sAM/ }));
  expect(await screen.findByText(said)).toBeTruthy();
});

it('pays later for a private session that is still kept', async () => {
  const kept = { ...visit, appointment_option_id: 'apo_1', state: 'held', kept_until: null };
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/bookings': { coming: [kept], past: [] },
    [START]: { order: { order_id: 'ord_1' } },
  });
  await press('Pay for it');
  await waitFor(() => {
    expect(sent).toMatchObject([{ path: START, input: { booking_id: 'bok_1', lines: [] } }]);
  });
});

it('marks in the week what the reader has booked', async () => {
  open('/', { ...client, '/api/v1/me/bookings': { coming: [visit], past: [] } });
  expect(await screen.findByText('Booked')).toBeTruthy();
});

it('shows what is booked, and cancels it', async () => {
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/bookings': {
      coming: [visit],
      past: [{ ...visit, booking_id: 'bok_0', state: 'attended' }],
    },
    '/api/v1/bookings/cancel': { state: 'cancelled', visit_returned: true },
  });
  expect(await screen.findByText('Booked · with Bo')).toBeTruthy();
  expect(screen.getAllByText(/Thursday, January 7, 6:00\sPM/)).toHaveLength(2);
  await press('Cancel it: Slow Flow');
  expect(
    await screen.findByText(/still cancel for free, until Thursday, January 7, 6:00/),
  ).toBeTruthy();
  // Whoever only looked can leave.
  await press('Close');
  expect(sent).toEqual([]);
  await press('Cancel it: Slow Flow');
  await press('Cancel it');
  expect(sent).toMatchObject([{ path: '/api/v1/bookings/cancel', input: { booking_id: 'bok_1' } }]);
});

it('warns before a late cancel, and takes a place that is offered', async () => {
  const late = { ...visit, cancel_until: '2027-01-05T13:00:00Z' };
  const offered: Schemas['Visit'] = {
    ...visit,
    booking_id: 'bok_2',
    state: 'offered',
    kept_until: '2027-01-05T15:00:00Z',
  };
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/bookings': { coming: [offered, late], past: [] },
    [CREATE]: { booking_id: 'bok_2', state: 'booked', kept_until: null },
  });
  expect(await screen.findByText(/Kept for you until Tuesday, January 5, 10:00\sAM/)).toBeTruthy();
  await press('Take the place');
  expect(sent).toMatchObject([{ path: CREATE, input: { session_id: 'ses_1' } }]);
  await press('Cancel it: Slow Flow');
  expect(await screen.findByText(/too late to cancel for free/)).toBeTruthy();
});

it('moves a private session to another free time', async () => {
  const session = { ...visit, appointment_option_id: 'apo_1', can_move: true };
  const now = {
    ...free('10:00'),
    when: { ...free('10:00').when, starts_at: visit.when.starts_at },
  };
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/bookings': { coming: [session], past: [] },
    '/api/v1/appointments/times': {
      items: [free('09:00'), now, free('11:00', 'ask_first')],
      time_zone: 'America/New_York',
    },
    '/api/v1/appointments/move': {},
  });
  await press('Move it: Slow Flow, One hour');
  const nine = await screen.findByRole('button', { name: /9:00\sAM/ });
  expect(screen.queryByRole('button', { name: /10:00\sAM|11:00\sAM/ })).toBeNull();
  fireEvent.click(nine);
  // Nothing moves before both times were shown.
  const step = screen.getByRole('group', { name: 'Is this right?' });
  expect(document.activeElement).toBe(step);
  expect(step.textContent).toMatch(/NowThursday, January 7, 6:00\sPMNewWednesday, January 6, 9:00/);
  expect(sent).toEqual([]);
  await press('Move it');
  await screen.findByText('Booked · with Bo');
  expect(sent).toMatchObject([
    {
      path: '/api/v1/appointments/move',
      input: { booking_id: 'bok_1', starts_at: '2027-01-06T14:00:00Z' },
    },
  ]);
});

const other: Schemas['ClassToChangeTo'] = {
  session_id: 'ses_2',
  service_id: visit.service_id,
  when: free('11:00').when,
  instructor_id: 'per_2',
  attendance: 'in_person',
  pass_id: 'pas_1',
  cancel_until: '2027-01-06T04:00:00Z',
};
const fitting: Schemas['ClassesToChangeTo'] = {
  time_zone: visit.time_zone,
  free_until: visit.cancel_until,
  late: null,
  items: [other],
};
const CHOOSE = /^Choose: Slow Flow, Wednesday, January 6, 11:00\sAM/;

it('changes a class to another one, once both were shown', async () => {
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/bookings': { coming: [{ ...visit, can_change: true }], past: [] },
    '/api/v1/bookings/change-to': fitting,
    '/api/v1/bookings/change': {},
  });
  await press('Change class: Slow Flow');
  fireEvent.click(await screen.findByRole('button', { name: CHOOSE }));
  expect(await screen.findByText(/The change costs nothing if you make it until/)).toBeTruthy();
  expect(screen.getByText(/It is paid with: 10 visits/)).toBeTruthy();
  expect(screen.getByRole('group', { name: 'Is this right?' }).textContent).toMatch(
    /NowSlow Flow, Thursday, January 7, 6:00\sPMNewSlow Flow, Wednesday, January 6, 11:00\sAM/,
  );
  // Whoever goes back can choose again.
  await press('Choose something else');
  expect(document.activeElement).toBe(screen.getByRole('group', { name: 'Choose another class' }));
  fireEvent.click(await screen.findByRole('button', { name: CHOOSE }));
  await press('Change class');
  expect(sent).toMatchObject([
    {
      path: '/api/v1/bookings/change',
      input: { booking_id: 'bok_1', session_id: 'ses_2', attendance: 'in_person' },
    },
  ]);
});

it('says what a late change costs, and that no class fits', async () => {
  const late: Schemas['LateCost'] = { loss: 'visit', fee: null };
  open('/bookings', {
    ...client,
    '/api/v1/me/bookings': { coming: [{ ...visit, can_change: true }], past: [] },
    '/api/v1/bookings/change-to': [
      { ...fitting, late },
      { ...fitting, items: [] },
    ],
  });
  await press('Change class: Slow Flow');
  fireEvent.click(await screen.findByRole('button', { name: CHOOSE }));
  expect(
    await screen.findByText(/too late to change for free.*The visit is used up\./),
  ).toBeTruthy();
  await press('Choose something else');
  await press('Later week');
  expect(await screen.findByText(/there is no class that you can change to/)).toBeTruthy();
});

it('keeps a late cancel in sight, with what it cost', async () => {
  const gone: Schemas['Visit'] = { ...visit, state: 'late_cancelled' };
  const fee = { amount: cents(1_605), currency: 'USD', due_at: '2027-01-08T05:00:00Z' };
  const coming: Schemas['Visit'][] = [
    { ...gone, late: { loss: 'visit', fee: null } },
    { ...gone, booking_id: 'bok_2', late: { loss: 'fee', fee } },
    { ...gone, booking_id: 'bok_3', late: { loss: 'fee', fee: { ...fee, due_at: null } } },
  ];
  open('/bookings', { ...client, '/api/v1/me/bookings': { coming, past: [] } });
  expect(await screen.findByText(/^Cancelled late .*The visit was used up$/)).toBeTruthy();
  expect(screen.getByText(/a fee of \$16.05 from Friday, January 8, 12:00\sAM/)).toBeTruthy();
  expect(screen.getByText(/a fee of \$16.05$/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Cancel it/ })).toBeNull();
});

it('does not call a class booked that was cancelled late', async () => {
  const gone = { ...visit, state: 'late_cancelled' };
  open('/', { ...client, '/api/v1/me/bookings': { coming: [gone], past: [] } });
  expect(await screen.findByRole('button', { name: /Slow Flow/ })).toBeTruthy();
  expect(screen.queryByText(/Cancelled late/)).toBeNull();
});

it('says yes to a time that the studio offers', async () => {
  const request: Schemas['RequestInfo'] = {
    request_id: 'apr_1',
    studio_id: 'stu_1',
    appointment_option_id: 'apo_1',
    instructor_id: null,
    times: [],
    message: 'Mornings',
    state: 'offered',
    offer: { when: free('09:00').when, time_zone: 'America/New_York', instructor_id: 'per_2' },
    note: 'See you then',
    asked_at: '2027-01-04T14:00:00Z',
    expires_at: '2027-01-06T01:00:00Z',
    version: 2,
    client_place_id: null,
  };
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/requests': {
      items: [request, { ...request, request_id: 'apr_0', state: 'agreed' }],
    },
    '/api/v1/appointments/requests/accept': {},
  });
  expect(await screen.findByText('See you then')).toBeTruthy();
  expect(screen.getByText(/Wednesday, January 6, 9:00\sAM/)).toBeTruthy();
  expect(screen.getByText(/answer by Tuesday, January 5, 8:00\sPM/)).toBeTruthy();
  await press('Yes, book it');
  expect(sent).toMatchObject([{ input: { request_id: 'apr_1', version: 2 } }]);
});

it('fills in a waiver with its questions', async () => {
  const form: Schemas['FormToSign'] = {
    form_id: 'frm_1',
    edition: 3,
    kind: 'waiver',
    before: visit.when.starts_at,
    content: {
      copy: { en: { title: 'Waiver', text: 'First part.\n\nSecond part.' } },
      questions: [
        {
          key: 'injury',
          ask: { en: 'Any injury?' },
          kind: { type: 'yes_no' },
          required: true,
          sensitive: true,
        },
        {
          key: 'goal',
          ask: { en: 'Your goal' },
          kind: { type: 'text' },
          required: false,
          sensitive: false,
        },
        {
          key: 'from',
          ask: { en: 'How did you find us?' },
          kind: { type: 'one_of', options: [{ en: 'A friend' }, { en: 'Online' }] },
          required: false,
          sensitive: false,
        },
      ],
    },
  };
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/forms': { to_sign: [form], signed: [] },
    '/api/v1/me/forms/sign': { form_answer_id: 'fan_1' },
  });
  await press('Fill it in');
  expect(await screen.findByText(/Second part/)).toBeTruthy();
  await press('I agree');
  expect(await screen.findByText('Please look at the marked fields.')).toBeTruthy();
  fireEvent.click(screen.getByLabelText('No'));
  fireEvent.click(screen.getByLabelText('Online'));
  await type('Your full name, as your signature', 'Ana Diaz');
  await press('I agree');
  expect(sent[0]?.input).toEqual({
    person_id: 'per_1',
    form_id: 'frm_1',
    edition: 3,
    answers: { injury: { type: 'yes_no', yes: false }, from: { type: 'one_of', option: 1 } },
    signed_name: 'Ana Diaz',
  });
});

it('opens a form the client signed, with its answers and a page, and nothing to scan or remove', async () => {
  const form: Schemas['SignedForm'] = {
    counts: true,
    form_id: 'frm_1',
    kind: 'waiver',
    on_paper: false,
    pages: 1,
    signed_at: '2027-01-04T15:00:00Z',
    title: { en: 'Waiver' },
    form_answer_id: 'fan_1',
  };
  const filled: Schemas['FilledForm'] = {
    kind: 'waiver',
    content: {
      copy: { en: { title: 'Waiver', text: 'I agree to the rules.' } },
      questions: [
        {
          key: 'injury',
          ask: { en: 'Any injury?' },
          kind: { type: 'yes_no' },
          required: true,
          sensitive: false,
        },
      ],
    },
    answers: { injury: { type: 'yes_no', yes: true } },
    hidden: [],
    by_guardian: false,
    on_paper: false,
    pages: [{ address: '/api/v1/media/page-1', is_pdf: false }],
    pages_hidden: false,
    signed_at: '2027-01-04T15:00:00Z',
    signed_name: 'Ana Diaz',
  };
  open('/bookings', {
    ...client,
    '/api/v1/me/forms': { to_sign: [], signed: [form] },
    '/api/v1/me/forms/one?form_answer_id=fan_1': filled,
  });
  await press('Open: Waiver');
  expect(await screen.findByText('I agree to the rules.')).toBeTruthy();
  expect(screen.getByText('Any injury?')).toBeTruthy();
  expect(screen.getByText('Yes')).toBeTruthy();
  const picture = await screen.findByRole('img', { name: 'Page 1 of 1' });
  expect(picture.getAttribute('src')).toBe('/api/v1/media/page-1');
  expect(
    screen.queryByRole('button', { name: /Remove the scan|Scan the paper|Add pages/ }),
  ).toBeNull();
});

it('sets the reminder', async () => {
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/reminders': { hours_before: 3 },
    '/api/v1/me/reminders/set': {},
  });
  const select = await screen.findByLabelText('Remind me');
  expect(within(select).getByRole('option', { name: '3 hours before' })).toBeTruthy();
  await pick('Remind me', '48');
  expect(within(select).getByRole('option', { name: '2 days before' })).toBeTruthy();
  await pick('Remind me', '');
  expect(sent).toMatchObject([
    { input: { person_id: 'per_1', hours_before: 48 } },
    { input: { hours_before: null } },
  ]);
});

it('leads from the start to private sessions, and books a free time', async () => {
  const sent = open('/', {
    ...client,
    '/api/v1/appointments/book': { booking_id: 'bok_1', state: 'booked', kept_until: null },
  });
  fireEvent.click(await screen.findByRole('link', { name: 'Book a private session' }));
  expect(await screen.findByText(/60 min · at the studio · \$120.00/)).toBeTruthy();
  await press('Choose: Slow Flow, One hour');
  await pick('With whom', 'per_2');
  expect(await screen.findByText(/costs \$150.00/)).toBeTruthy();
  fireEvent.click(await screen.findByRole('button', { name: /^9:00\sAM/ }));
  expect(await screen.findByText(/January 6, 9:00\sAM · with Bo/)).toBeTruthy();
  await press('Book');
  expect(await screen.findByText(/It is booked/)).toBeTruthy();
  expect(sent).toMatchObject([
    {
      path: '/api/v1/appointments/book',
      input: {
        appointment_option_id: 'apo_1',
        instructor_id: 'per_2',
        person_id: 'per_1',
        starts_at: '2027-01-06T14:00:00Z',
      },
    },
  ]);
});

it('shows a visitor the free times, and asks for one that cannot be taken', async () => {
  const REQUEST = '/api/v1/appointments/requests/create';
  const asked = { request_id: 'apr_1', expires_at: '2027-01-07T00:00:00Z' };
  open('/book?option=apo_1', outside);
  fireEvent.click(await screen.findByRole('button', { name: /11:00\sAM, on request/ }));
  expect(await screen.findByText(/your email is enough/)).toBeTruthy();
  cleanup();
  const sent = open('/book?option=apo_1', { ...client, [REQUEST]: asked });
  fireEvent.click(await screen.findByRole('button', { name: /11:00\sAM, on request/ }));
  await press('Ask for this time');
  expect(await screen.findByText(/The studio has your request/)).toBeTruthy();
  await press('Close');
  await press('Ask for another time');
  await type('Day', '2027-01-08');
  await type('Time', '08:30');
  await type('What would suit you', 'Early');
  await press('Send');
  await screen.findByText(/The studio has your request/);
  expect(sent).toMatchObject([
    { path: REQUEST, input: { times: ['2027-01-06T16:00:00Z'], message: '' } },
    { path: REQUEST, input: { times: ['2027-01-08T13:30:00.000Z'], message: 'Early' } },
  ]);
});

it('asks where to come before it shows times at the client', async () => {
  const home = { client_place_id: 'cpl_1', label: 'Home', address: '1 Example Street' };
  const PLACES = '/api/v1/me/places';
  const sent = open('/book?option=apo_1', {
    ...client,
    '/api/v1/appointments/options': { items: [{ ...hour, held_at: 'client' }] },
    [PLACES]: [{ items: [] }, { items: [home] }],
    [`${PLACES}/add`]: { client_place_id: 'cpl_1' },
    '/api/v1/appointments/book': { booking_id: 'bok_1', state: 'booked', kept_until: null },
  });
  expect(await screen.findByText(/First add the place/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /9:00\sAM/ })).toBeNull();
  await press('Add a place');
  await type('What you call it', 'Home');
  await type('Address', '1 Example Street');
  await press('Save');
  fireEvent.click(await screen.findByRole('button', { name: /^9:00\sAM/ }));
  await press('Book');
  await screen.findByText(/It is booked/);
  expect(sent[1]?.input).toMatchObject({ client_place_id: 'cpl_1' });
});

it('greets nobody new without a name', async () => {
  open('/bookings', { ...client, '/api/v1/me': { ...ana, given_name: '' } });
  expect(await screen.findByLabelText('First name')).toBeTruthy();
});

it('sends no day without its time', async () => {
  const REQUEST = '/api/v1/appointments/requests/create';
  const sent = open('/book?option=apo_1', {
    ...client,
    [REQUEST]: [
      refused('wrong_fields', [{ field: 'times', code: 'wrong_form' }]),
      { request_id: 'apr_1', expires_at: '2027-01-07T00:00:00Z' },
    ],
  });
  await press('Ask for another time');
  await type('Day', '2026-01-08');
  await type('What would suit you', 'Please');
  await press('Send');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('Time', '08:30');
  await press('Send');
  // It is over, and says so where the day was typed.
  expect((await screen.findAllByText('This does not fit here.')).length).toBeGreaterThan(0);
  expect(sent).toHaveLength(1);
});

it('keeps the time that a visitor picked while they sign in', async () => {
  const sent = open('/book?option=apo_1', {
    ...client,
    '/api/v1/me': [refused('needs_sign_in'), refused('needs_sign_in'), ana],
    '/api/v1/auth/email/start': { challenge_id: 'cha_1', minutes: 10 },
    '/api/v1/auth/email/finish': { type: 'signed_in', person_id: 'per_1', needs_name: false },
    '/api/v1/appointments/book': { booking_id: 'bok_1', state: 'booked', kept_until: null },
  });
  await pick('With whom', 'per_2');
  fireEvent.click(await screen.findByRole('button', { name: /^9:00\sAM/ }));
  await type('Email', 'ana@example.com');
  await press('Email me a code');
  await type('Code', '1234 5678');
  await press('Continue');
  await press('Book');
  expect(await screen.findByText(/It is booked/)).toBeTruthy();
  expect(sent.at(-1)?.input).toMatchObject({
    person_id: 'per_1',
    instructor_id: 'per_2',
    starts_at: '2027-01-06T14:00:00Z',
  });
});

it('moves once, however often it is pressed, and only what can be moved', async () => {
  const session = { ...visit, appointment_option_id: 'apo_1' };
  const sent = open('/bookings', {
    ...client,
    '/api/v1/me/bookings': {
      coming: [
        { ...session, can_move: true },
        { ...session, booking_id: 'bok_2' },
      ],
      past: [],
    },
    '/api/v1/appointments/times': {
      items: [free('09:00'), free('10:00')],
      time_zone: 'America/New_York',
    },
    '/api/v1/appointments/move': NEVER,
  });
  // The second one is on request only, for example.
  await press('Move it: Slow Flow, One hour');
  fireEvent.click(await screen.findByRole('button', { name: /9:00\sAM/ }));
  await press('Move it');
  await press('Move it');
  expect(sent).toHaveLength(1);
});

it('says in Spanish, and with the clock it is of, what is not paid yet', async () => {
  const standing = {
    ...visit,
    standing_id: 'std_1',
    payment: 'open',
    paid_from: visit.cancel_until,
  };
  open(
    '/bookings',
    { ...client, '/api/v1/me/bookings': { coming: [standing], past: [] } },
    { language: 'es', timeZone: 'Europe/Madrid' },
  );
  expect(await screen.findByText(/^jueves, 7 de enero, .*\(America\/New York\)$/)).toBeTruthy();
  expect(screen.getByText(/^El jueves.* se usa una visita de un pase/)).toBeTruthy();
  expect(screen.queryByText(/Falta pagarlo/)).toBeNull();
});

it('says that forms and requests could not be read', async () => {
  open('/bookings', { ...client, '/api/v1/me/forms': refused('too_many_requests') });
  expect(await alertText()).toBeTruthy();
  expect(await screen.findByRole('button', { name: 'Try again' })).toBeTruthy();
});

it('has nothing to cancel once someone is checked in', async () => {
  const coming = [{ ...visit, state: 'attended' }];
  open('/bookings', { ...client, '/api/v1/me/bookings': { coming, past: [] } });
  expect(await screen.findByText(/^Attended/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Cancel it/ })).toBeNull();
});

it('shows the free times of the seven days from today, also those of next week', async () => {
  const late = free('09:00');
  const monday = { ...late, when: { ...late.when, day: '2027-01-11' } };
  open('/book?option=apo_1', {
    ...client,
    '/api/v1/appointments/times': { items: [monday], time_zone: 'America/New_York' },
  });
  expect(await screen.findByRole('button', { name: /9:00\sAM, Monday, January 11/ })).toBeTruthy();
});
