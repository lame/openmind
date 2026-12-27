// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { hub } from '../../testing/harbour-posts.ts';
import { bay } from '../../testing/harbour-week.ts';
import { ana, type Answers, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const list = '/api/v1/marketing/auto-emails';
const { studio_id } = bay.studio;

type Auto = Schemas['AutoEmailInfo'];

const first: Auto = {
  studio_id,
  occasion: 'first_visit',
  is_on: false,
  needs_a_yes: false,
  number: 1,
  least: 1,
  most: 7,
  link: null,
  letters: {
    en: { subject: 'Thank you', text: 'Hi {name}', button: 'See the classes' },
    es: { subject: 'Gracias', text: 'Hola {name}', button: 'Ver las clases' },
  },
  sent: 0,
  version: 0,
};
const review: Auto = {
  ...first,
  occasion: 'review',
  needs_a_yes: true,
  number: 5,
  least: 2,
  most: 60,
};

const show = (items: readonly Auto[], more: Answers = {}, can_send = true) =>
  open('/marketing/emails', {
    ...hub([]),
    '/api/v1/marketing/campaigns': { items: [], can_send },
    [list]: { items, can_send },
    [`${list}/reach`]: { people: 12, emails: 1 },
    [`${list}/turn`]: {},
    [`${list}/change`]: {},
    ...more,
  });

it('says of each whether it is on, when it goes and how many went', async () => {
  show([first, { ...review, is_on: true, sent: 4, version: 2 }]);
  expect(await screen.findByText('Off · The day after the first visit')).toBeTruthy();
  const on = 'On · After 5 visits in 60 days, once a year · 4 sent in 30 days';
  expect(screen.getByText(on)).toBeTruthy();
});

it('is turned on by someone who has seen its words and whom it would have reached', async () => {
  const sent = show([first]);
  await press('Turn it on: After a first visit');
  const dialog = within(screen.getByRole('dialog'));
  expect(
    await dialog.findByText(/for about 12 clients. Of them would have got it: about 1/),
  ).toBeTruthy();
  expect(dialog.getByText('Gracias').closest('[lang]')?.getAttribute('lang')).toBe('es');
  expect(dialog.getByText(/every client who has not said no/)).toBeTruthy();
  expect(sent).toEqual([]);
  await pressLast('Turn it on');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      studio_id,
      occasion: 'first_visit',
      is_on: true,
      version: 0,
    });
  });
});

it('needs a link before anyone is asked for a review', async () => {
  const sent = show([review]);
  await press('Turn it on: Write a review');
  expect(await screen.findByText(/^It needs the link/)).toBeTruthy();
  await press('Cancel');
  await press('Change: Write a review');
  await type('Visits in the last 60 days', '6');
  await press('Save');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  await type('Link to where people write reviews', 'https://reviews.example/harbour');
  await type('Words before the link · Spanish', '');
  await press('Save');
  // A language has all of its words, or none.
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('Subject · Spanish', '');
  await type('Text · Spanish', '');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      studio_id,
      occasion: 'review',
      version: 0,
      number: 6,
      link: 'https://reviews.example/harbour',
      letters: { en: review.letters['en'] },
    });
  });
});

it('says that a change turns it off, and turns it off when asked', async () => {
  const sent = show([{ ...first, is_on: true, version: 3 }]);
  await press('Change: After a first visit');
  expect(await screen.findByText(/^It is on. After a change it is off/)).toBeTruthy();
  await press('Cancel');
  await press('Turn it off: After a first visit');
  await pressLast('Turn it off');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      studio_id,
      occasion: 'first_visit',
      is_on: false,
      version: 3,
    });
  });
});

it.each([
  ['a marketer who may not approve', true, [{ permission: 'marketing.edit' }]],
  [
    'anyone while no email service is there',
    false,
    [{ permission: 'marketing.edit' }, { permission: 'marketing.approve' }],
  ],
])('is not turned on by %s', async (_who, can_send, permissions) => {
  show([first], { '/api/v1/me': { ...ana, permissions } }, can_send);
  expect(await screen.findByRole('button', { name: 'Change: After a first visit' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Turn it on: After a first visit' })).toBeNull();
});
