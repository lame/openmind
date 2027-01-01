import type { Schemas } from '../api/client.ts';
import { cents } from '../domain/cents.ts';
import { bay } from './harbour-week.ts';
import { ana } from './screen.tsx';

/** Made-up pay, for the two weeks from Monday 4 January 2027. */

export const DAYS = { from: '2027-01-04', until: '2027-01-17' } as const;

/** Bo gave classes, and everything is known. */
export const bo: Schemas['PaySum'] = {
  person_id: 'per_2',
  person: 'Bo Lin',
  state: 'ready',
  statement_id: null,
  total: cents(11_500),
  carried: cents(0),
  to_pay: cents(11_500),
  gaps: [],
  late: [],
  held_because: null,
  paid: null,
  may_change: true,
};

export const cy: Schemas['PaySum'] = {
  ...bo,
  person_id: 'per_3',
  person: 'Cy Fox',
  state: 'open',
  total: cents(0),
  to_pay: cents(0),
  gaps: [
    { type: 'no_terms_for_session', session_id: 'ses_1', label: 'Flow', day: '2027-01-05' },
    { type: 'hours_not_approved', monday: '2027-01-11' },
  ],
};

export const flow: Schemas['OwedLine'] = {
  about: { type: 'session', of: 'ses_2' },
  label: 'Flow',
  day: '2027-01-04',
  basis: {
    type: 'session',
    terms: {
      type: 'per_session',
      base: cents(5000),
      bonus: { above: 10, each: cents(500) },
      who: 'came',
    },
    people: 12,
    minutes: 60,
    income: null,
  },
  worth: cents(6000),
  paid_before: cents(0),
  amount: cents(6000),
};

export const hours: Schemas['OwedLine'] = {
  about: { type: 'hours', of: '2027-01-04' },
  label: '',
  day: '2027-01-04',
  basis: { type: 'hours', parts: [{ rate: cents(2000), minutes: 150 }] },
  worth: cents(5000),
  paid_before: cents(0),
  amount: cents(5000),
};

export const candles: Schemas['OwedLine'] = {
  about: { type: 'extra', of: 'ext_1' },
  label: 'Candles',
  day: '2027-01-06',
  basis: { type: 'extra' },
  worth: cents(500),
  paid_before: cents(0),
  amount: cents(500),
};

export const detail: Schemas['PayDetail'] = {
  ...DAYS,
  currency: 'USD',
  sum: bo,
  lines: [flow, hours, candles],
};

export const period: Schemas['PeriodPay'] = {
  ...DAYS,
  currency: 'USD',
  items: [bo, cy],
  others: [
    {
      statement_id: 'stm_9',
      person_id: 'per_2',
      person: 'Bo Lin',
      from: '2026-12-14',
      until: '2026-12-20',
      to_pay: cents(4000),
      paid: null,
      may_change: true,
    },
  ],
  left_behind: [{ person_id: 'per_3', person: 'Cy Fox', from: '2026-12-21', until: '2027-01-03' }],
};

export const terms: Schemas['StudioPayTerms'] = {
  currency: 'USD',
  today: '2027-01-18',
  items: [
    {
      person_id: 'per_2',
      person: 'Bo Lin',
      may_change: true,
      agreed: [
        {
          agreement_id: 'agr_3',
          service_id: null,
          service: null,
          terms: { type: 'salary', yearly: cents(5_200_000) },
          from: '2027-02-01',
          until: null,
        },
        {
          agreement_id: 'agr_2',
          service_id: null,
          service: null,
          terms: { type: 'per_taught_hour', rate: cents(4000), who: 'had_a_place' },
          from: '2027-01-01',
          until: null,
        },
        {
          agreement_id: 'agr_1',
          service_id: null,
          service: null,
          terms: {
            type: 'per_person',
            each: cents(800),
            least: cents(3000),
            most: cents(10_000),
            who: 'came',
          },
          from: '2026-06-01',
          until: null,
        },
      ],
    },
    { person_id: 'per_1', person: 'Ana Diaz', may_change: false, agreed: [] },
  ],
};

/** What the server says to someone who looks after pay. */
export const withPay = (
  shown: Readonly<Record<string, unknown>> = {},
  permissions: readonly Schemas['Permission'][] = ['tasks.edit', 'pay.view', 'pay.edit'],
) => ({
  '/api/v1/me': { ...ana, permissions: permissions.map((permission) => ({ permission })) },
  '/api/v1/places': { items: [bay] },
  '/api/v1/services': { items: [] },
  '/api/v1/pay': period,
  '/api/v1/pay/statement': detail,
  '/api/v1/pay/terms': terms,
  '/api/v1/me/pay': { items: [], older: null },
  ...shown,
});
