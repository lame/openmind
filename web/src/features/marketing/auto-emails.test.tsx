// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { hub, mats } from '../../testing/harbour-posts.ts';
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
    en: {
      subject: 'Thank you',
      text: 'Hi {name}',
      button: 'See the classes',
      answers: ['Calm', 'Friends'],
    },
    es: {
      subject: 'Gracias',
      text: 'Hola {name}',
      button: 'Ver las clases',
      answers: ['Calma', 'Amistades'],
    },
  },
  offer: null,
  pictures: [],
  sent: 0,
  taken: 0,
  answered: [],
  version: 0,
};
const review: Auto = {
  ...first,
  occasion: 'review',
  needs_a_yes: true,
  number: 5,
  least: 2,
  most: 60,
  letters: {
    en: { subject: 'Tell others', text: 'Hi {name}', button: 'Write it', answers: [] },
    es: { subject: 'Cuéntalo', text: 'Hola {name}', button: 'Escribir', answers: [] },
  },
};

const gifts: Schemas['AutoGift'][] = [
  { studio_id, product_id: 'prd_1', name: { en: 'One class', es: 'Una clase' } },
];
const free: Auto = {
  ...first,
  occasion: 'free_class',
  needs_a_yes: true,
  number: 90,
  least: 30,
  most: 365,
  letters: {
    en: { subject: 'On us', text: 'Hi {name}', button: 'Take it', answers: [] },
  },
};
const ends: Auto = { ...free, occasion: 'pass_ends_soon', number: 21, least: 1, most: 90 };
const shelf: Schemas['MediaInfo'] = {
  ...mats,
  media_id: 'med_2',
  title: 'Shelf',
  alt_text: 'A shelf',
  people: 'agreed',
};
const blank: Schemas['MediaInfo'] = { ...mats, media_id: 'med_4', title: 'Blank', alt_text: '' };

const show = (items: readonly Auto[], more: Answers = {}, can_send = true) =>
  open('/marketing/emails', {
    ...hub([]),
    '/api/v1/marketing/campaigns': { items: [], can_send },
    [list]: { items, can_send, gifts },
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
      offer: null,
      pictures: [],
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

it('gives away only what the studio chose', async () => {
  const sent = show([free]);
  await press('Turn it on: A free class after a long time');
  expect(await screen.findByText(/^It needs what it gives away/)).toBeTruthy();
  await press('Cancel');
  await press('Change: A free class after a long time');
  await press('Save');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  await type('What they get for nothing', 'prd_1');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({
      offer: { type: 'free_class', product_id: 'prd_1' },
      number: 90,
    });
  });
});

it('offers more days on a pass, or none', async () => {
  const sent = show([ends]);
  await press('Change: A pass ends soon');
  await type('More days they can take themselves', '14');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ offer: { type: 'more_days', days: 14 } });
  });
  await press('Change: A pass ends soon');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ offer: null });
  });
});

it('keeps the pictures of an email that sends itself, and adds one after them', async () => {
  const sent = show([{ ...first, pictures: ['med_1'] }], {
    [`${list}/change`]: {},
    '/api/v1/marketing/media': { items: [mats, shelf] },
  });
  await press('Change: After a first visit');
  await press('Shelf');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ pictures: ['med_1', 'med_2'] });
  });
});

it('shows the first picture above the words and the second below', async () => {
  const one: Auto = {
    ...first,
    letters: {
      en: {
        subject: 'Thank you',
        text: 'Hi {name}',
        button: 'See the classes',
        answers: ['Calm', 'Friends'],
      },
    },
    pictures: ['med_1', 'med_2'],
  };
  show([one], { '/api/v1/marketing/media': { items: [mats, shelf] } });
  await press('Look at it: After a first visit');
  const dialog = within(await screen.findByRole('dialog'));
  const text = dialog.getByText('Hi {name}');
  const firstPicture = await dialog.findByRole('img', { name: 'Twelve mats' });
  const secondPicture = await dialog.findByRole('img', { name: 'A shelf' });
  expect(firstPicture.compareDocumentPosition(text) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
  expect(text.compareDocumentPosition(secondPicture) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(
    0,
  );
});

it('does not turn on while a picture has no description', async () => {
  const sent = show([{ ...first, pictures: ['med_4'] }], {
    '/api/v1/marketing/media': { items: [blank] },
  });
  await press('Turn it on: After a first visit');
  const dialog = within(await screen.findByRole('dialog'));
  expect(
    await dialog.findByText('“Blank” has no description yet. Write one under Pictures and videos.'),
  ).toBeTruthy();
  expect(dialog.queryByRole('button', { name: 'Turn it on' })).toBeNull();
  expect(dialog.getByRole('button', { name: 'Cancel' })).toBeTruthy();
  expect(sent).toEqual([]);
});

it('sends a test of an email that sends itself in the language picked', async () => {
  const sent = show([first], {
    [`${list}/test`]: { address: 'ana@example.com', comes_back: true },
  });
  await press('Send me a test: After a first visit');
  const dialog = within(await screen.findByRole('dialog'));
  expect(
    await dialog.findByText(
      'You get it at your own email address, and nobody else does. It is sent as it was last saved.',
    ),
  ).toBeTruthy();
  await type('Language', 'es');
  await press('Send me a test');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      studio_id,
      occasion: 'first_visit',
      language: 'es',
    });
  });
  expect(
    await screen.findByText('On its way to ana@example.com. It can take a minute.'),
  ).toBeTruthy();
  expect(screen.getByRole('alert').textContent).toBe(
    'Emails to this address came back before, so it may not arrive.',
  );
  expect(screen.getByRole('button', { name: 'Close' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Send another' })).toBeTruthy();
  await press('Send another');
  expect(await screen.findByText(/You get it at your own email address/)).toBeTruthy();
});

it('offers a test of each email that sends itself, on or off, only when it can send', async () => {
  show([first, { ...first, occasion: 'review', is_on: true }]);
  expect(
    await screen.findByRole('button', { name: 'Send me a test: After a first visit' }),
  ).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Send me a test: Write a review' })).toBeTruthy();
  cleanup();
  show([first], {}, false);
  expect(await screen.findByRole('button', { name: 'Change: After a first visit' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Send me a test: After a first visit' })).toBeNull();
});

it('offers no test to someone who may not change an email that sends itself', async () => {
  show([first], { '/api/v1/me': { ...ana, permissions: [] } });
  expect(
    (await screen.findAllByText('There is no open studio where you can do this.')).length,
  ).toBeGreaterThan(0);
  expect(screen.queryByRole('button', { name: 'Send me a test: After a first visit' })).toBeNull();
});

it('asks what the studio wants to know, one answer on each line', async () => {
  const sent = show([{ ...first, taken: 2, answered: [{ answer: 'Calm', count: 3 }] }]);
  await press('Look at it: After a first visit');
  expect(await screen.findByText('Calm: 3')).toBeTruthy();
  await press('Close');
  await press('Change: After a first visit');
  await type('Answers to tap · English', 'Calm\n\n Strength ');
  await type('Answers to tap · Spanish', 'Calma\nFuerza');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({
      letters: { en: { answers: ['Calm', 'Strength'] }, es: { answers: ['Calma', 'Fuerza'] } },
      offer: null,
    });
  });
});
