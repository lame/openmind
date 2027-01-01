// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { bay, office, tuesday } from '../../testing/harbour-week.ts';
import { alertText, harbour, LOST, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

it('names the studio', async () => {
  open('/', {});
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
  expect(await screen.findByRole('link', { name: 'Sign in' })).toBeTruthy();
});

it('says in a try-out studio, and only there, that nothing is real', async () => {
  open('/', {});
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
  expect(screen.queryByText('Try-out')).toBeNull();
  cleanup();
  open('/', { '/api/instance': { ...harbour, features: ['try_out'] } });
  expect(await screen.findByText('Try-out')).toBeTruthy();
  expect(screen.getByText(/no money is taken/)).toBeTruthy();
});

it("speaks the reader's language", async () => {
  open('/', {}, { language: 'es' });
  expect(await screen.findByRole('link', { name: 'Entrar' })).toBeTruthy();
});

it('leads a new instance to its set-up', async () => {
  open('/', { '/api/instance': refused('not_set_up') });
  expect(await screen.findByRole('link', { name: 'Set it up now' })).toBeTruthy();
});

it('says that there is nothing to book, and to the owner where to change that', async () => {
  const option = { appointment_option_id: 'apo_1' };
  open('/', {
    '/api/v1/studios': { items: [] },
    '/api/v1/appointments/options': { items: [option] },
  });
  expect(await screen.findByText(/There is nothing to book here right now/)).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Show a studio to everyone' })).toBeNull();
  // No studio is open, so nobody could take one of its times.
  expect(screen.queryByRole('link', { name: 'Book a private session' })).toBeNull();
  cleanup();
  open('/', { ...office, '/api/v1/studios': { items: [] } });
  expect(await screen.findByRole('link', { name: 'Show a studio to everyone' })).toBeTruthy();
});

it('gives the reference of a problem it does not know', async () => {
  open('/', { '/api/instance': refused('unavailable') });
  expect(await alertText()).toContain('ref_1');
});

it('can try again after a lost connection', async () => {
  open('/', { '/api/instance': [LOST, harbour] });
  await press('Try again');
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
});

it('says that an address leads nowhere', async () => {
  open('/no-such-page', {});
  expect(await screen.findByRole('link', { name: 'Go to the start' })).toBeTruthy();
});

const { studio } = bay;
const { session_id, service_id, when } = tuesday;
const openClass = {
  session_id,
  service_id,
  when,
  minutes: 60,
  room: 'Blue room',
  instructor_id: 'per_2',
  online: false,
  cancelled: false,
};
const week = {
  '/api/v1/studios': { items: [studio] },
  '/api/v1/services': office['/api/v1/services'],
  '/api/v1/instructors': {
    items: [{ person_id: 'per_2', copy: { en: { name: 'Bo', summary: '', description: '' } } }],
  },
  '/api/v1/schedule': { items: [openClass], time_zone: studio.time_zone },
};

it('shows the week to everyone, and the one after it', async () => {
  const later = `/api/v1/schedule?studio_id=stu_1&from=2027-01-11&to=2027-01-17`;
  open('/', { ...week, [later]: { items: [], time_zone: studio.time_zone } });
  expect(await screen.findByText('Bo')).toBeTruthy();
  expect(screen.getByText(/9:30\sAM Slow Flow/)).toBeTruthy();
  await press('Later week');
  expect(await screen.findByText('Nothing is planned this week.')).toBeTruthy();
});

it('says whose clock the times are on, for a reader far away', async () => {
  open('/?day=2027-01-06', week, { timeZone: 'Europe/Madrid' });
  expect(await screen.findByText('Times are in America/New_York.')).toBeTruthy();
});

it('shows no timetable where only private sessions are booked', async () => {
  open('/', { ...week, '/api/v1/studios': { items: [{ ...studio, style: 'private' }] } });
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Later week' })).toBeNull();
});
