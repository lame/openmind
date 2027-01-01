// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { loadTexts } from '../i18n/messages.ts';
import { cents } from '../domain/cents.ts';
import { tryOut } from '../i18n/texts/try-out.ts';
import type { BoxForm } from '../platform/box-form.ts';
import { press, type } from '../testing/screen.tsx';
import { madeUpRobots, madeUpStripe } from './try-out.tsx';

afterEach(() => {
  cleanup();
  document.body.replaceChildren();
});

const send = () => vi.fn<typeof fetch>(() => Promise.resolve(Response.json({})));

async function open(language: 'en' | 'es'): Promise<BoxForm | null> {
  await loadTexts(language);
  const place = document.createElement('div');
  document.body.append(place);
  const asked = { place, amount: cents(100), currency: 'USD', keepsCard: false, language };
  let form: BoxForm | null = null;
  await act(async () => {
    form = await madeUpStripe(send(), document).form({ ...asked, look: undefined });
  });
  return form;
}

it('takes the four cards it lists, however they are typed, and no other', async () => {
  const form = await open('en');
  const cards = [
    ['4242 4242 4242 4242', 'good'],
    ['4000-0000-0000-0002', 'empty'],
    ['4000002500003155', 'careful'],
    [' 4111 1111 1111 1111 ', 'late'],
  ] as const;
  expect(screen.getAllByRole('listitem')).toHaveLength(cards.length);
  expect(await form?.read()).toEqual({ wrong: tryOut.en.unknown });
  for (const [number, kind] of cards) {
    await type('Card number', number);
    expect(await form?.read()).toEqual({ token: `ctoken_${kind}` });
  }
  await type('Card number', '5555 5555 5555 4444');
  expect(await form?.read()).toHaveProperty('wrong');
  act(() => {
    form?.close();
  });
  await waitFor(() => {
    expect(screen.queryByText(/4242/)).toBeNull();
  });
});

it('speaks the language of the box', async () => {
  const form = await open('es');
  expect(screen.getByLabelText('Número de tarjeta')).toBeTruthy();
  expect(await form?.read()).toEqual({ wrong: tryOut.es.unknown });
});

it.each([
  ['Yes, it is me', true],
  ['No', false],
])('tells the made-up bank what the person said: %s', async (button, good) => {
  document.documentElement.lang = 'en';
  const sent = send();
  const checked = madeUpStripe(sent, document).bankCheck(
    'pi_1_secret',
    new AbortController().signal,
  );
  await press(button);
  expect(await checked).toBe(true);
  const body = JSON.stringify({ secret: 'pi_1_secret', good });
  expect(sent.mock.calls).toEqual([['/api/try-out/bank', { method: 'POST', body }]]);
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('takes the question of the bank away when nobody waits for it', async () => {
  const sent = send();
  const leaving = new AbortController();
  const checked = madeUpStripe(sent, document).bankCheck('pi_1_secret', leaving.signal);
  await screen.findByRole('dialog');
  await act(async () => {
    leaving.abort();
    await checked;
  });
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(sent).not.toHaveBeenCalled();
});

it('checks the made-up box to say that a person is there', async () => {
  await loadTexts('en');
  const place = document.createElement('div');
  document.body.append(place);
  const onAnswer = vi.fn<(answer: string | null) => void>();
  const onFailed = vi.fn();
  const widget = await madeUpRobots({
    siteKey: 'made-up',
    place,
    language: 'en',
    isDark: false,
    onAnswer,
    onFailed,
  });
  const box = await screen.findByLabelText('I am a person (made up)');
  fireEvent.click(box);
  expect(onAnswer).toHaveBeenLastCalledWith('made-up-person');
  fireEvent.click(box);
  expect(onAnswer).toHaveBeenLastCalledWith(null);
  fireEvent.click(box);
  act(() => {
    widget?.again();
  });
  expect(onAnswer).toHaveBeenLastCalledWith(null);
  expect(onFailed).not.toHaveBeenCalled();
  const cleared = await screen.findByLabelText('I am a person (made up)');
  expect(cleared).not.toBe(box);
  expect(cleared).toHaveProperty('checked', false);
  act(() => {
    widget?.close();
  });
  await waitFor(() => {
    expect(screen.queryByLabelText('I am a person (made up)')).toBeNull();
  });
});
