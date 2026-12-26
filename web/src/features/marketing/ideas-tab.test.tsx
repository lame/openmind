// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { hub, idea } from '../../testing/harbour-posts.ts';
import { open, press, type } from '../../testing/screen.tsx';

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
