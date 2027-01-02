// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { atWork, card, week } from '../testing/harbour-hours.ts';
import { hub } from '../testing/harbour-posts.ts';
import { bay, manager, office } from '../testing/harbour-week.ts';
import { open, press } from '../testing/screen.tsx';

afterEach(cleanup);

const answers = { ...office, '/api/v1/me': manager };

it('opens at once what the address asks for, and not again once it is closed', async () => {
  open('/calendar?do=add', answers);
  expect(await screen.findByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
  await press('Cancel');
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  expect(screen.getByRole('button', { name: 'Plan a class' })).toBeTruthy();
});

it('opens the form for someone new', async () => {
  const permissions = [...manager.permissions, { permission: 'people.edit' as const }];
  open('/clients?do=add', { ...answers, '/api/v1/me': { ...manager, permissions } });
  expect(await screen.findByRole('dialog', { name: 'Add a client' })).toBeTruthy();
});

it('opens the form in the studio that someone plans, where they only see the first', async () => {
  const me = {
    ...manager,
    permissions: [
      { permission: 'schedule.view', studio_id: null },
      { permission: 'schedule.edit', studio_id: 'stu_2' },
    ],
  };
  const hill = { ...bay, studio: { ...bay.studio, studio_id: 'stu_2', name: 'Hill' } };
  open('/calendar?do=add', {
    ...answers,
    '/api/v1/me': me,
    '/api/v1/places': { items: [bay, hill] },
  });
  expect(await screen.findByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
});

it('opens nothing for an address that asks for nothing we know', async () => {
  open('/calendar?do=remove', answers);
  await screen.findByRole('button', { name: 'Plan a class' });
  expect(screen.queryByRole('complementary')).toBeNull();
});

it('opens the form for hours, and goes on without it in another week', async () => {
  open('/hours?view=card&do=add', atWork());
  expect(await screen.findByRole('dialog', { name: 'Add time' })).toBeTruthy();
  await press('Cancel');
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  await press('Earlier week');
  await screen.findByRole('button', { name: 'Add time' });
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('says why no hours can be added to a week that is approved', async () => {
  const approved = {
    ...card,
    week: { ...week, state: 'approved', decided_by: 'Bo Lin' },
  };
  open('/hours?view=card&do=add', { ...atWork(), '/api/v1/time-cards/one': [approved, card] });
  expect(await screen.findByText(/no time can be added to it/)).toBeTruthy();
  await press('Earlier week');
  await screen.findByRole('button', { name: 'Add time' });
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('opens the form for a post', async () => {
  open('/marketing/posts?do=add', hub([]));
  expect(await screen.findByRole('dialog', { name: 'Write a post' })).toBeTruthy();
});
