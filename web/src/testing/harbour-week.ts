import type { Schemas } from '../api/client.ts';
import { ana } from './screen.tsx';

/** A made-up studio with one class planned, as the server tells it. The week is of 4 January 2027. */

export const manager: Schemas['Me'] = {
  ...ana,
  permissions: [
    { permission: 'schedule.view' },
    { permission: 'schedule.edit' },
    { permission: 'offer.edit' },
    { permission: 'company.edit' },
    { permission: 'roles.edit' },
  ],
};

export const bay: Schemas['StudioPlaces'] = {
  studio: {
    studio_id: 'stu_1',
    slug: 'bay',
    name: 'Bay',
    style: 'both',
    time_zone: 'America/New_York',
    language: 'en',
    locations: [
      {
        location_id: 'loc_1',
        name: 'Main',
        address: {
          lines: ['1 Example Street'],
          city: 'Miami',
          region: 'FL',
          postal_code: '33100',
          country: 'US',
        },
        version: 1,
      },
    ],
  },
  state: 'open',
  version: 3,
  rooms: [{ room_id: 'rom_1', location_id: 'loc_1', name: 'Blue room', capacity: 10, version: 1 }],
};

const slowFlow: Schemas['ServiceInfo'] = {
  service_id: 'svc_1',
  slug: 'slow-flow',
  kind: 'class',
  copy: { en: { name: 'Slow Flow', summary: 'A calm class.', description: '' } },
  minutes: 60,
  default_capacity: 10,
  delivery: 'in_person',
  version: 2,
};

export const plan: Schemas['Plan'] = {
  time: '09:30',
  minutes: 60,
  capacity: 10,
  online_capacity: 0,
  room_id: 'rom_1',
  instructor_id: 'per_2',
};

export const tuesday: Schemas['OfficeSession'] = {
  session_id: 'ses_1',
  service_id: 'svc_1',
  series_id: 'ser_1',
  state: 'open',
  changed: false,
  when: {
    day: '2027-01-05',
    time: '09:30',
    starts_at: '2027-01-05T14:30:00Z',
    ends_at: '2027-01-05T15:30:00Z',
  },
  plan,
  booked: 0,
  kept: 0,
  waiting: 0,
  clients_are_told: true,
  version: 1,
};

const everyTuesday: Schemas['SeriesInfo'] = {
  series_id: 'ser_1',
  service_id: 'svc_1',
  from: '2027-01-05',
  repeats: { days: ['tuesday'], every_weeks: 1, until: null },
  plan,
  version: 4,
};

export const office = {
  '/api/v1/me': manager,
  '/api/v1/places': { items: [bay] },
  '/api/v1/services': { items: [slowFlow] },
  '/api/v1/substitutes': { items: [] },
  '/api/v1/series': { items: [everyTuesday] },
  '/api/v1/instructors/staff': {
    items: [{ person_id: 'per_2', given_name: 'Bo', family_name: 'Lee', published: false }],
  },
  '/api/v1/schedule/office': { items: [tuesday], time_zone: 'America/New_York' },
};
