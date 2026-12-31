// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const LETTERS = '/api/v1/letters';
const token = 'aem_1.abc';

const letter: Schemas['LetterPage'] = {
  studio_name: 'Bay',
  occasion: 'free_class',
  language: 'en',
  languages: ['en'],
  answers: [],
  answers_in: 'en',
  is_answered: false,
  offer: null,
};
const show = (page: Partial<Schemas['LetterPage']>, language: 'en' | 'es' = 'en') =>
  open(
    `/hello/${token}`,
    {
      [`${LETTERS}/look`]: { ...letter, ...page },
      [`${LETTERS}/take`]: {},
      [`${LETTERS}/answer`]: {},
      [`${LETTERS}/language`]: {},
    },
    { language },
  );
const free: Schemas['LetterGives'] = {
  type: 'free_class',
  name: { en: 'One class' },
  until: '2027-02-01',
};

it('gives the free class only when someone presses', async () => {
  const sent = show({ offer: { gives: free, is_taken: false } });
  expect(await screen.findByText(/^You get: One class. You can take it until/)).toBeTruthy();
  expect(sent).toEqual([]);
  await press('Take it');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([{ token }]);
  });
});

it('says what is theirs already and does not offer it again', async () => {
  const gives = { type: 'more_days', days: 14, ends_on: '2027-02-01' } as const;
  show({ occasion: 'pass_ends_soon', offer: { gives, is_taken: true } });
  expect(await screen.findByText(/^Done. Your pass is now good until/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Add 14 days' })).toBeNull();
});

it('sends one answer with what they add', async () => {
  const sent = show({ occasion: 'stayed_away', answers: ['The price', 'Something else'] });
  expect(await screen.findByText('What got in the way?')).toBeTruthy();
  await press('Send it');
  expect(sent).toEqual([]);
  screen.getByLabelText('The price').click();
  await type('Anything you want to add', 'Too far');
  await press('Send it');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ token, answer: 'The price', note: 'Too far' });
  });
});

it('lets someone change an answer they gave', async () => {
  show({ occasion: 'first_visit', answers: ['Calm'], is_answered: true });
  expect(await screen.findByText('Your answer is with the studio.')).toBeTruthy();
  await press('Change my answer');
  expect(await screen.findByLabelText('Calm')).toBeTruthy();
});

it('changes the language of all emails, each said in its own', async () => {
  const sent = show({ languages: ['en', 'es'] });
  expect(await screen.findByText('Now: English')).toBeTruthy();
  expect(screen.getByText(/^There is nothing more to do here/)).toBeTruthy();
  await press('Español');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ token, language: 'es' });
  });
});

it('says so when the link is not whole', async () => {
  open(`/hello/${token}`, { [`${LETTERS}/look`]: refused('not_found') }, { language: 'es' });
  expect(await screen.findByText(/^Este enlace no funciona/)).toBeTruthy();
});

it('shows only the languages when that is all there was', async () => {
  show({ occasion: 'review', languages: ['en', 'es'] });
  expect(await screen.findByText('Now: English')).toBeTruthy();
  expect(screen.queryByText(/^There is nothing more to do here/)).toBeNull();
});
