// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Instance, Outcome } from '../../api/client.ts';
import { App } from '../../app/app.tsx';
import type { AppLanguage } from '../../i18n/messages.ts';

afterEach(cleanup);

const harbour: Outcome<Instance> = {
  type: 'ok',
  value: {
    name: 'Harbour Yoga',
    brand: {},
    languages: ['en', 'es'],
    sign_in_with: [],
    api: { oldest: 1, newest: 1 },
    features: [],
  },
};

function show(outcomes: Outcome<Instance>[], language: AppLanguage = 'en') {
  // Answers in turn, whatever is asked: this page asks one thing.
  const send = () => {
    const outcome = outcomes.shift();
    if (outcome === undefined || outcome.type === 'offline') {
      return Promise.reject(new TypeError('lost'));
    }
    return Promise.resolve(
      outcome.type === 'ok'
        ? Response.json(outcome.value)
        : Response.json(outcome.problem, { status: outcome.problem.status }),
    );
  };
  render(<App send={send} language={language} />);
}

it('names the studio and its languages', async () => {
  show([harbour]);
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
  expect(screen.getByText('English, Spanish')).toBeTruthy();
});

it("speaks the reader's language", async () => {
  show([harbour], 'es');
  expect(await screen.findByText('Idiomas')).toBeTruthy();
});

it('says that a studio is not set up', async () => {
  show([{ type: 'problem', problem: { code: 'not_set_up', status: 503, reference: 'ref_1' } }]);
  expect((await screen.findByRole('alert')).textContent).toBe('This studio is not set up yet.');
});

it('gives the reference of a problem it does not know', async () => {
  show([{ type: 'problem', problem: { code: 'unavailable', status: 503, reference: 'ref_1' } }]);
  expect((await screen.findByRole('alert')).textContent).toContain('ref_1');
});

it('can try again after a lost connection', async () => {
  show([{ type: 'offline' }, harbour]);
  fireEvent.click(await screen.findByRole('button', { name: 'Try again' }));
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
});
