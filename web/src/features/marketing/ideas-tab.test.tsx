// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { hub, idea, instagram, plan } from '../../testing/harbour-posts.ts';
import { alertText, LOST, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const at = (step: string) => `/api/v1/marketing/ideas/${step}`;

it('notes, changes and removes an idea', async () => {
  const steps = { [at('create')]: {}, [at('change')]: {}, [at('archive')]: {} };
  const sent = open('/marketing/ideas', { ...hub([]), ...steps });
  await press('Note an idea');
  await type('The idea in a few words', 'Ask a question');
  await press('Save');
  await press('Change: New props');
  await type('More about it', 'Shorter');
  await press('Save');
  await press('Remove: New props');
  await press('Remove');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([
      { title: 'Ask a question', note: '', plan_id: null },
      { idea_id: 'ide_1', version: 2, title: 'New props', note: 'Shorter', plan_id: 'pla_1' },
      { idea_id: 'ide_1' },
    ]);
  });
});

it('makes a post from an idea, with its note and its plan', async () => {
  const create = '/api/v1/marketing/posts/create';
  const sent = open('/marketing/ideas', { ...hub([]), [create]: {} });
  await press('Write a post: New props');
  expect(await screen.findByDisplayValue('The shelf before class')).toBeTruthy();
  await press('Save as a draft');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({
      idea_id: 'ide_1',
      plan_id: 'pla_1',
      body: { text: 'The shelf before class' },
    });
  });
});

it('keeps the plan of an idea when that plan was removed', async () => {
  const sent = open('/marketing/ideas', {
    ...hub([]),
    '/api/v1/marketing/ideas': { items: [{ ...idea, posts: 2 }] },
    '/api/v1/marketing/plans': { items: [] },
    [at('change')]: {},
  });
  expect(await screen.findByText('2 posts made from it')).toBeTruthy();
  await press('Change: New props');
  expect(await screen.findByRole('option', { name: 'A plan that was removed' })).toBeTruthy();
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ plan_id: 'pla_1' });
  });
});

it('keeps a post that is being written when a colleague removes its idea', async () => {
  open('/marketing/ideas', {
    ...hub([]),
    '/api/v1/marketing/ideas': [{ items: [idea] }, { items: [] }],
    '/api/v1/marketing/posts/create': refused('not_found'),
  });
  await press('Write a post: New props');
  await type('Text', 'A long text');
  await press('Save as a draft');
  expect(await screen.findByText('There are no ideas yet.')).toBeTruthy();
  expect(screen.getByDisplayValue('A long text')).toBeTruthy();
  expect(await alertText()).toBe('It is not there any more.');
});

it('begins a post without the plan of its idea when that was removed', async () => {
  const create = '/api/v1/marketing/posts/create';
  const plans = { items: [{ ...plan, plan_id: 'pla_2', name: 'Spring' }] };
  const sent = open('/marketing/ideas', {
    ...hub([]),
    '/api/v1/marketing/plans': plans,
    [create]: {},
  });
  await press('Write a post: New props');
  await screen.findByRole('option', { name: 'Spring' });
  await press('Save as a draft');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ idea_id: 'ide_1', plan_id: null });
  });
});

it('does not change the picked plan by itself when it is removed', async () => {
  const create = '/api/v1/marketing/posts/create';
  const spring = { ...plan, plan_id: 'pla_2', name: 'Spring' };
  const sent = open('/marketing/ideas', {
    ...hub([]),
    '/api/v1/marketing/plans': [{ items: [plan, spring] }, { items: [plan] }],
    [create]: refused('not_found'),
  });
  await press('Write a post: New props');
  await type('Plan', 'pla_2');
  await press('Save as a draft');
  expect(await screen.findByRole('option', { name: 'A plan that was removed' })).toBeTruthy();
  await press('Save as a draft');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toMatchObject([
      { plan_id: 'pla_2' },
      { plan_id: 'pla_2' },
    ]);
  });
});

it('leaves a plan that nobody picked when it is removed meanwhile', async () => {
  const create = '/api/v1/marketing/posts/create';
  const spring = { ...plan, plan_id: 'pla_2', name: 'Spring' };
  const sent = open('/marketing/ideas', {
    ...hub([]),
    '/api/v1/marketing/plans': [{ items: [plan, spring] }, { items: [spring] }],
    [create]: refused('not_found'),
  });
  await press('Write a post: New props');
  await screen.findByRole('option', { name: 'January launch' });
  await press('Save as a draft');
  await waitFor(() => {
    expect(screen.queryByRole('option', { name: 'January launch' })).toBeNull();
  });
  await press('Save as a draft');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toMatchObject([{ plan_id: 'pla_1' }, { plan_id: null }]);
  });
});

it('says so when the channels can not be read, and tries again', async () => {
  const channels = { items: [instagram] };
  open('/marketing/ideas', { ...hub([]), '/api/v1/marketing/channels': [LOST, channels] });
  await press('Write a post: New props');
  expect(await alertText()).toContain('There is no connection');
  await press('Try again');
  expect(await screen.findByDisplayValue('The shelf before class')).toBeTruthy();
});

it('keeps a post that is being written when its channel is removed', async () => {
  open('/marketing/ideas', {
    ...hub([]),
    '/api/v1/marketing/channels': [{ items: [instagram] }, { items: [] }],
    '/api/v1/marketing/posts/create': refused('not_found'),
  });
  await press('Write a post: New props');
  await type('Text', 'A long text');
  await press('Save as a draft');
  expect(await alertText()).toBe('It is not there any more.');
  expect(screen.getByDisplayValue('A long text')).toBeTruthy();
});
