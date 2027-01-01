import type { Schemas } from '../api/client.ts';
import { cents } from '../domain/cents.ts';
import { bay } from './harbour-week.ts';
import { type Answers, ana } from './screen.tsx';

/** Made-up reports of the 30 days until 5 January 2027. */

const counts: Schemas['AttendanceCounts'] = {
  classes: 4,
  private_sessions: 0,
  places: 40,
  class_visits: 30,
  private_visits: 0,
  no_shows: 2,
  late_cancels: 1,
  not_marked: 0,
  called_off: 0,
};
const days = {
  from: '2026-12-07',
  until: '2027-01-05',
  counted_until: '2027-01-05T13:59:40Z',
};
const before = { from: '2026-11-07', until: '2026-12-06' };

export const attendance: Schemas['AttendanceReport'] = {
  ...days,
  total: { counts, filled_percent: 75 },
  before: {
    ...before,
    sum: { counts: { ...counts, class_visits: 1200, places: 2400 }, filled_percent: 50 },
  },
  by_service: [{ id: 'svc_1', name: '=Slow Flow', sum: { counts, filled_percent: 75 } }],
  by_instructor: [{ id: 'per_2', name: 'Bo Lin', sum: { counts, filled_percent: 75 } }],
  by_time: [{ weekday: 1, time: '09:30', sum: { counts, filled_percent: 75 } }],
  by_month: [
    { month: '2026-12', sum: { counts, filled_percent: 75 } },
    {
      month: '2027-01',
      sum: { counts: { ...counts, places: 0 }, filled_percent: null },
    },
  ],
  brought: { visits: 12, no_shows: 0, late_cancels: 0 },
};

const news = { counts: { new_clients: 5, came_back: 2, still_open: 1 }, came_back_percent: 50 };

export const retention: Schemas['RetentionReport'] = {
  ...days,
  total: { first_visits: news, members_joined: 3, members_left: 1, members_at_end: 20 },
  passes_ended: 4,
  before: {
    ...before,
    sum: {
      first_visits: {
        counts: { new_clients: 0, came_back: 0, still_open: 0 },
        came_back_percent: null,
      },
      members_joined: 0,
      members_left: 0,
      members_at_end: 18,
    },
  },
  by_service: [{ id: 'svc_1', name: 'Slow Flow', sum: news }],
  by_instructor: [{ id: 'per_2', name: 'Bo Lin', sum: news }],
  brought: { counts: { new_clients: 1, came_back: 1, still_open: 0 }, came_back_percent: 100 },
};

const sold: Schemas['SalesSum'] = {
  orders: 6,
  sold: cents(45_000),
  discounts: cents(1_000),
  gift_cards: cents(0),
  refunded: cents(2_500),
  tips: cents(700),
  tax: cents(0),
  visits_worth: cents(30_000),
};

export const sales: Schemas['SalesReport'] = {
  ...days,
  currency: 'USD',
  total: sold,
  before: { ...before, sum: { ...sold, sold: cents(40_000) } },
  by_product: [
    {
      product_id: 'prd_1',
      name: 'Ten visits',
      count: 3,
      sold: cents(45_000),
      discounts: cents(1_000),
      refunded: cents(2_500),
    },
  ],
  by_service: [{ id: 'svc_1', name: 'Slow Flow', worth: cents(30_000) }],
  by_instructor: [{ id: 'per_2', name: 'Bo Lin', worth: cents(30_000) }],
};

export const sale: Schemas['ReportSale'] = {
  order_id: 'ord_1',
  number: 1042,
  buyer_name: 'Eve Moss',
  amount: cents(15_000),
  on_day: '2027-01-04',
};

export const eve: Schemas['ReportPerson'] = {
  person_id: 'per_7',
  given_name: 'Eve',
  family_name: 'Moss',
  times: 3,
  on_day: '2027-01-04',
};

const pier: Schemas['StudioPlaces'] = {
  ...bay,
  studio: { ...bay.studio, studio_id: 'stu_2', name: 'Pier' },
  state: 'closed',
};

/** Before a server that knows both reports, for someone who holds these rights everywhere. */
export const reporting = (
  permissions: readonly Schemas['Permission'][] = ['reports.view', 'people.view'],
): Answers => ({
  '/api/v1/me': {
    ...ana,
    permissions: permissions.map((permission) => ({ permission })),
  },
  '/api/v1/places': { items: [bay, pier] },
  '/api/v1/reports/attendance': attendance,
  '/api/v1/reports/retention': retention,
  '/api/v1/reports/sales': sales,
  '/api/v1/reports/orders': {
    currency: 'USD',
    items: [sale],
    has_more: false,
    counted_until: days.counted_until,
  },
  '/api/v1/me/report-email': { every: null, studio_id: null },
  '/api/v1/reports/people': { items: [eve], has_more: false, counted_until: days.counted_until },
});
