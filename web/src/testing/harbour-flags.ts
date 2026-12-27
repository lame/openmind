import type { Schemas } from '../api/client.ts';
import { hub } from './harbour-posts.ts';
import { ana } from './screen.tsx';

/** Made-up flags of a studio. It is 5 January 2027. */

export const setting: Schemas['Setting'] = {
  is_on: true,
  off: 'old',
  needs: [],
  chosen: [],
  rules: [],
  otherwise: { type: 'one', variation: 'old' },
  draw: 0,
};

export const gradual: Extract<Schemas['Serve'], { type: 'gradual' }> = {
  type: 'gradual',
  by: { kind: 'visitor', attribute: null },
  from: 'old',
  to: 'new',
  starts_at: '2027-01-05T02:00:00Z',
  steps: [
    { share_bps: 1000, minutes: 1440 },
    { share_bps: 5000, minutes: 4320 },
  ],
  held_at: null,
};

export const members: Schemas['Rule'] = {
  id: 'r-members',
  name: 'Members first',
  all: [{ kind: 'person', attribute: 'level', is: 'one_of', values: ['gold'], not: false }],
  serve: { type: 'one', variation: 'new' },
};

export const never: Schemas['SettingInfo'] = {
  setting: { ...setting, is_on: false },
  same_for_all: null,
  changed_at: '2027-01-02T15:00:00Z',
  version: 1,
};

const set = (facts: Partial<Schemas['Setting']>): Schemas['SettingInfo'] => ({
  ...never,
  setting: { ...setting, ...facts },
  version: 4,
});

export const heading: Schemas['FlagInfo'] = {
  key: 'new-heading',
  name: 'New heading',
  description: 'The words at the top',
  purpose: 'release',
  value_kind: 'text',
  variations: [
    { key: 'old', name: 'As it is', value: 'Move' },
    { key: 'new', name: 'Breathe', value: 'Breathe' },
  ],
  for_sites: true,
  tags: ['home'],
  state: 'active',
  keeper_id: null,
  two_people: false,
  can_go: false,
  created_at: '2027-01-02T15:00:00Z',
  live: set({}),
  test: never,
  version: 2,
};

/** The same flag with another setting on the live site. */
export const having = (facts: Partial<Schemas['Setting']>): Schemas['FlagInfo'] => ({
  ...heading,
  live: set(facts),
});

export const booked: Schemas['MetricInfo'] = {
  key: 'booked',
  name: 'Booked a class',
  description: '',
  measure: {
    counting: { type: 'happened', event: 'class-booked' },
    more_is_better: true,
    hours: 168,
  },
  is_archived: false,
  version: 1,
};

export const paid: Schemas['MetricInfo'] = {
  ...booked,
  key: 'paid',
  name: 'Paid',
  measure: {
    counting: {
      type: 'amount',
      event: 'order-paid',
      of: 'total',
      nothing_is_zero: true,
      percentile: null,
    },
    more_is_better: true,
    hours: 168,
  },
};

const FLAGS = '/api/v1/flags';

/** The answers of a hub that has these flags, and nothing else about them. */
export const flagHub = (
  flags: readonly Schemas['FlagInfo'][],
  permissions: readonly Schemas['Permission'][] = ['marketing.edit', 'marketing.approve'],
) => ({
  ...hub([]),
  '/api/v1/me': { ...ana, permissions: permissions.map((permission) => ({ permission })) },
  [FLAGS]: { items: flags },
  [`${FLAGS}/plans`]: { items: [] },
  [`${FLAGS}/tests`]: { items: [] },
  [`${FLAGS}/triggers`]: { items: [] },
  [`${FLAGS}/segments`]: { items: [] },
  [`${FLAGS}/metrics`]: { items: [booked, paid] },
});
