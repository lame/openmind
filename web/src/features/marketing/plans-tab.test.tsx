// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { hub } from '../../testing/harbour-posts.ts';
import { open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const at = (step: string) => `/api/v1/marketing/plans/${step}`;

it('shows a plan with its dates and goal, and makes one without a goal', async () => {
  const sent = open('/marketing/plans', { ...hub([]), [at('create')]: {} });
  expect(await screen.findByText('January 4, 2027 to January 31, 2027')).toBeTruthy();
  expect(screen.getByText('Goal: 40 · Bookings')).toBeTruthy();
  await press('Make a plan');
  await type('Name', 'Spring');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      name: 'Spring',
      first_day: '2027-01-05',
      last_day: '2027-02-01',
      goal: null,
    });
  });
});

it('marks a goal that is no number', async () => {
  const sent = open('/marketing/plans', { ...hub([]), [at('create')]: {} });
  await press('Make a plan');
  await type('Goal', 'visits');
  await type('How many', '-3');
  await press('Save');
  expect(
    await screen.findByText('This has to be a whole number from 1 to 1,000,000.'),
  ).toBeTruthy();
  expect(sent.some(({ path }) => path === at('create'))).toBe(false);
});

it('changes and removes a plan', async () => {
  const sent = open('/marketing/plans', { ...hub([]), [at('change')]: {}, [at('archive')]: {} });
  await press('Change: January launch');
  await type('How many', '50');
  await press('Save');
  await press('Remove: January launch');
  await press('Remove');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toMatchObject([
      { plan_id: 'pla_1', version: 4, goal: { measure: 'bookings', target: 50 } },
      { plan_id: 'pla_1' },
    ]);
  });
});
