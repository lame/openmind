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
  media_type: 'image/jpeg',
  seconds: null,
  width: 40,
  height: 30,
  address: '/api/v1/marketing/media/file?media_id=med_1',
  version: 1,
};

export const film: Schemas['MediaInfo'] = {
  ...mats,
  media_id: 'med_2',
  title: 'Stretching',
  media_type: 'video/mp4',
  seconds: 30,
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
  '/api/v1/marketing/networks': { items: [] },
  '/api/v1/marketing/channels': { items: [instagram] },
  '/api/v1/marketing/media': { items: [mats, film] },
  '/api/v1/marketing/calendar': { time_zone: 'America/New_York', plans: [], posts: week },
  ...Object.fromEntries(
    (['failed', 'reminded', 'waiting_approval', 'draft'] as const).map((state) => [
      `${posts}?state=${state}`,
      { items: waits.filter((post) => post.state === state) },
    ]),
  ),
});
