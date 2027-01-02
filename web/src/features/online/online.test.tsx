// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { manager, office } from '../../testing/harbour-week.ts';
import { goOn, harbour, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const sleep: Schemas['OfficeLiveEvent'] = {
  live_event_id: 'liv_1',
  kind: 'webinar',
  standing: 'planned',
  copy: { en: { title: 'Sleep', description: '', handout: null } },
  language: 'en',
  starts_at: '2027-01-29T00:30:00Z',
  ends_at: '2027-01-29T01:15:00Z',
  is_at_once: false,
  seats: 80,
  host: { person_id: 'per_1', name: 'Ana Diaz' },
  elsewhere: null,
  gift: null,
  has_room: false,
  troubles: { join: 2 },
  links: {
    host: 'https://studio.example/live#h',
    helper: 'https://studio.example/live#p',
    invite: null,
  },
  totals: {
    signed_up: 3,
    cannot_come: 1,
    said_yes_to_news: 2,
    came: null,
    half_stayed: null,
    claims: {},
  },
  version: 2,
};
const past: Schemas['OfficeLiveEvent'] = {
  ...sleep,
  live_event_id: 'liv_2',
  standing: 'over',
  copy: { en: { title: 'Feet', description: '', handout: null } },
  has_room: true,
  troubles: {},
  links: null,
  totals: {
    signed_up: 9,
    cannot_come: 0,
    said_yes_to_news: 4,
    came: 6,
    half_stayed: 41,
    claims: { given: 5, too_short: 1 },
  },
};
const guest: Schemas['LiveGuestInfo'] = {
  live_guest_id: 'lvg_1',
  person_id: null,
  name: 'Flo Reed',
  email: 'flo@example.com',
  language: 'en',
  signed_up_at: '2027-01-05T14:00:00Z',
  cannot_come: false,
  said_yes_to_news: true,
  opened: true,
  minutes: 38,
  claim: 'given',
};
const one = {
  product_id: 'prd_1',
  copy: { en: { name: 'One class', summary: '' } },
  terms: { type: 'drop_in' },
};
const answers = {
  ...office,
  '/api/instance': { ...harbour, languages: ['en'] },
  '/api/v1/me': manager,
  '/api/v1/products/office': { items: [one], sellers: [] },
  '/api/v1/live/office': { is_set_up: true, items: [sleep, past] },
};
const isGone = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });

it('plans a webinar with a promise, and meets at once', async () => {
  const sent = open('/online', { ...answers, '/api/v1/live/plan': { live_event_id: 'liv_3' } });
  await press('Plan a webinar');
  await press('Next');
  expect(await screen.findAllByText('This is missing.')).toHaveLength(1);
  await type('Title', 'Knees');
  await goOn(2);
  await type('Day', '2027-02-02');
  await type('Time', '19:30');
  await goOn(3);
  fireEvent.click(screen.getByLabelText('Promise a pass to those who stay'));
  await type('After how many minutes', '20');
  await pressLast('Plan it');
  await isGone();
  await press('Meet now');
  await pressLast('Meet now');
  await isGone();
  expect(sent.map(({ input }) => input)).toEqual([
    {
      studio_id: 'stu_1',
      kind: 'webinar',
      plan: {
        copy: { en: { title: 'Knees', description: '', handout: null } },
        language: 'en',
        when: { type: 'at', day: '2027-02-02', time: '19:30', minutes: 60 },
        seats: 100,
        host_id: 'per_1',
        elsewhere: null,
        gift: { product_id: 'prd_1', stays_for: 20, needs_news: false, only_new: true },
      },
    },
    {
      studio_id: 'stu_1',
      kind: 'meeting',
      plan: {
        copy: { en: { title: 'Meeting', description: '', handout: null } },
        language: 'en',
        when: { type: 'now' },
        seats: null,
        host_id: 'per_1',
        elsewhere: null,
        gift: null,
      },
    },
  ]);
});

it('shows what is planned, passes its links on, changes it and calls it off', async () => {
  const copied: string[] = [];
  const sent = open(
    '/online',
    { ...answers, '/api/v1/live/change': {}, '/api/v1/live/stop': {} },
    {
      copy: (text) => {
        copied.push(text);
        return Promise.resolve(true);
      },
    },
  );
  expect(
    await screen.findByText(
      'Webinar · Thursday, January 28, 7:30 PM · With Ana Diaz · 2 of 80 signed up',
    ),
  ).toBeTruthy();
  expect(screen.getByText('Could not get in: 2')).toBeTruthy();
  expect(screen.getByText(/The room could not be made yet/)).toBeTruthy();
  expect(screen.getByRole('link', { name: 'Open the room' }).getAttribute('href')).toBe(
    'https://studio.example/live#h',
  );
  await press('Copy my helper link: Sleep');
  expect(copied).toEqual(['https://studio.example/live#p']);
  await press('Change: Sleep');
  await type('Minutes', '50');
  await press('Save');
  await isGone();
  await press('Call it off: Sleep');
  expect(await screen.findByText(/Every guest hears so by email. This/)).toBeTruthy();
  await pressLast('Call it off');
  await isGone();
  expect(sent.map(({ input }) => input)).toMatchObject([
    {
      live_event_id: 'liv_1',
      version: 2,
      plan: { when: { day: '2027-01-28', time: '19:30', minutes: 50 }, seats: 80 },
    },
    { studio_id: 'stu_1', live_event_id: 'liv_1' },
  ]);
});

it('says how one went, and who was there', async () => {
  open('/online', {
    ...answers,
    '/api/v1/live/guests': { items: [guest], kept_until: '2027-04-29T01:15:00Z' },
  });
  await press('Guests: Feet');
  expect(await screen.findByText('41 minutes')).toBeTruthy();
  expect(await screen.findByText('Wants news · Stayed 38 minutes · Got the pass')).toBeTruthy();
  expect(screen.getByText(/deleted on April 28, 2027/)).toBeTruthy();
});
