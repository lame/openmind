// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { office } from '../testing/harbour-week.ts';
import { ana, harbour, LOST, open, press, refused, type } from '../testing/screen.tsx';

afterEach(cleanup);

const DESK = '/api/v1/auth/desk';
const UNLOCK = '/api/v1/auth/desk/unlock';
const STAY = '/api/v1/auth/desk/stay';
const out = refused('needs_sign_in');
const computer = {
  name: 'Front desk',
  shut: false,
  people: [
    { person_id: 'per_1', name: 'Ana' },
    { person_id: 'per_2', name: 'Bo' },
  ],
};
const atDesk = {
  ...ana,
  has_desk_pin: true,
  permissions: [{ permission: 'schedule.view' as const }, { permission: 'bookings.edit' as const }],
  desk: {
    computer: 'Front desk',
    studio_id: 'stu_1',
    lock_minutes: 15,
    full: false,
    full_until: null,
  },
};
const desk = {
  ...office,
  '/api/instance': { ...harbour, desk_computer: true },
  [DESK]: { computer },
  [STAY]: {},
};

it('asks for a name and a PIN, sends the last digit by itself, and stays on the page', async () => {
  const sent = open('/today', {
    ...desk,
    '/api/v1/me': [out, atDesk],
    [UNLOCK]: { person_id: 'per_2', needs_name: false },
  });
  expect(await screen.findByRole('heading', { name: 'Front desk' })).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Prices' })).toBeNull();
  await press('Bo');
  const field = await screen.findByLabelText('PIN of Bo');
  expect(document.activeElement).toBe(field);
  await type('PIN of Bo', '20491');
  expect(sent).toEqual([]);
  await type('PIN of Bo', '204918');
  expect(await screen.findByRole('heading', { name: 'Today' })).toBeTruthy();
  const unlocks = sent.filter(({ path }) => path === UNLOCK);
  expect(unlocks.map(({ input }) => input)).toEqual([{ person_id: 'per_2', pin: '204918' }]);
});

it('leads whoever comes in from the front page to the page of their work', async () => {
  open('/', { ...desk, '/api/v1/me': [out, atDesk], [UNLOCK]: { person_id: 'per_2' } });
  await press('Bo');
  await type('PIN of Bo', '204918');
  expect(await screen.findByRole('heading', { name: 'Today' })).toBeTruthy();
});

it('asks at home for nothing that a PIN alone does not open', async () => {
  const favorites = { keys: ['today'] };
  open('/home', {
    ...desk,
    '/api/v1/me': atDesk,
    '/api/v1/me/favorites': favorites,
    '/api/v1/started': {
      items: [{ procedure: 'product', about: '', version: 1, kept_at: '2027-01-05T14:00:00Z' }],
    },
  });
  expect(await screen.findByRole('heading', { name: 'Favorites' })).toBeTruthy();
  expect(screen.queryByRole('heading', { name: 'Started and not finished' })).toBeNull();
});

it('empties the field after a wrong PIN, and says so', async () => {
  open('/today', { ...desk, '/api/v1/me': out, [UNLOCK]: refused('wrong_code') });
  await press('Ana');
  await type('PIN of Ana', '204918');
  expect((await screen.findByRole('alert')).textContent).toBe('That is not the right code.');
  await waitFor(() => {
    const field = screen.getByLabelText<HTMLInputElement>('PIN of Ana');
    expect(field.value).toBe('');
    expect(document.activeElement).toBe(field);
  });
});

it('asks for the whole sign-in where no PIN is taken', async () => {
  open('/today', {
    ...desk,
    '/api/v1/me': out,
    [DESK]: { computer: { ...computer, shut: true } },
  });
  expect(await screen.findByText(/too many wrong PINs/)).toBeTruthy();
  expect(await screen.findByLabelText('Email')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Ana' })).toBeNull();
});

it('lets whoever has no PIN sign in another way', async () => {
  open('/today', { ...desk, '/api/v1/me': out });
  await press('Sign in another way');
  expect(await screen.findByLabelText('Email')).toBeTruthy();
  await press('Back to the names');
  expect(await screen.findByRole('button', { name: 'Ana' })).toBeTruthy();
});

it('asks nobody on a page that works without coming in', async () => {
  open('/stop/some-key', { ...desk, '/api/v1/me': out });
  await screen.findByRole('heading', { level: 1 });
  expect(screen.queryByRole('heading', { name: 'Front desk' })).toBeNull();
});

it('says who is there, hides what is their own, and locks again', async () => {
  const sent = open('/today', {
    ...desk,
    '/api/v1/me': [atDesk, out],
    '/api/v1/auth/sign-out': {},
  });
  expect(await screen.findByText('Ana is at Front desk.')).toBeTruthy();
  expect(await screen.findByRole('link', { name: 'Schedule' })).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Your account' })).toBeNull();
  expect(screen.queryByRole('link', { name: 'Your bookings' })).toBeNull();
  // In the line of the menu, so it takes none of its own.
  const lock = await screen.findByRole('button', { name: 'Lock or switch' });
  expect(lock.closest('header')?.querySelector('nav')).toBeTruthy();
  await press('Lock or switch');
  expect(await screen.findByRole('button', { name: 'Bo' })).toBeTruthy();
  expect(sent.map(({ path }) => path)).toContain('/api/v1/auth/sign-out');
});

it('has the way out for whoever has no menu of the staff too', async () => {
  open('/', { ...desk, '/api/v1/me': { ...atDesk, permissions: [] } });
  expect(await screen.findByText('Ana is at Front desk.')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Lock or switch' })).toBeTruthy();
});

it('opens everything after a second step', async () => {
  const full = { ...atDesk.desk, full: true, full_until: '2027-01-05T14:10:00Z' };
  const sent = open('/today', {
    ...desk,
    '/api/v1/me': [atDesk, atDesk, { ...atDesk, desk: full }],
    '/api/v1/auth/second-step/start': { challenge_id: 'cha_1', ways: ['authenticator'] },
    '/api/v1/auth/second-step/finish': {},
  });
  await press('Ana');
  await press('Open everything');
  expect(await screen.findByRole('dialog')).toBeTruthy();
  expect(sent.some(({ path }) => path === '/api/v1/auth/second-step/start')).toBe(true);
});

/** Lets so many minutes pass, on the clock and for whatever waits. */
async function pass(minutes: number): Promise<void> {
  await act(() => vi.advanceTimersByTimeAsync(minutes * 60_000));
}

/** The middle of a day at the studio: at its midnight, every page is read anew. */
const NOON = new Date('2027-01-05T17:00:00Z');

async function withClock(run: (now: () => Date) => Promise<void>): Promise<void> {
  vi.useFakeTimers({ shouldAdvanceTime: true, now: NOON });
  try {
    await run(() => new Date(vi.getMockedSystemTime() ?? 0));
  } finally {
    vi.useRealTimers();
  }
}

it('tells that someone is there once a minute, and locks when nobody was', () =>
  withClock(async (now) => {
    const sent = open('/today', { ...desk, '/api/v1/me': [atDesk, out] }, { now });
    await screen.findByText('Ana is at Front desk.');
    const stays = () => sent.filter(({ path }) => path === STAY).length;
    fireEvent.pointerDown(document.body);
    fireEvent.keyDown(document.body, { key: 'a' });
    expect(stays()).toBe(1);
    await pass(14);
    expect(screen.getByText('Ana is at Front desk.')).toBeTruthy();
    fireEvent.pointerDown(document.body);
    expect(stays()).toBe(2);
    await pass(14);
    expect(screen.getByText('Ana is at Front desk.')).toBeTruthy();
    await pass(2);
    expect(await screen.findByRole('button', { name: 'Bo' })).toBeTruthy();
    expect(screen.queryByText('Ana is at Front desk.')).toBeNull();
  }));

it('locks without a connection too', () =>
  withClock(async (now) => {
    open('/today', { ...desk, '/api/v1/me': [atDesk, LOST] }, { now });
    await screen.findByText('Ana is at Front desk.');
    await pass(16);
    await waitFor(() => {
      expect(screen.queryByText('Ana is at Front desk.')).toBeNull();
    });
    expect(screen.queryByRole('heading', { name: 'Today' })).toBeNull();
  }));

it('stays open while someone is at work in another tab', () =>
  withClock(async (now) => {
    open('/today', { ...desk, '/api/v1/me': atDesk }, { now });
    await screen.findByText('Ana is at Front desk.');
    await pass(20);
    expect(screen.getByText('Ana is at Front desk.')).toBeTruthy();
  }));

it('offers to open what is closed with a PIN alone', async () => {
  open('/today', {
    ...desk,
    '/api/v1/me': atDesk,
    '/api/v1/places': refused('needs_strong_sign_in'),
  });
  expect(await screen.findByText(/only the work of the desk is open/)).toBeTruthy();
});

it('lets the next person begin at their own page, and the same one go on', async () => {
  const bo = { ...atDesk, person_id: 'per_2', given_name: 'Bo' };
  const comesIn = async (who: string, next: typeof atDesk) => {
    // What it answers changes with what was done, however often it is asked.
    const me: unknown[] = [atDesk];
    open('/calendar', {
      ...desk,
      '/api/v1/me': me,
      '/api/v1/auth/sign-out': {},
      [UNLOCK]: { person_id: next.person_id },
    });
    expect(await screen.findByRole('heading', { name: 'Calendar' })).toBeTruthy();
    me[0] = out;
    await press('Lock or switch');
    await screen.findByRole('heading', { name: 'Front desk' });
    await press(who);
    await screen.findByLabelText(`PIN of ${who}`);
    me[0] = next;
    await type(`PIN of ${who}`, '204918');
  };
  await comesIn('Bo', bo);
  expect(await screen.findByRole('heading', { name: 'Today' })).toBeTruthy();
  cleanup();
  await comesIn('Ana', atDesk);
  expect(await screen.findByText('Ana is at Front desk.')).toBeTruthy();
  expect(await screen.findByRole('heading', { name: 'Calendar' })).toBeTruthy();
});
