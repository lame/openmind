// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { alertText, harbour, LOST, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

it('names the studio', async () => {
  open('/', {});
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
  expect(await screen.findByRole('link', { name: 'Sign in' })).toBeTruthy();
});

it("speaks the reader's language", async () => {
  open('/', {}, { language: 'es' });
  expect(await screen.findByRole('link', { name: 'Entrar' })).toBeTruthy();
});

it('leads a new instance to its set-up', async () => {
  open('/', { '/api/instance': refused('not_set_up') });
  expect(await screen.findByRole('link', { name: 'Set it up now' })).toBeTruthy();
});

it('gives the reference of a problem it does not know', async () => {
  open('/', { '/api/instance': refused('unavailable') });
  expect(await alertText()).toContain('ref_1');
});

it('can try again after a lost connection', async () => {
  open('/', { '/api/instance': [LOST, harbour] });
  await press('Try again');
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
});

it('says that an address leads nowhere', async () => {
  open('/no-such-page', {});
  expect(await screen.findByRole('link', { name: 'Go to the start' })).toBeTruthy();
});
