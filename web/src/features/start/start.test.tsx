// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Permission } from '../../parts/me.ts';
import { office, tuesday } from '../../testing/harbour-week.ts';
import { ana, LOST, open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const LEADS: Permission[] = ['schedule.view', 'schedule.edit', 'bookings.edit', 'reports.view'];
const answers = (permissions = LEADS) => ({
  ...office,
  '/api/v1/me': {
    ...ana,
    permissions: permissions.map((permission) => ({ permission, studio_id: 'stu_1' })),
  },
  '/api/v1/change-sets': { items: [] },
  '/api/v1/substitutes': { items: [] },
});
const NOTHING = 'Nothing waits for you.';

it('says what waits, and leads there', async () => {
  open('/home', {
    ...answers(),
    '/api/v1/change-sets': { items: [{ state: 'open' }, { state: 'applied' }] },
    '/api/v1/substitutes': { items: [{}, {}] },
  });
  const link = await screen.findByRole('link', { name: '2 classes need a substitute' });
  expect(link.getAttribute('href')).toBe('/substitutes?studio=stu_1');
  const page = within(screen.getByRole('main'));
  expect(page.getByRole('link', { name: /1/, description: '' }).getAttribute('href')).toBe(
    '/proposals',
  );
  expect(screen.queryByText(NOTHING)).toBeNull();
});

it('says that nothing waits only once all of it is known', async () => {
  open('/home', answers());
  expect(await screen.findByText(NOTHING)).toBeTruthy();
  cleanup();
  const sent = open('/home', { ...answers(), '/api/v1/substitutes': LOST });
  await screen.findByRole('link', { name: 'The whole day' });
  await waitFor(() => {
    expect(sent).toEqual([]);
  });
  expect(screen.queryByText(NOTHING)).toBeNull();
});

it('shows the next classes of today, without what is over or called off', async () => {
  const at = (hour: number) => ({
    ...tuesday.when,
    time: `${hour}:00`,
    starts_at: `2027-01-05T${hour + 5}:00:00Z`,
    ends_at: `2027-01-05T${hour + 6}:00:00Z`,
  });
  const items = [
    { ...tuesday, session_id: 'ses_0', when: { ...tuesday.when, ends_at: '2020-01-01T10:00:00Z' } },
    { ...tuesday, session_id: 'ses_1', when: at(12) },
    { ...tuesday, session_id: 'ses_2', when: at(13), state: 'cancelled' },
  ];
  open('/home', {
    ...answers(),
    '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
  });
  const next = await screen.findByRole('link', { name: /Slow Flow/ });
  expect(next.getAttribute('href')).toBe('/today?studio=stu_1&session=ses_1');
});

it('asks for nothing that someone may not see', async () => {
  open('/home', answers(['marketing.edit']));
  expect(await screen.findByText(NOTHING)).toBeTruthy();
  expect(screen.queryByRole('heading', { name: 'Today' })).toBeNull();
});

it('names to an instructor only the classes they teach', async () => {
  const when = { ...tuesday.when, ends_at: '2027-01-05T17:00:00Z' };
  const plan = { ...tuesday.plan, instructor_id: 'per_1' };
  const items = [
    { ...tuesday, session_id: 'ses_1', when },
    { ...tuesday, session_id: 'ses_2', when, plan },
  ];
  open('/home', {
    ...answers(['schedule.view']),
    '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
  });
  const classes = await screen.findAllByRole('link', { name: /Slow Flow/ });
  expect(classes.map((one) => one.getAttribute('href'))).toEqual([
    '/today?studio=stu_1&session=ses_2',
  ]);
});

it('signs out from the button with the name', async () => {
  const sent = open('/home', { ...answers(), '/api/v1/auth/sign-out': {} });
  await press('Ana');
  await press('Sign out');
  await waitFor(() => {
    expect(sent.map(({ path }) => path)).toEqual(['/api/v1/auth/sign-out']);
  });
});

it('names the hours and posts that wait, only to who approves them', async () => {
  const waiting = {
    '/api/v1/time-cards': { monday: '', today: '', items: [], waiting: [{}] },
    '/api/v1/marketing/posts': { items: [{}, {}], next: null },
  };
  open('/home', {
    ...answers([...LEADS, 'team.view', 'team.edit', 'marketing.edit', 'marketing.approve']),
    ...waiting,
  });
  const hours = await screen.findByRole('link', { name: '1 week of hours to approve' });
  expect(hours.getAttribute('href')).toBe('/hours?studio=stu_1&view=team');
  const posts = await screen.findByRole('link', { name: '2 posts to approve' });
  expect(posts.getAttribute('href')).toBe('/marketing/posts');
  cleanup();
  open('/home', { ...answers([...LEADS, 'team.view', 'marketing.edit']), ...waiting });
  expect(await screen.findByText(NOTHING)).toBeTruthy();
  cleanup();
  // A PIN alone opens neither, so neither is asked for.
  const all = answers([...LEADS, 'team.view', 'team.edit', 'marketing.edit', 'marketing.approve']);
  const atDesk = {
    computer: 'Front desk',
    studio_id: 'stu_1',
    lock_minutes: 15,
    full: false,
    full_until: null,
  };
  open('/home', { ...all, ...waiting, '/api/v1/me': { ...all['/api/v1/me'], desk: atDesk } });
  expect(await screen.findByText(NOTHING)).toBeTruthy();
  expect(screen.queryByRole('link', { name: /to approve$/ })).toBeNull();
});
