import type { Schemas } from '../api/client.ts';
import { cents } from '../domain/cents.ts';
import { bay, office, tuesday } from './harbour-week.ts';
import { ana } from './screen.tsx';

/** What a client of the made-up studio sees and has booked. It is 5 January 2027, 9:00 AM there. */

const { studio } = bay;
const { session_id, service_id, when } = tuesday;

export const openClass: Schemas['PublicSession'] = {
  session_id,
  service_id,
  when,
  room: 'Blue room',
  instructor_id: 'per_2',
  online: false,
  cancelled: false,
  places_left: 3,
  online_places_left: 0,
};

export const tenVisits: Schemas['PassInfo'] = {
  pass_id: 'pas_1',
  name: { en: '10 visits' },
  state: 'active',
  left: 7,
  granted: 10,
  until: '2027-06-30',
  of_membership: false,
  followed: false,
  stopped: false,
};

export const usesPass: Schemas['BookingOptions'] = {
  outlook: 'uses_pass',
  state: null,
  booking_id: null,
  problem: null,
  opens_at: null,
  pass_id: 'pas_1',
  passes: [{ pass: tenVisits, problem: null }],
  cancel_until: '2027-01-05T02:30:00Z',
  late_cancel_costs_visit: true,
  waitlist_books: true,
  offers: [],
};

/** Nothing but the visit is lost. */
export const noFees: Schemas['FeeTerms'] = {
  late_cancel: null,
  no_show: null,
  fee_for: 'no_limit',
  currency: 'USD',
  card: null,
  is_yours: true,
  late: null,
};

export const visit: Schemas['Visit'] = {
  booking_id: 'bok_1',
  session_id,
  service_id,
  studio_id: 'stu_1',
  appointment_option_id: null,
  standing_id: null,
  instructor_id: 'per_2',
  when: {
    day: '2027-01-07',
    time: '18:00',
    starts_at: '2027-01-07T23:00:00Z',
    ends_at: '2027-01-08T00:00:00Z',
  },
  time_zone: studio.time_zone,
  attendance: 'in_person',
  state: 'booked',
  kept_until: null,
  payment: 'pass',
  paid_from: null,
  can_move: false,
  can_change: false,
  late: null,
  session_cancelled: false,
  cancel_until: '2027-01-07T11:00:00Z',
  client_place_id: null,
};

export const hour: Schemas['AppointmentOptionInfo'] = {
  appointment_option_id: 'apo_1',
  service_id: 'svc_1',
  copy: { en: { name: 'One hour', summary: 'Only you.' } },
  minutes: 60,
  people_max: 1,
  held_at: 'studio',
  way: 'at_once',
  paid: 'after',
  uses: 1,
  currency: 'USD',
  price: cents(12_000),
  adds_tax: false,
  takes_cards: true,
  instructors: [{ instructor_id: 'per_2', own_price: cents(15_000) }],
};

export const free = (time: string, way: Schemas['Way'] = 'at_once'): Schemas['FreeTimeInfo'] => ({
  instructor_id: 'per_2',
  way,
  when: {
    day: '2027-01-06',
    time,
    starts_at: `2027-01-06T${String(Number(time.slice(0, 2)) + 5).padStart(2, '0')}:00:00Z`,
    ends_at: '2027-01-06T23:00:00Z',
  },
});

/** For a visitor. */
export const outside = {
  '/api/v1/studios': { items: [studio] },
  '/api/v1/services': office['/api/v1/services'],
  '/api/v1/instructors': {
    items: [
      {
        person_id: 'per_2',
        copy: { en: { name: 'Bo', summary: '', description: '' } },
      },
    ],
  },
  '/api/v1/schedule': { items: [openClass], time_zone: studio.time_zone },
  '/api/v1/appointments/options': { items: [hour] },
  '/api/v1/appointments/times': {
    items: [free('09:00'), free('11:00', 'ask_first')],
    time_zone: studio.time_zone,
  },
};

/** For Ana, who has booked nothing yet. */
export const client = {
  ...outside,
  '/api/v1/me': ana,
  '/api/v1/me/family': { items: [] },
  '/api/v1/bookings/fees': noFees,
  '/api/v1/me/bookings': { coming: [], past: [] },
  '/api/v1/me/forms': { to_sign: [], signed: [] },
  '/api/v1/me/requests': { items: [] },
  '/api/v1/me/standing-times': { items: [] },
  '/api/v1/me/passes': { items: [tenVisits] },
  '/api/v1/me/reminders': { hours_before: null },
};
