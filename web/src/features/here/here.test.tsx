// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { client, outside } from '../../testing/harbour-visits.ts';
import { open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const ARRIVAL = '/api/v1/me/arrival';
const CHECK_IN = '/api/v1/bookings/check-in';
const one: Schemas['ArrivingFor'] = {
  booking_id: 'bok_1',
  person_id: 'per_1',
  given_name: 'Ana',
  service_id: 'svc_1',
  appointment_option_id: null,
  when: {
    day: '2027-01-05',
    time: '09:15',
    starts_at: '2027-01-05T14:15:00Z',
    ends_at: '2027-01-05T15:15:00Z',
  },
  time_zone: 'America/New_York',
  step: 'open',
  opens_at: '2027-01-05T13:45:00Z',
  to_pay: false,
  form_missing: false,
};
const with_ = (...items: Schemas['ArrivingFor'][]): Schemas['MyArrival'] => ({
  studio_name: 'Harbour',
  is_on: true,
  items,
});

it('checks a client in with one press, and says so', async () => {
  const sent = open('/here?studio=stu_1', {
    ...client,
    [ARRIVAL]: [with_(one), with_({ ...one, step: 'here' })],
    [CHECK_IN]: {},
  });
  await press(/^I'm here: Ana, 9:15\sAM Slow Flow/);
  expect(await screen.findByText('You are checked in')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /I'm here/ })).toBeNull();
  expect(sent).toMatchObject([{ path: CHECK_IN, input: { booking_id: 'bok_1' } }]);
});

it('tells each of a family what there is to do', async () => {
  const gus = { ...one, booking_id: 'bok_2', given_name: 'Gus' };
  const all = with_(
    { ...one, step: 'early', to_pay: true },
    { ...gus, step: 'late', form_missing: true },
  );
  open('/here?studio=stu_1', { ...client, [ARRIVAL]: all });
  expect(await screen.findByText(/You can check in from .*8:45\sAM/)).toBeTruthy();
  expect(screen.getByText('Still to pay. Please stop by the front desk.')).toBeTruthy();
  expect(screen.getByText('It has begun. Please check in at the front desk.')).toBeTruthy();
  expect(screen.getByRole('link', { name: 'Fill it in' }).getAttribute('href')).toBe('/bookings');
  expect(screen.queryByRole('button', { name: /I'm here/ })).toBeNull();
});

it('sends whoever it can not help to the desk', async () => {
  open('/here?studio=stu_1', { ...client, [ARRIVAL]: with_() });
  expect(
    await screen.findByText(
      'There is nothing here that you can check in to right now. The front desk can help.',
    ),
  ).toBeTruthy();
  cleanup();
  open('/here?studio=stu_1', { ...client, [ARRIVAL]: { ...with_(), is_on: false } });
  expect(await screen.findByText('Here you check in at the front desk.')).toBeTruthy();
  cleanup();
  open('/here', client);
  expect(await screen.findByText(/Hold your phone to the tag/)).toBeTruthy();
});

it('says why it did not work', async () => {
  open('/here?studio=stu_1', {
    ...client,
    [ARRIVAL]: with_(one),
    [CHECK_IN]: refused('not_open'),
  });
  await press(/^I'm here/);
  expect(await screen.findByRole('alert')).toBeTruthy();
});

it('says it has begun when a refusal finds it too late', async () => {
  open('/here?studio=stu_1', {
    ...client,
    [ARRIVAL]: [with_(one), with_({ ...one, step: 'late' })],
    [CHECK_IN]: refused('not_open'),
  });
  await press(/^I'm here/);
  expect(await screen.findByText('It has begun. Please check in at the front desk.')).toBeTruthy();
  expect(screen.queryByRole('alert')).toBeNull();
  expect(screen.queryByRole('button', { name: /^I'm here/ })).toBeNull();
});

it('reads the list again after 30 seconds while the step is open', async () => {
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
  try {
    open('/here?studio=stu_1', {
      ...client,
      [ARRIVAL]: [with_(one), with_({ ...one, step: 'late' })],
    });
    expect(await screen.findByRole('button', { name: /^I'm here/ })).toBeTruthy();
    act(() => {
      vi.advanceTimersByTime(30_000);
    });
    expect(
      await screen.findByText('It has begun. Please check in at the front desk.'),
    ).toBeTruthy();
    expect(screen.queryByRole('button', { name: /^I'm here/ })).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});

it('moves the focus to the line that says they are checked in', async () => {
  open('/here?studio=stu_1', {
    ...client,
    [ARRIVAL]: [with_(one), with_({ ...one, step: 'here' })],
    [CHECK_IN]: {},
  });
  const button = await screen.findByRole('button', { name: /^I'm here/ });
  button.focus();
  fireEvent.click(button);
  const line = await screen.findByText('You are checked in');
  const status = line.closest('[role="status"]');
  await waitFor(() => {
    expect(document.activeElement).toBe(status);
  });
});

it('leaves the focus alone when something else has it', async () => {
  const gus = { ...one, booking_id: 'bok_2', given_name: 'Gus' };
  open('/here?studio=stu_1', {
    ...client,
    [ARRIVAL]: [with_(one, gus), with_({ ...one, step: 'here' }, gus)],
    [CHECK_IN]: {},
  });
  const gusButton = await screen.findByRole('button', { name: /^I'm here: Gus/ });
  const button = screen.getByRole('button', { name: /^I'm here: Ana/ });
  gusButton.focus();
  fireEvent.click(button);
  expect(await screen.findByText('You are checked in')).toBeTruthy();
  expect(document.activeElement).toBe(gusButton);
});

it('lets a visitor sign in right there', async () => {
  open('/here?studio=stu_1', outside);
  expect(await screen.findByText(/Your email is enough/)).toBeTruthy();
  expect(screen.getByLabelText('Email')).toBeTruthy();
});
