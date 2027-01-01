// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { manager, office } from '../testing/harbour-week.ts';
import { ana, open, press, refused, type } from '../testing/screen.tsx';

afterEach(cleanup);

const since = '2027-01-05T15:00:00Z';
const down = (...kinds: string[]) => ({ items: kinds.map((what) => ({ what, since })) });
const OUTAGES = '/api/v1/outages';

it('tells the staff all that is down, with what they can still do', async () => {
  open('/today', {
    ...office,
    '/api/v1/me': manager,
    [OUTAGES]: down('cards', 'emails', 'texts'),
  });
  const cards = await screen.findByText(/^Cards have not worked since/);
  expect(cards.textContent).toContain('You can still take cash');
  expect(screen.getByText(/^Emails have not gone out since/)).toBeTruthy();
  expect(screen.getByText(/^Texts have not gone out since/)).toBeTruthy();
});

it('bothers a client only where it stands in their way', async () => {
  open('/account', { '/api/v1/me': ana, [OUTAGES]: down('cards', 'emails') });
  expect(await screen.findByRole('heading', { level: 1 })).toBeTruthy();
  expect(screen.queryByText(/not work|delayed|gone out/)).toBeNull();
});

it('says so to whoever waits for a code, also when it turns out only then', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'], shouldAdvanceTime: true });
  try {
    open('/sign-in', {
      '/api/v1/auth/email/start': { challenge_id: 'cha_1', minutes: 10 },
      [OUTAGES]: [down(), down('emails'), down()],
    });
    await type('Email', 'ana@example.com');
    await press('Email me a code');
    expect(await screen.findByText(/a code is on its way/)).toBeTruthy();
    expect(screen.queryByText(/^Emails are delayed/)).toBeNull();
    await vi.advanceTimersByTimeAsync(2_500);
    const line = await screen.findByText(/^Emails are delayed/);
    expect(line.textContent).toContain('longer than 10 minutes');
    await vi.advanceTimersByTimeAsync(5_000);
    await waitFor(() => {
      expect(screen.queryByText(/^Emails are delayed/)).toBeNull();
    });
  } finally {
    vi.useRealTimers();
  }
});

it('says before someone buys, and while they save a card, that cards do not work', async () => {
  open('/prices', { '/api/v1/studios': { items: [] }, [OUTAGES]: down('cards') });
  expect(await screen.findByText(/^Paying by card does not work/)).toBeTruthy();
  cleanup();
  open('/pay/card/stu_1', {
    '/api/v1/me': ana,
    '/api/v1/payment-methods/form': refused('service_unavailable'),
    [OUTAGES]: down('cards'),
  });
  expect(await screen.findByText(/^Saving a card does not work/)).toBeTruthy();
});

it('is no trouble of its own when it cannot be read', async () => {
  open('/prices', {
    '/api/v1/studios': { items: [] },
    [OUTAGES]: refused('service_unavailable'),
  });
  expect(await screen.findByRole('heading', { level: 1 })).toBeTruthy();
  expect(screen.queryByText(/does not work/)).toBeNull();
});
