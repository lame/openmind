import type { Schemas } from '../api/client.ts';
import { bay } from './harbour-week.ts';
import { ana } from './screen.tsx';

/** A made-up marketing hub with one page at Instagram. The week is of 4 January 2027. */

export const instagram: Schemas['ChannelInfo'] = {
  channel_id: 'cha_1',
  network: 'instagram',
  name: 'harbouryoga',
  link: null,
  studio_id: null,
  time_zone: 'America/New_York',
  posting_times: [{ weekday: 'monday', time: '09:30' }],
  version: 3,
};

export const mats: Schemas['MediaInfo'] = {
  media_id: 'med_1',
  title: 'Mats',
  alt_text: 'Twelve mats',
  people: 'nobody',
  credit: '',
  tags: [],
  media_type: 'image/jpeg',
  seconds: null,
  width: 40,
  height: 30,
  address: '/api/v1/marketing/media/file?media_id=med_1',
  small_address: null,
  fits_email: true,
  version: 1,
};

export const film: Schemas['MediaInfo'] = {
  ...mats,
  media_id: 'med_2',
  title: 'Stretching',
  media_type: 'video/mp4',
  seconds: 30,
  fits_email: false,
};

export const draft: Schemas['PostInfo'] = {
  post_id: 'pos_1',
  channel_id: 'cha_1',
  idea_id: null,
  plan_id: null,
  kind: 'image',
  body: { title: '', text: 'Good morning', first_comment: '', media: ['med_1'] },
  state: 'draft',
  publish_at: null,
  problems: [],
  author_id: 'per_1',
  approved_by: null,
  approver_note: null,
  published_at: null,
  link: null,
  version: 2,
};

/** Thursday at 10:00 in New York. */
export const planned: Schemas['PostInfo'] = {
  ...draft,
  post_id: 'pos_2',
  body: { ...draft.body, text: 'Come to the bay' },
  state: 'scheduled',
  publish_at: '2027-01-07T15:00:00Z',
};

export const plan: Schemas['MarketingPlanInfo'] = {
  plan_id: 'pla_1',
  name: 'January launch',
  tag: 'january-launch',
  goal: { measure: 'bookings', target: 40 },
  first_day: '2027-01-04',
  last_day: '2027-01-31',
  version: 4,
};

export const idea: Schemas['IdeaInfo'] = {
  idea_id: 'ide_1',
  title: 'New props',
  note: 'The shelf before class',
  plan_id: 'pla_1',
  author_id: 'per_1',
  posts: 0,
  version: 2,
};

const limit = (most: number, counting: Schemas['Counting']) => ({ most, counting });

const LOOKS: Readonly<Partial<Record<Schemas['Network'], Schemas['Look']>>> = {
  tiktok: { letters_shown: null, frame: { type: 'screen', width: 56 } },
};

export const network = (name: Schemas['Network'], most: number): Schemas['NetworkInfo'] => ({
  network: name,
  rules: {
    kinds: [
      {
        kind: 'image',
        title: { optional: limit(10, 'characters') },
        text: limit(most, 'emoji_as_bytes'),
        media: { kinds: 'pictures', least: 1, most: 1, least_seconds: 0, most_seconds: 0 },
        look: LOOKS[name] ?? {
          letters_shown: 12,
          frame: { type: 'feed', narrowest: 80, widest: 100 },
        },
      },
    ],
    links: 'only_in_profile',
    most_hashtags: 1,
    most_mentions: 20,
    posts_in_24h: 50,
    first_comment: true,
    alt_text: true,
  },
});

export const summer: Schemas['MarketingCodeInfo'] = {
  discount_id: 'dis_1',
  code: 'SUMMER-10',
  off: { type: 'percent', bps: 1000 },
  merchant_name: 'Harbour',
  currency: 'USD',
  time_zone: 'America/New_York',
  from: '2027-01-01T05:00:00Z',
  until: '2027-02-01T05:00:00Z',
  works: true,
  plan_id: null,
};

const posts = '/api/v1/marketing/posts';

/** `waits` stand under the calendar, by their state. */
export const hub = (
  week: readonly Schemas['PostInfo'][],
  waits: readonly Schemas['PostInfo'][] = [],
) => ({
  '/api/v1/me': {
    ...ana,
    permissions: [{ permission: 'marketing.edit' }, { permission: 'marketing.approve' }],
  },
  '/api/v1/places': { items: [bay] },
  '/api/v1/marketing/networks': { items: [network('instagram', 20), network('tiktok', 50)] },
  '/api/v1/marketing/plans': { items: [plan] },
  '/api/v1/marketing/ideas': { items: [idea] },
  '/api/v1/marketing/channels': { items: [instagram] },
  '/api/v1/marketing/media': { items: [mats, film] },
  '/api/v1/marketing/codes': { items: [] },
  '/api/v1/marketing/auto-emails': { items: [], can_send: true, gifts: [] },
  '/api/v1/marketing/calendar': { time_zone: 'America/New_York', plans: [], posts: week },
  ...Object.fromEntries(
    (['failed', 'reminded', 'waiting_approval', 'draft'] as const).map((state) => [
      `${posts}?state=${state}`,
      { items: waits.filter((post) => post.state === state) },
    ]),
  ),
});
