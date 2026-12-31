// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { loadTexts } from '../i18n/messages.ts';
import { tryOut } from '../i18n/texts/try-out.ts';
import type { CardForm, CardFormAsk } from '../platform/platform.ts';
import { madeUpForm } from './made-up-form.tsx';

const type = async (label: string, text: string): Promise<void> => {
  fireEvent.change(await screen.findByLabelText(label), { target: { value: text } });
};

const press = async (name: string): Promise<void> => {
  fireEvent.click(await screen.findByRole('button', { name }));
};

afterEach(() => {
  cleanup();
  document.body.replaceChildren();
});

const SECRET = 'pi_000_secret';

type Answer = unknown;

const send = (...answers: Answer[]) => {
  const queue = [...answers];
  return vi.fn<typeof fetch>(() => {
    const answer = queue.shift();
    if (answer instanceof Error) {
      return Promise.reject(answer);
    }
    return Promise.resolve(answer instanceof Response ? answer : Response.json(answer));
  });
};

async function startForm(sent: typeof fetch, language: 'en' | 'es' = 'en'): Promise<CardForm> {
  await loadTexts(language);
  document.documentElement.lang = language;
  const place = document.createElement('div');
  document.body.append(place);
  const asked: CardFormAsk = {
    publicKey: 'pk_try_out_studio',
    clientSecret: SECRET,
    place,
    language,
    goal: 'pay',
    back: 'https://studio.example/pay/ord_1',
    isTryOut: true,
  };
  const form = await act(() => madeUpForm(sent, document)(asked));
  if (form === null) {
    throw new Error('the form did not come');
  }
  return form;
}

it.each([
  ['4242 4242 4242 4242', 'good'],
  ['4000-0000-0000-0002', 'empty'],
  ['4000002500003155', 'careful'],
  [' 4111 1111 1111 1111 ', 'late'],
])('sends the card that was typed: %s', async (number, card) => {
  const sent = send({ now: 'taken' });
  const form = await startForm(sent);
  await type('Card number', number);
  expect(await form.send()).toBeNull();
  const body = JSON.stringify({ secret: SECRET, card });
  expect(sent.mock.calls).toEqual([['/api/try-out/card', { method: 'POST', body }]]);
  act(() => {
    form.close();
  });
  await waitFor(() => {
    expect(screen.queryByLabelText('Card number')).toBeNull();
  });
});

it('says that the card was declined', async () => {
  const sent = send({ now: 'declined' });
  const form = await startForm(sent);
  await type('Card number', '4000 0000 0000 0002');
  expect(await form.send()).toBe(tryOut.en.declined);
});

it.each([
  ['Yes, it is me', true, null],
  ['No', false, tryOut.en.refused],
])('asks the bank and listens to the answer: %s', async (button, good, said) => {
  const sent = send({ now: 'bank_asks' }, {});
  const form = await startForm(sent);
  await type('Card number', '4000 0025 0000 3155');
  const sending = form.send();
  await press(button);
  expect(await sending).toBe(said);
  const card = JSON.stringify({ secret: SECRET, card: 'careful' });
  const answer = JSON.stringify({ secret: SECRET, good });
  expect(sent.mock.calls).toEqual([
    ['/api/try-out/card', { method: 'POST', body: card }],
    ['/api/try-out/bank', { method: 'POST', body: answer }],
  ]);
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('sends nothing when the number is none of the four', async () => {
  const sent = send({ now: 'taken' });
  const form = await startForm(sent);
  await type('Card number', '5555 5555 5555 4444');
  expect(await form.send()).toBe(tryOut.en.unknown);
  expect(sent).not.toHaveBeenCalled();
});

it('says nothing to the person when an answer is lost', async () => {
  for (const answer of [new TypeError('lost'), Response.json({}, { status: 500 })]) {
    const sent = send(answer);
    const form = await startForm(sent);
    await type('Card number', '4242 4242 4242 4242');
    expect(await form.send()).toBe('');
    act(() => {
      form.close();
    });
    document.body.replaceChildren();
  }
});

it('says nothing when the bank does not answer', async () => {
  for (const answer of [new TypeError('lost'), Response.json({}, { status: 500 })]) {
    const sent = send({ now: 'bank_asks' }, answer);
    const form = await startForm(sent);
    await type('Card number', '4000 0025 0000 3155');
    const sending = form.send();
    await press('Yes, it is me');
    expect(await sending).toBe('');
    act(() => {
      form.close();
    });
    document.body.replaceChildren();
  }
});

it('takes the form and the question of the bank away when closed', async () => {
  const sent = send({ now: 'bank_asks' });
  const form = await startForm(sent);
  await type('Card number', '4000 0025 0000 3155');
  const sending = form.send();
  await screen.findByRole('dialog');
  act(() => {
    form.close();
  });
  expect(await sending).toBe('');
  expect(await form.send()).toBe('');
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  expect(screen.queryByLabelText('Card number')).toBeNull();
  expect(sent.mock.calls).toHaveLength(1);
});

it('speaks the language of the page', async () => {
  const sent = send({ now: 'declined' });
  const form = await startForm(sent, 'es');
  expect(screen.getByLabelText('Número de tarjeta')).toBeTruthy();
  await type('Número de tarjeta', '4000 0000 0000 0002');
  expect(await form.send()).toBe(tryOut.es.declined);
});
